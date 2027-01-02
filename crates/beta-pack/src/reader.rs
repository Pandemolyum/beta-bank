//! Answers questions from a pack, with the same texts as the server.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use beta_core::area::Area;
use beta_core::osm_join::What;
use beta_core::route::Route;
use beta_core::source::Source;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::answer::{self, AreaParts, Photos, areas_with_first_climbs, files, sorted_routes};
use crate::collect::{to_map, to_set};
use crate::credit::{ATTRIBUTION, Attribution, LICENSE, License};
use crate::format::{FORMAT, IMAGE_TYPES, OpenBetaRow, OsmRow, Pack, is_sha256};
use crate::json::path_step;
use crate::map::{self, Children, CragEntry, MapRow, Parents, is_map_name};
use crate::object::{self, Links, Loaded, Objects};
use crate::photo::LoadedPhoto;
use crate::search::{Around, SearchIndex};
use crate::tree::{self, Above, Child, child_ids};

/// Why a text can't be read as a pack.
#[derive(Clone, Debug, PartialEq)]
pub enum ReadError {
    /// Has the number of the pack. The app must load it again.
    OtherFormat(u64),
    Damaged(String),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ReadError::OtherFormat(format) => write!(f, "other format: {format}"),
            ReadError::Damaged(problem) => write!(f, "damaged: {problem}"),
        }
    }
}

impl std::error::Error for ReadError {}

impl From<serde_json::Error> for ReadError {
    fn from(error: serde_json::Error) -> ReadError {
        ReadError::Damaged(error.to_string())
    }
}

/// A pack that was read. It answers only for what is inside: an area above is only partly in
/// the pack.
pub struct Reader {
    /// The chosen one.
    area: Uuid,
    inside: BTreeMap<Uuid, What>,
    old_ids: BTreeMap<Uuid, Uuid>,
    links: BTreeMap<Uuid, Links>,
    objects: Objects,
    /// In the order of their IDs, as the server loads them.
    children: Children,
    parents: Parents,
    photos: BTreeMap<String, LoadedPhoto>,
    climbs_on: BTreeMap<String, Vec<Uuid>>,
    /// The file of the photo, and the name and the bytes of its copy.
    copies: Vec<(String, String, u32)>,
    maps: Option<Vec<MapRow>>,
}

/// Where a climb or an area is, for the index of the search.
#[derive(Clone)]
struct InTree {
    /// The last area of the first path.
    parent: Option<Uuid>,
    is_placed: bool,
    /// The names of the areas in the first path in lower case, each with its ID. Sorts the
    /// climbs by their areas.
    place: String,
    around: Around,
}

/// What the app must know about a pack without opening it again, as JSON.
#[derive(Serialize)]
struct Contents<'a> {
    format: u64,
    license: License,
    attribution: [Attribution; 2],
    /// The chosen area. The app may have asked with an old ID.
    area: Uuid,
    name: Option<&'a str>,
    /// The climbs that `route` answers for.
    climb_count: u32,
    /// Everything that `area` and `route` answer for, also old IDs. Sorted.
    ids: BTreeSet<Uuid>,
    /// Everything that `photo` answers for. Sorted.
    photos: Vec<&'a str>,
    /// The copies of these photos. Each file once, also if two photos have the same
    /// content. Sorted by name.
    images: Vec<ContentImage<'a>>,
    /// The points on the map.
    crags: Vec<CragEntry<'a>>,
    /// The map files. `None` if the pack is older than the maps.
    maps: Option<&'a [MapRow]>,
}

#[derive(Serialize)]
struct ContentImage<'a> {
    name: &'a str,
    bytes: u32,
}

/// Read first and alone, because all other fields can change with it.
#[derive(Deserialize)]
struct Start {
    format: u64,
}

impl Reader {
    /// `images` is put before the name of each image.
    pub fn new(pack: &str, images: &str) -> Result<Reader, ReadError> {
        let Start { format } = serde_json::from_str(pack)?;
        if format != FORMAT {
            return Err(ReadError::OtherFormat(format));
        }
        Ok(Reader::from_pack(serde_json::from_str(pack)?, images))
    }

