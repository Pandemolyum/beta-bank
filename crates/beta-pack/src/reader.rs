//! Answers questions from a pack, with the same texts as the server.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use beta_core::area::Area;
use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::{OsmElement, What};
use beta_core::photo::{self, CommonsFile};
use beta_core::route::Route;
use beta_core::source::Source;
use serde::Deserialize;
use uuid::Uuid;

use crate::answer::{self, AreaParts, Photos, areas_with_first_climbs, files, sorted_routes};
use crate::format::{FORMAT, OpenBetaRow, OsmRow, Pack, PhotoRow};
use crate::object::{self, Links, Loaded, Objects, Stored};
use crate::photo::{Image, LoadedPhoto};
use crate::tree::{self, Above, Child};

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
    inside: BTreeMap<Uuid, What>,
    old_ids: BTreeMap<Uuid, Uuid>,
    links: BTreeMap<Uuid, Links>,
    objects: Objects,
    /// In the order of their IDs, as the server loads them.
    children: BTreeMap<Uuid, Vec<Child>>,
    /// The parents of each area and climb, and if it is placed there.
    parents: BTreeMap<Uuid, Vec<(Option<Uuid>, bool)>>,
    photos: BTreeMap<String, LoadedPhoto>,
    climbs_on: BTreeMap<String, Vec<Uuid>>,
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
        let pack: Pack = serde_json::from_str(pack)?;
        let inside = pack.inside.into_iter();
        let inside: BTreeMap<Uuid, What> = inside
            .filter_map(|(id, what)| Some((id, what.read()?)))
            .collect();

        let mut tree = pack.tree;
        tree.sort();
        let mut children: BTreeMap<Uuid, Vec<Child>> = BTreeMap::new();
        let mut parents: BTreeMap<Uuid, Vec<(Option<Uuid>, bool)>> = BTreeMap::new();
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
        for row in pack.photos {
            climbs_on.insert(row.file.clone(), row.climbs.clone());
            if let Some(photo) = read_photo(&row, images) {
                photos.insert(row.file, photo);
            }
        }
        Ok(Reader {
            inside,
            old_ids: pack.old_ids.into_iter().collect(),
            links: read_links(pack.links),
            objects: Objects {
                osm: pack.osm.into_iter().filter_map(read_osm).collect(),
                openbeta: pack
                    .openbeta
                    .into_iter()
                    .filter_map(read_openbeta)
                    .collect(),
            },
            children,
            parents,
            photos,
            climbs_on,
        })
    }

    /// The text that the server sends for an area. `None` if it is not inside.
    pub fn area(&self, id: &str) -> Option<String> {
        let id = self.find(id, What::Area)?;
        let above = self.above(id);
        let children = self.children(id).to_vec();
        let climb_counts = self.climb_counts(&children);
        let in_areas: BTreeMap<Uuid, Vec<Child>> =
            areas_with_first_climbs(&children, &climb_counts)
                .into_iter()
                .map(|area| (area, self.children(area).to_vec()))
                .collect();
        let of_kind = |children: &[Child], what: What| -> BTreeSet<Uuid> {
            let children = children.iter().filter(|child| child.what == what);
            children.map(|child| child.id).collect()
        };
        let mut areas = self.areas_in(&above);
        for id in of_kind(&children, What::Area).into_iter().chain([id]) {
            areas.extend(self.load_area(id).map(|area| (id, area)));
        }
        let mut route_ids = of_kind(&children, What::Route);
        for children in in_areas.values() {
            route_ids.extend(of_kind(children, What::Route));
        }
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
        let areas = self.areas_in(&above);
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

    /// How many climbs are in each of these areas, at any depth. As the query of the server,
    /// counts a climb in two areas once, and leaves out areas without climbs.
    fn climb_counts(&self, children: &[Child]) -> BTreeMap<Uuid, i64> {
        let areas = children.iter().filter(|child| child.what == What::Area);
        let counts = areas.map(|area| {
            let mut count = 0;
            let mut visited = BTreeSet::from([area.id]);
            let mut next = vec![area.id];
            while let Some(id) = next.pop() {
                for child in self.children(id) {
                    if visited.insert(child.id) {
                        count += i64::from(child.what == What::Route);
                        next.push(child.id);
                    }
                }
            }
            (area.id, count)
        });
        counts.filter(|(_, count)| *count > 0).collect()
    }

    fn load_route(&self, id: Uuid) -> Option<Loaded<Route>> {
        object::route(id, self.links.get(&id)?, &self.objects)
    }

    fn load_area(&self, id: Uuid) -> Option<Loaded<Area>> {
        object::area(id, self.links.get(&id)?, &self.objects)
    }

    fn areas_in(&self, above: &Above) -> BTreeMap<Uuid, Loaded<Area>> {
        let steps: BTreeSet<Uuid> = above.paths.iter().flatten().map(|step| step.id).collect();
        let steps = steps.into_iter();
        steps
            .filter_map(|id| Some((id, self.load_area(id)?)))
            .collect()
    }

    fn photos(&self, files: Vec<String>) -> Photos {
        let photos = files
            .iter()
            .filter_map(|file| Some((file.clone(), self.photos.get(file)?.clone())))
            .collect();
        let climbs_on: BTreeMap<String, Vec<Uuid>> = files
            .iter()
            .filter_map(|file| Some((file.clone(), self.climbs_on.get(file)?.clone())))
            .collect();
        let ids: BTreeSet<Uuid> = climbs_on.values().flatten().copied().collect();
        let climbs = ids.into_iter().filter_map(|id| self.load_route(id));
        let climbs = climbs.collect();
        Photos::new(files, photos, climbs_on, climbs)
    }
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

fn read_osm(row: OsmRow) -> Option<(beta_core::osm_join::OsmId, Stored<OsmElement>)> {
    let kind = row.kind.read()?;
    let members = row.members.into_iter();
    let object = OsmElement {
        kind,
        id: row.id,
        version: row.version,
        latitude: row.latitude,
        longitude: row.longitude,
        tags: row.tags,
        nodes: row.nodes,
        members: members
            .filter_map(|(kind, id)| Some((kind.read()?, id)))
            .collect(),
    };
    let stored = Stored {
        object,
        synced_at: row.synced_at,
        missing_since: None,
        edited_at: Some(row.edited_at),
    };
    Some(((kind, row.id), stored))
}

fn read_openbeta(row: OpenBetaRow) -> Option<(object::OpenBetaId, Stored<OpenBetaObject>)> {
    let key = (row.kind.read()?, row.uuid.clone());
    let stored = Stored {
        object: OpenBetaObject {
            uuid: row.uuid,
            parent: row.parent,
            latitude: row.latitude,
            longitude: row.longitude,
            fields: row.fields,
        },
        synced_at: row.synced_at,
        missing_since: None,
        edited_at: None,
    };
    Some((key, stored))
}

/// `None` without a complete credit.
fn read_photo(row: &PhotoRow, images: &str) -> Option<LoadedPhoto> {
    let stored = CommonsFile {
        title: format!("File:{}", row.file),
        timestamp: row.uploaded_at.clone(),
        width: row.width,
        height: row.height,
        metadata: row.metadata.clone(),
    };
    let copy = row.copy.iter().map(|copy| Image {
        width: copy.width,
        height: copy.height,
        url: format!("{images}{}", copy.name),
    });
    Some(LoadedPhoto {
        photo: photo::read(&stored, &row.synced_at).ok()?,
        images: copy.collect(),
    })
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
        let text = pack().to_string();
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
            "",
            "<html>",
            "[]",
            &text[..text.len() - 1],
            &text[..text.len() / 2],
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
                assert!(Reader::new(start, "").is_err(), "{length}");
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
}