    /// Does not look at the number of the format.
    pub fn from_pack(pack: Pack, images: &str) -> Reader {
        let inside = pack.inside.into_iter();
        let inside = to_map(inside.filter_map(|(id, what)| Some((id, what.read()?))));

        let mut tree = pack.tree;
        tree.sort();
        let mut children = Children::new();
        let mut parents = Parents::new();
        for (id, parent, wall_order, is_placed) in tree {
            parents.entry(id).or_default().push((parent, is_placed));
            if let (Some(parent), Some(what)) = (parent, inside.get(&id)) {
                children.entry(parent).or_default().push(Child {
                    id,
                    what: *what,
                    wall_order,
                    is_placed,
                });
            }
        }

        let mut photos = BTreeMap::new();
        let mut climbs_on = BTreeMap::new();
        let mut copies = Vec::new();
        for mut row in pack.photos {
            row.copy = row.copy.filter(|copy| is_image_name(&copy.name));
            if let Some(copy) = &row.copy {
                copies.push((row.file.clone(), copy.name.clone(), copy.bytes));
            }
            climbs_on.insert(row.file.clone(), row.climbs.clone());
            if let Some(photo) = row.read(images) {
                photos.insert(row.file, photo);
            }
        }
        let mut maps = pack.maps;
        if let Some(maps) = &mut maps {
            maps.retain(|map| is_map_name(&map.name));
        }
        Reader {
            area: pack.area,
            inside,
            old_ids: to_map(pack.old_ids),
            links: read_links(pack.links),
            objects: Objects {
                osm: to_map(pack.osm.into_iter().filter_map(OsmRow::read)),
                openbeta: to_map(pack.openbeta.into_iter().filter_map(OpenBetaRow::read)),
            },
            children,
            parents,
            photos,
            climbs_on,
            copies,
            maps,
        }
    }

    /// `None` if it can't be written as JSON. The app treats this as a damaged pack.
    pub fn contents(&self) -> Option<String> {
        // Loops and vectors, because each chain of iterators and each type of a map makes the
        // WASM package larger.
        let mut ids = BTreeSet::new();
        let mut climb_count = 0;
        for (id, what) in &self.inside {
            // An ID without objects has no answer.
            let has_answer = match what {
                What::Area => self.load_area(*id).is_some(),
                What::Route => self.load_route(*id).is_some(),
            };
            if has_answer {
                ids.insert(*id);
                climb_count += u32::from(*what == What::Route);
            }
        }
        for (old, current) in &self.old_ids {
            if ids.contains(current) {
                ids.insert(*old);
            }
        }
        // Sorted, because the keys of a map are.
        let mut photos = Vec::new();
        for file in self.photos.keys() {
            if self.photo(file).is_some() {
                photos.push(file.as_str());
            }
        }
        let mut images: Vec<ContentImage> = Vec::new();
        for (file, name, bytes) in &self.copies {
            if photos.binary_search(&file.as_str()).is_err() {
                continue;
            }
            if let Err(place) = images.binary_search_by(|image| image.name.cmp(name)) {
                let bytes = *bytes;
                images.insert(place, ContentImage { name, bytes });
            }
        }
        let area = self.load_area(self.area);
        // An area above can have a climb from inside too, but is only partly in the pack.
        let mut can_be_crags = map::with_sorted_climbs(&self.children);
        can_be_crags.retain(|id| self.inside.contains_key(id));
        let can_be_crags = self.load_areas(can_be_crags.into_iter());
        let contents = Contents {
            format: FORMAT,
            license: LICENSE,
            attribution: ATTRIBUTION,
            area: self.area,
            name: area.as_ref().and_then(|area| area.item.name()),
            climb_count,
            ids,
            photos,
            images,
            crags: map::crags(&self.children, &self.parents, &can_be_crags),
            maps: self.maps.as_deref(),
        };
        serde_json::to_string(&contents).ok()
    }

    /// The text that the server sends for an area. `None` if it is not inside.
    pub fn area(&self, id: &str) -> Option<String> {
        let id = self.find(id, What::Area)?;
        let above = self.above(id);
        let children = self.children(id).to_vec();
        let climb_counts = self.climb_counts(&children);
        let in_areas = areas_with_first_climbs(&children, &climb_counts).into_iter();
        let in_areas = to_map(in_areas.map(|area| (area, self.children(area).to_vec())));
        // The area itself, those above it and those in it.
        let ids = above_ids(&above).chain(child_ids(&children, What::Area));
        let areas = self.load_areas(ids.chain([id]));
        let lists = [&children].into_iter().chain(in_areas.values());
        let route_ids = to_set(lists.flat_map(|list| child_ids(list, What::Route)));
        let routes: Vec<Loaded<Route>> = route_ids
            .into_iter()
            .filter_map(|id| self.load_route(id))
            .collect();
        let listed = sorted_routes(&children, &routes).into_iter();
        let photos = self.photos(files(listed.map(|(_, route)| route)));
        let parts = AreaParts {
            id,
            above,
            children,
            areas,
            climb_counts,
            in_areas,
            routes,
            photos,
        };
        serde_json::to_string(&answer::area(&parts)?).ok()
    }

    /// The text that the server sends for a climb. `None` if it is not inside.
    pub fn route(&self, id: &str) -> Option<String> {
        let id = self.find(id, What::Route)?;
        let route = self.load_route(id)?;
        let above = self.above(id);
        let areas = self.load_areas(above_ids(&above));
        let photos = self.photos(files([&route].into_iter()));
        serde_json::to_string(&answer::route(&route, &above, &areas, &photos)).ok()
    }

    /// The text that the server sends for a photo. `None` if no climb inside has a line on
    /// it.
    pub fn photo(&self, file: &str) -> Option<String> {
        let mut climbs = self.climbs_on.get(file)?.iter();
        if !climbs.any(|id| self.inside.contains_key(id)) {
            return None;
        }
        let photos = self.photos(vec![file.to_string()]);
        serde_json::to_string(&answer::photo(&photos)?).ok()
    }

    /// Adds everything inside to the index of the search. What it already has is skipped, so add
    /// the newest pack first.
    pub fn add_to(&self, index: &mut SearchIndex) {
        for id in self.inside.keys() {
            if index.has(*id) {
                index.add_around(*id, map::above(&self.parents, *id));
            }
        }

        // Every area in the pack, read only once.
        let mut ids = BTreeSet::new();
        for (id, what) in &self.inside {
            if *what == What::Area {
                ids.insert(*id);
            }
        }
        for (parent, _) in self.parents.values().flatten() {
            ids.extend(*parent);
        }
        let areas = self.load_areas(ids.into_iter());

        // By area, because a climb needs its number in the list of its page. An area that is not
        // inside has a part of its list, in the same order.
        for (area, children) in &self.children {
            let climbs = child_ids(children, What::Route).filter(|id| !index.has(*id));
            let climbs: Vec<Loaded<Route>> = climbs.filter_map(|id| self.load_route(id)).collect();
            let sorted = sorted_routes(children, &climbs).into_iter();
            // The same for all climbs that are only in this area.
            let mut only_here = None;
            for (number, (child, climb)) in sorted.enumerate() {
                let parents = self.parents.get(&child.id);
                let in_tree = if parents.is_some_and(|parents| parents.len() == 1) {
                    if only_here.is_none() {
                        only_here = self.in_tree(child.id, &areas);
                    }
                    only_here.clone()
                } else {
                    self.in_tree(child.id, &areas)
                };
                // A climb in two areas has its place where its page shows it first.
                if let Some(in_tree) = in_tree
                    && in_tree.parent == Some(*area)
                {
                    self.add_climb(index, child.id, climb, in_tree, number);
                }
            }
        }
        for (id, what) in &self.inside {
            if index.has(*id) {
                continue;
            }
            let Some(in_tree) = self.in_tree(*id, &areas) else {
                continue;
            };
            match what {
                What::Area => {
                    if let Some(area) = areas.get(id) {
                        let count = map::climb_count(&self.children, *id);
                        index.add_area(*id, &area.item, in_tree.around, in_tree.is_placed, count);
                    }
                }
                // Without a path, for example in a loop.
                What::Route => {
                    if let Some(climb) = self.load_route(*id) {
                        self.add_climb(index, *id, &climb, in_tree, 0);
                    }
                }
            }
        }
        for (id, area) in &areas {
            if !self.inside.contains_key(id) {
                index.add_above(*id, area.item.name());
            }
        }
        index.add_old_ids(&self.old_ids);
    }

    /// `number` is its place in the list of its area.
    fn add_climb(
        &self,
        index: &mut SearchIndex,
        id: Uuid,
        climb: &Loaded<Route>,
        in_tree: InTree,
        number: usize,
    ) {
        // Before the areas in the same area, whose names don't begin with `\u{1}`.
        let place = format!("{}\u{1}{number:06}", in_tree.place);
        // Only photos that can be shown are in `photos`.
        let files = files([climb].into_iter());
        let has_topo = files.iter().any(|file| self.photos.contains_key(file));
        index.add_climb(id, &climb.item, in_tree.around, place, has_topo);
    }

    /// `None` if it can't be written as JSON.
    fn in_tree(&self, id: Uuid, areas: &BTreeMap<Uuid, Loaded<Area>>) -> Option<InTree> {
        let above = self.above(id);
        let path = above.paths.first().map_or(&[][..], Vec::as_slice);
        let mut place = String::new();
        for step in path {
            let name = areas.get(&step.id).and_then(|area| area.item.name());
            // As in every list, an area without a name is last.
            place.push_str(&name.map_or("\u{10ffff}".to_string(), str::to_lowercase));
            place.push('\0');
            // Names repeat.
            place.push_str(&step.id.to_string());
            place.push('\0');
        }
        let lowest = path.iter().skip(path.len().saturating_sub(2));
        let lowest: Vec<_> = lowest.map(|step| path_step(step, areas)).collect();
        let all = map::above(&self.parents, id);
        let has_hazards = |id: &Uuid| areas.get(id).is_some_and(|area| area.item.has_hazards());
        let has_hazard_above = all.iter().any(has_hazards);
        Some(InTree {
            parent: path.last().map(|step| step.id),
            is_placed: above.is_placed.unwrap_or_default(),
            place,
            around: Around::new(all, &lowest, has_hazard_above)?,
        })
    }

    /// The current ID, if it is inside and of this kind.
    fn find(&self, id: &str, what: What) -> Option<Uuid> {
        let id = Uuid::parse_str(id).ok()?;
        let id = self.old_ids.get(&id).copied().unwrap_or(id);
        (self.inside.get(&id) == Some(&what)).then_some(id)
    }

    fn children(&self, id: Uuid) -> &[Child] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }

    fn above(&self, id: Uuid) -> Above {
        let mut links = Vec::new();
        let mut visited = BTreeSet::new();
        let mut next = vec![id];
        while let Some(child) = next.pop() {
            // Each only once, so a loop ends.
            if !visited.insert(child) {
                continue;
            }
            for (parent, is_placed) in self.parents.get(&child).into_iter().flatten() {
                links.push((child, *parent, *is_placed));
                next.extend(*parent);
            }
        }
        tree::above(id, links)
    }

    /// How many climbs are in each of these areas, at any depth. Leaves out areas without
    /// climbs, as the query of the server.
    fn climb_counts(&self, children: &[Child]) -> BTreeMap<Uuid, i64> {
        let areas = child_ids(children, What::Area);
        let counts = areas.map(|area| (area, map::climb_count(&self.children, area)));
        to_map(counts.filter(|(_, count)| *count > 0))
    }

    fn load_route(&self, id: Uuid) -> Option<Loaded<Route>> {
        object::route(id, self.links.get(&id)?, &self.objects)
    }

    fn load_area(&self, id: Uuid) -> Option<Loaded<Area>> {
        object::area(id, self.links.get(&id)?, &self.objects)
    }

    fn load_areas(&self, ids: impl Iterator<Item = Uuid>) -> BTreeMap<Uuid, Loaded<Area>> {
        let ids = to_set(ids).into_iter();
        to_map(ids.filter_map(|id| Some((id, self.load_area(id)?))))
    }

    fn photos(&self, files: Vec<String>) -> Photos {
        let photos = files.iter();
        let photos =
            to_map(photos.filter_map(|file| Some((file.clone(), self.photos.get(file)?.clone()))));
        let climbs_on = files.iter();
        let climbs_on = to_map(
            climbs_on.filter_map(|file| Some((file.clone(), self.climbs_on.get(file)?.clone()))),
        );
        let ids = to_set(climbs_on.values().flatten().copied());
        let climbs = ids.into_iter().filter_map(|id| self.load_route(id));
        let climbs = climbs.collect();
        Photos::new(files, photos, climbs_on, climbs)
    }
}

/// The app uses the name of a copy as the name of a file, so nothing else may be in it.
fn is_image_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(digits, ending)| {
        is_sha256(digits) && IMAGE_TYPES.iter().any(|(_, known)| *known == ending)
    })
}

/// The areas in the paths. One can be there several times.
fn above_ids(above: &Above) -> impl Iterator<Item = Uuid> {
    above.paths.iter().flatten().map(|step| step.id)
}

/// Skips links to a source that this version does not know.
fn read_links(rows: Vec<(String, Uuid, bool)>) -> BTreeMap<Uuid, Links> {
    let mut links: BTreeMap<Uuid, Links> = BTreeMap::new();
    for (text, id, is_main) in rows {
        let Some(source) = Source::parse(&text) else {
            continue;
        };
        links.entry(id).or_default().add(source, is_main);
    }
    links
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const AREA: &str = "00000000-0000-0000-0000-00000000000a";
    const CLIMB: &str = "00000000-0000-0000-0000-00000000000c";
    const TIME: &str = "2026-01-01T00:00:00Z";

    /// An area with one climb, which has two objects.
    fn pack() -> Value {
        let object = |kind: &str, id: u64, climbing: &str| {
            json!({
                "kind": kind, "id": id, "version": 1, "edited_at": TIME,
                "latitude": 43.9, "longitude": -73.06,
                "tags": { "climbing": climbing, "name": format!("{climbing} {id}") },
                "nodes": [], "members": [], "license": "ODbL-1.0", "synced_at": TIME
            })
        };
        json!({
            "format": 1,
            "area": AREA,
            "inside": [[AREA, "area"], [CLIMB, "route"]],
            "around": [],
            "old_ids": [],
            "links": [["osm/node/1", CLIMB, true], ["osm/node/2", CLIMB, false],
                      ["osm/relation/3", AREA, true]],
            "tree": [[AREA, null, null, true], [CLIMB, AREA, null, true]],
            "osm": [object("node", 1, "route_bottom"), object("node", 2, "route_bottom"),
                    object("relation", 3, "crag")],
            "openbeta": [],
            "photos": []
        })
    }

    fn read(pack: &Value) -> Result<Reader, ReadError> {
        Reader::new(&pack.to_string(), "")
    }

    fn answer(text: Option<String>) -> Value {
        serde_json::from_str(&text.unwrap()).unwrap()
    }

    #[test]
    fn a_small_pack_gives_answers() {
        let reader = read(&pack()).unwrap();
        let area = answer(reader.area(AREA));
        assert_eq!(area["area"]["name"], "crag 3");
        assert_eq!(area["area"]["routes"][0]["id"], CLIMB);
        let route = answer(reader.route(CLIMB));
        assert_eq!(route["route"]["records"].as_array().unwrap().len(), 2);
        assert_eq!(route["route"]["paths"][0][0]["id"], AREA);
        for nothing in [
            reader.area(CLIMB),
            reader.route(AREA),
            reader.area("x"),
            reader.area(""),
            reader.route("00000000-0000-0000-0000-000000000001"),
            reader.photo("A.jpg"),
        ] {
            assert_eq!(nothing, None);
        }
    }

    #[test]
    fn another_format_is_not_read() {
        let error = |text: &str| Reader::new(text, "").err().unwrap();
        // Also if all other fields are different.
        let newer = r#"{"area": 1, "format": 2, "new": {}}"#;
        assert_eq!(error(newer), ReadError::OtherFormat(2));
        assert_eq!(error(newer).to_string(), "other format: 2");
        let mut old = pack();
        old["format"] = json!(0);
        assert_eq!(read(&old).err(), Some(ReadError::OtherFormat(0)));
    }

    #[test]
    fn a_damaged_text_is_an_error() {
        let mut without_format = pack();
        without_format.as_object_mut().unwrap().remove("format");
        let mut wrong_type = pack();
        wrong_type["osm"][0]["version"] = json!("1");
        let mut without_field = pack();
        without_field["osm"][0]
            .as_object_mut()
            .unwrap()
            .remove("synced_at");
        for text in [
            "<html>",
            "[]",
            &without_format.to_string(),
            &wrong_type.to_string(),
            &without_field.to_string(),
        ] {
            let error = Reader::new(text, "").err().unwrap();
            assert!(matches!(error, ReadError::Damaged(_)), "{text}: {error}");
            assert!(error.to_string().starts_with("damaged: "), "{error}");
        }
    }

    #[test]
    fn a_text_that_ends_early_never_crashes() {
        let text = pack().to_string();
        for length in 0..text.len() {
            if let Some(start) = text.get(..length) {
                let error = Reader::new(start, "").err();
                assert!(matches!(error, Some(ReadError::Damaged(_))), "{length}");
            }
        }
    }

    #[test]
    fn what_is_unknown_is_left_out() {
        let expected = read(&pack()).unwrap();
        let mut newer = pack();
        newer["new"] = json!([1, { "a": null }]);
        newer["osm"][0]["new"] = json!("x");
        let push = |list: &mut Value, value: Value| list.as_array_mut().unwrap().push(value);
        let mut object = newer["osm"][0].clone();
        object["kind"] = json!("area");
        push(&mut newer["osm"], object);
        push(
            &mut newer["inside"],
            json!(["00000000-0000-0000-0000-00000000000d", "gym"]),
        );
        push(&mut newer["links"], json!(["other/1", CLIMB, false]));
        push(&mut newer["links"], json!(["osm/area/1", CLIMB, false]));
        push(&mut newer["osm"][2]["members"], json!(["area", 1]));
        let newer = read(&newer).unwrap();
        assert_eq!(newer.area(AREA), expected.area(AREA));
        assert_eq!(newer.route(CLIMB), expected.route(CLIMB));
        assert_eq!(newer.area("00000000-0000-0000-0000-00000000000d"), None);
    }

    #[test]
    fn what_is_missing_is_left_out() {
        let mut part = pack();
        part["osm"].as_array_mut().unwrap().remove(1);
        let nowhere = "00000000-0000-0000-0000-0000000000ff";
        part["tree"][0][1] = json!(nowhere);
        let reader = read(&part).unwrap();
        let route = answer(reader.route(CLIMB));
        let records = route["route"]["records"].as_array().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["source"], "osm/node/1");
        assert_eq!(route["route"]["paths"], json!([]));
        assert_eq!(answer(reader.area(AREA))["area"]["name"], "crag 3");

        // Nothing is left of the climb.
        part["osm"].as_array_mut().unwrap().remove(0);
        let reader = read(&part).unwrap();
        assert_eq!(reader.route(CLIMB), None);
        assert_eq!(answer(reader.area(AREA))["area"]["routes"], json!([]));
    }

    #[test]
    fn a_loop_ends() {
        let mut odd = pack();
        odd["tree"][0][1] = json!(AREA);
        let reader = read(&odd).unwrap();
        assert_eq!(answer(reader.area(AREA))["area"]["id"], AREA);
        assert_eq!(answer(reader.route(CLIMB))["route"]["paths"], json!([]));
    }

    const OLD: &str = "00000000-0000-0000-0000-0000000000dd";

    /// A photo with a line of the climb.
    fn photo(file: &str, copy: Value) -> Value {
        json!({
            "file": file, "uploaded_at": TIME, "synced_at": TIME, "width": 4000, "height": 3000,
            "metadata": { "Artist": "A", "LicenseShortName": "CC0" },
            "climbs": [CLIMB], "copy": copy
        })
    }

    fn copy(name: &str) -> Value {
        json!({ "name": name, "width": 1920, "height": 1440, "bytes": 5 })
    }

    /// The climb has a line on each of the photos.
    fn pack_with_photos(photos: &[Value]) -> Value {
        let mut pack = pack();
        for (number, photo) in photos.iter().enumerate() {
            let suffix = if number == 0 {
                String::new()
            } else {
                format!(":{}", number + 1)
            };
            let file = photo["file"].as_str().unwrap();
            let tags = &mut pack["osm"][0]["tags"];
            tags[format!("wikimedia_commons{suffix}")] = json!(format!("File:{file}"));
            tags[format!("wikimedia_commons{suffix}:path")] = json!("0.1,0.2|0.3,0.4B");
        }
        pack["photos"] = json!(photos);
        pack
    }

    #[test]
    fn contents_name_everything_with_an_answer() {
        let mut pack = pack();
        // An old ID of something that is not inside leads nowhere.
        pack["old_ids"] = json!([
            [OLD, CLIMB],
            [
                "00000000-0000-0000-0000-0000000000ee",
                "00000000-0000-0000-0000-0000000000ff"
            ]
        ]);
        let reader = read(&pack).unwrap();
        let contents = answer(reader.contents());
        assert_eq!(contents["format"], json!(FORMAT));
        assert_eq!(contents["license"]["name"], "ODbL-1.0");
        assert_eq!(contents["attribution"].as_array().unwrap().len(), 2);
        assert_eq!(contents["area"], AREA);
        assert_eq!(contents["name"], "crag 3");
        assert_eq!(contents["climb_count"], 1);
        assert_eq!(contents["ids"], json!([AREA, CLIMB, OLD]));
        assert_eq!(contents["photos"], json!([]));
        assert_eq!(contents["images"], json!([]));
        assert_eq!(answer(reader.route(OLD))["route"]["id"], CLIMB);
    }

    #[test]
    fn contents_have_the_crags_and_map_files() {
        let mut pack = pack();
        // A pack from before the maps.
        let contents = answer(read(&pack).unwrap().contents());
        assert_eq!(contents["maps"], Value::Null);
        let crags = contents["crags"].as_array().unwrap();
        assert_eq!(crags.len(), 1);
        assert_eq!(crags[0]["id"], AREA);
        assert_eq!(crags[0]["name"], "crag 3");
        assert_eq!(crags[0]["climb_count"], 1);
        assert_eq!(crags[0]["above"], json!([]));

        let map = |name: &str| {
            json!({
                "name": name, "bytes": 5, "south": 1.5, "west": 2.0, "north": 3.0, "east": 4.0,
                "data_time": TIME
            })
        };
        let good = format!("x_20270101040000_{}.pmtiles", "0a".repeat(32));
        pack["maps"] = json!([map("../x.pmtiles"), map(&good)]);
        let contents = answer(read(&pack).unwrap().contents());
        assert_eq!(contents["maps"], json!([map(&good)]));
        pack["maps"] = json!([]);
        let contents = answer(read(&pack).unwrap().contents());
        assert_eq!(contents["maps"], json!([]));

        // The climb is also in an area that is not inside.
        let above = "00000000-0000-0000-0000-0000000000aa";
        pack["around"] = json!([[above, "area"]]);
        let tree = pack["tree"].as_array_mut().unwrap();
        tree.push(json!([CLIMB, above, null, true]));
        let contents = answer(read(&pack).unwrap().contents());
        assert_eq!(contents["crags"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn contents_leave_out_what_has_no_answer() {
        let mut part = pack();
        part["old_ids"] = json!([[OLD, CLIMB]]);
        // Both objects of the climb, and the name of the area.
        part["osm"].as_array_mut().unwrap().drain(..2);
        part["osm"][0]["tags"] = json!({ "climbing": "crag" });
        let contents = answer(read(&part).unwrap().contents());
        assert_eq!(contents["name"], Value::Null);
        assert_eq!(contents["climb_count"], 0);
        assert_eq!(contents["ids"], json!([AREA]));
    }

    #[test]
    fn contents_have_each_image_once() {
        let name = format!("{}.jpg", "0a".repeat(32));
        let mut no_author = photo("No author.jpg", copy(&format!("{}.png", "1".repeat(64))));
        no_author["metadata"] = json!({ "LicenseShortName": "CC0" });
        let photos = [
            photo("B.jpg", copy(&name)),
            photo("A.jpg", copy(&name)),
            photo("Without a copy.jpg", Value::Null),
            no_author,
        ];
        let reader = read(&pack_with_photos(&photos)).unwrap();
        let contents = answer(reader.contents());
        let files = ["A.jpg", "B.jpg", "Without a copy.jpg"];
        assert_eq!(contents["photos"], json!(files));
        assert_eq!(contents["images"], json!([{ "name": name, "bytes": 5 }]));
        for file in files {
            assert_eq!(answer(reader.photo(file))["photo"]["file"], file);
        }
        assert_eq!(reader.photo("No author.jpg"), None);
    }

    #[test]
    fn an_image_can_not_lead_out_of_its_folder() {
        let digits = "0123456789abcdef".repeat(4);
        for ending in ["jpg", "png", "webp"] {
            assert!(is_image_name(&format!("{digits}.{ending}")));
        }
        for name in [
            "../x.jpg".to_string(),
            format!("../{digits}.jpg"),
            format!("{}.jpg", &digits[1..]),
            format!("{digits}0.jpg"),
            format!("{}.jpg", digits.to_uppercase()),
            format!("{digits}.svg"),
            format!("{digits}.jpg/../x"),
            format!("{digits}.tar.jpg"),
            digits.clone(),
            String::new(),
        ] {
            assert!(!is_image_name(&name), "{name}");
            let reader = read(&pack_with_photos(&[photo("A.jpg", copy(&name))])).unwrap();
            let contents = answer(reader.contents());
            assert_eq!(contents["images"], json!([]), "{name}");
            assert_eq!(contents["photos"], json!(["A.jpg"]));
            assert_eq!(answer(reader.photo("A.jpg"))["photo"]["images"], json!([]));
        }
    }
}
