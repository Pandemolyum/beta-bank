//! The index of the search, and the answers from it.
//!
//! The server and the app make it from packs, with the same code. The rules for names, grades
//! and types are in `beta-core`. The design is in
//! `docs/designs/phase-2d-search-and-filters.md`.

use std::borrow::Cow;
use std::collections::BTreeMap;

use beta_core::area::Area;
use beta_core::grade::{Grade, GradeRange, System};
use beta_core::osm_join::What;
use beta_core::route::{Route, Style};
use beta_core::search::{Fit, NameFit, NameKey, grade_fit, name_fit, style_fit};
use serde_json::value::{RawValue, to_raw_value};
use uuid::Uuid;

use crate::json::{
    Answer, Content, InAreaJson, SearchEntryJson, SearchJson, SearchListJson, StepJson, area_entry,
    climb_summary,
};

/// More entries than this are not sent. The count has all.
const MAX_ENTRIES: usize = 100;
/// Longer texts are not read.
const MAX_TEXT: usize = 100;
/// How many old IDs can lead to each other. More would be a loop.
const MAX_OLD_IDS: usize = 10;

/// What is asked. All parts can be missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    /// `None` without letters and digits too.
    text: Option<NameKey>,
    /// The area of the limit.
    in_area: Option<Uuid>,
    /// These areas, and everything in them, are left out.
    without: Vec<Uuid>,
    styles: Vec<Style>,
    /// One for routes, one for boulders, or both.
    ranges: Vec<GradeRange>,
    has_topo: bool,
}

impl Question {
    /// From the part of an address after `?`. `None` if a part can't be read.
    ///
    /// Unknown parts are ignored. An empty value counts as missing, and of a part that is there
    /// twice, the first one counts.
    pub fn read(text: &str) -> Option<Question> {
        let value = |name: &str| -> Option<Cow<str>> {
            let mut parts = form_urlencoded::parse(text.as_bytes());
            let (_, value) = parts.find(|(part, _)| part == name)?;
            (!value.is_empty()).then_some(value)
        };
        let mut question = Question::default();
        if let Some(text) = value("q") {
            if text.chars().count() > MAX_TEXT {
                return None;
            }
            question.text = Some(NameKey::new(&text)).filter(|key| !key.is_empty());
        }
        if let Some(id) = value("in") {
            question.in_area = Some(Uuid::parse_str(&id).ok()?);
        }
        if let Some(ids) = value("without") {
            for id in ids.split(',') {
                question.without.push(Uuid::parse_str(id).ok()?);
            }
        }
        if let Some(names) = value("types") {
            for name in names.split(',') {
                question.styles.push(Style::from_name(name)?);
            }
        }
        for (name, is_for_boulders) in [("routes", false), ("boulders", true)] {
            if let Some(text) = value(name) {
                let range = read_range(&text)?;
                if range.is_for_boulders() != is_for_boulders {
                    return None;
                }
                question.ranges.push(range);
            }
        }
        if let Some(text) = value("topo") {
            if text != "true" {
                return None;
            }
            question.has_topo = true;
        }
        Some(question)
    }

    /// The limit is no filter.
    fn has_filter(&self) -> bool {
        self.has_topo || !self.styles.is_empty() || !self.ranges.is_empty()
    }
}

/// A system and two grades, such as `yds:5.10a:5.11a`. One of the grades can be empty.
fn read_range(text: &str) -> Option<GradeRange> {
    let mut parts = text.split(':');
    let (system, from, to) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let grade = |text| Some(text).filter(|text: &&str| !text.is_empty());
    GradeRange::new(System::from_name(system), grade(from), grade(to))
}

/// All climbs and areas of some packs, with only what a search needs. `Reader::add_to` fills
/// it.
#[derive(Default)]
pub struct SearchIndex {
    entries: Vec<Entry>,
    /// The places of `entries` in the list. `i64`, because a map of a new type makes the WASM
    /// package 5 KB larger.
    ids: BTreeMap<Uuid, i64>,
    /// The areas above what is inside, with their names. Never results, but they can be a limit.
    above: BTreeMap<Uuid, Option<String>>,
    old_ids: BTreeMap<Uuid, Uuid>,
}

struct Entry {
    id: Uuid,
    what: What,
    names: EntryNames,
    around: Around,
    grades: Vec<Grade>,
    styles: Vec<Style>,
    has_topo: bool,
    /// Its place in the order without a text. Empty for an area.
    place: String,
    /// The JSON of the climb or the area in every list, made once.
    json: Box<RawValue>,
}

struct EntryNames {
    /// The name that lists show. `None` if there is none, also if there are other names.
    listed: Option<(String, NameKey)>,
    others: Vec<(String, NameKey)>,
    /// The first name in lower case, for the order.
    sorted: String,
}

/// What is above a climb or an area.
#[derive(Clone)]
pub(crate) struct Around {
    /// All areas above, at any distance.
    above: Vec<Uuid>,
    /// The JSON of the two lowest areas in the first path. The lower one is last.
    path: Box<RawValue>,
    has_hazard_above: bool,
}

/// An entry that fits, in the order of its list.
struct Hit<'a> {
    /// The `NameFit`, or 0 without a text.
    fit: u8,
    /// The name, or the place without a text.
    order: &'a str,
    entry: &'a Entry,
    other_name: Option<&'a str>,
}

impl EntryNames {
    fn new(listed: Option<&str>, others: Vec<&str>) -> EntryNames {
        let key = |name: &str| (name.to_string(), NameKey::new(name));
        let first = listed.or(others.first().copied()).unwrap_or_default();
        EntryNames {
            sorted: first.to_lowercase(),
            listed: listed.map(key),
            others: others.into_iter().map(key).collect(),
        }
    }

    /// The best fit of all names, and the other name that has it, if it fits better than the
    /// name in lists.
    fn fit(&self, text: &NameKey) -> Option<(NameFit, Option<&str>)> {
        let listed = self.listed.as_ref();
        let mut best = listed.and_then(|(_, key)| Some((name_fit(text, key)?, None)));
        for (name, key) in &self.others {
            if let Some(fit) = name_fit(text, key)
                && best.is_none_or(|(other, _)| fit < other)
            {
                best = Some((fit, Some(name.as_str())));
            }
        }
        best
    }
}

impl Around {
    /// `None` if it can't be written as JSON.
    pub(crate) fn new(
        above: Vec<Uuid>,
        path: &[StepJson],
        has_hazard_above: bool,
    ) -> Option<Around> {
        Some(Around {
            above,
            path: to_raw_value(path).ok()?,
            has_hazard_above,
        })
    }
}

impl SearchIndex {
    /// The JSON of the answer. `None` if it can't be written.
    pub fn answer(&self, question: &Question) -> Option<String> {
        let limit = question.in_area.map(|id| self.current(id));
        let in_area = limit.and_then(|id| self.area(id));
        let mut lists: [Vec<Hit>; 4] = Default::default();
        // Nobody knows the area, so nothing is in it.
        let is_nowhere = limit.is_some() && in_area.is_none();
        let is_empty = question.text.is_none() && !question.has_filter();
        if !is_nowhere && !is_empty {
            let without: Vec<Uuid> = question
                .without
                .iter()
                .map(|id| self.current(*id))
                .collect();
            for entry in &self.entries {
                let above = &entry.around.above;
                let is_in_limit = limit.is_none_or(|id| above.contains(&id));
                let is_left_out = |id: &Uuid| entry.id == *id || above.contains(id);
                if is_in_limit
                    && !without.iter().any(is_left_out)
                    && let Some((list, hit)) = entry.find(question)
                    && let Some(list) = lists.get_mut(list as usize)
                {
                    list.push(hit);
                }
            }
        }
        let [areas, climbs, similar, unclear] = lists.map(list_json);
        let search = SearchJson {
            in_area,
            areas,
            climbs,
            similar,
            unclear,
        };
        serde_json::to_string(&Answer::new(Content::Search { search })).ok()
    }

    /// Also for one that is only above.
    fn area(&self, id: Uuid) -> Option<InAreaJson<'_>> {
        let is_area = |entry: &&Entry| entry.id == id && entry.what == What::Area;
        let name = match self.entries.iter().find(is_area) {
            Some(entry) => entry.names.listed.as_ref().map(|(name, _)| name),
            None => self.above.get(&id)?.as_ref(),
        };
        let name = name.map(String::as_str);
        Some(InAreaJson { id, name })
    }

    /// The ID that an old one leads to. Two packs can know different ones.
    fn current(&self, id: Uuid) -> Uuid {
        let mut current = id;
        for _ in 0..MAX_OLD_IDS {
            if self.ids.contains_key(&current) {
                break;
            }
            match self.old_ids.get(&current) {
                Some(next) => current = *next,
                None => break,
            }
        }
        current
    }

    /// An earlier pack has it, also under a newer ID.
    pub(crate) fn has(&self, id: Uuid) -> bool {
        self.ids.contains_key(&id) || self.old_ids.contains_key(&id)
    }

    /// `place` is its place in the order without a text. `None` if it can't be written as JSON.
    pub(crate) fn add_climb(
        &mut self,
        id: Uuid,
        route: &Route,
        around: Around,
        place: String,
        has_topo: bool,
    ) -> Option<()> {
        let grades = route.distinct_grades().into_iter();
        self.add(Entry {
            id,
            what: What::Route,
            names: EntryNames::new(route.name(), route.other_names()),
            around,
            grades: grades.map(|(_, grade)| grade.clone()).collect(),
            styles: route.styles().into_iter().cloned().collect(),
            has_topo,
            place,
            json: to_raw_value(&climb_summary(route)).ok()?,
        });
        Some(())
    }

    /// `None` if it can't be written as JSON.
    pub(crate) fn add_area(
        &mut self,
        id: Uuid,
        area: &Area,
        around: Around,
        is_placed: bool,
        climb_count: i64,
    ) -> Option<()> {
        let json = area_entry(is_placed, area, climb_count, Vec::new());
        self.add(Entry {
            id,
            what: What::Area,
            names: EntryNames::new(area.name(), area.other_names()),
            around,
            grades: Vec::new(),
            styles: Vec::new(),
            has_topo: false,
            place: String::new(),
            json: to_raw_value(&json).ok()?,
        });
        Some(())
    }

    fn add(&mut self, mut entry: Entry) {
        // An area above can have a newer ID in an earlier pack.
        for id in &mut entry.around.above {
            *id = self.current(*id);
        }
        self.ids.insert(entry.id, self.entries.len() as i64);
        self.entries.push(entry);
    }

    /// The areas above something that an earlier pack has. That one can know them under newer IDs,
    /// without saying which old ones lead there. So a search in an old one finds it too.
    pub(crate) fn add_around(&mut self, id: Uuid, above: Vec<Uuid>) {
        let id = self.current(id);
        let areas: Vec<Uuid> = above.into_iter().map(|area| self.current(area)).collect();
        let place = self
            .ids
            .get(&id)
            .and_then(|place| usize::try_from(*place).ok());
        if let Some(entry) = place.and_then(|place| self.entries.get_mut(place)) {
            let known = &mut entry.around.above;
            for area in areas {
                if area != id && !known.contains(&area) {
                    known.push(area);
                }
            }
        }
    }

    /// An area that is above something inside, and is not inside.
    pub(crate) fn add_above(&mut self, id: Uuid, name: Option<&str>) {
        let name = name.map(str::to_string);
        self.above.entry(id).or_insert(name);
    }

    /// Only after everything else of its pack.
    pub(crate) fn add_old_ids(&mut self, old_ids: &BTreeMap<Uuid, Uuid>) {
        for (old, current) in old_ids {
            self.old_ids.entry(*old).or_insert(*current);
        }
    }
}

/// The lists of an answer, in their order.
#[derive(Clone, Copy)]
enum List {
    Areas,
    Climbs,
    Similar,
    Unclear,
}

impl Entry {
    /// `None` if it does not fit.
    fn find(&self, question: &Question) -> Option<(List, Hit<'_>)> {
        let mut list = match self.what {
            // An area has no grade, type or topo.
            What::Area if question.has_filter() => return None,
            What::Area => List::Areas,
            What::Route => List::Climbs,
        };
        let (fit, order, other_name) = match &question.text {
            Some(text) => {
                let (fit, other_name) = self.names.fit(text)?;
                if fit == NameFit::Similar {
                    list = List::Similar;
                }
                (fit as u8, self.names.sorted.as_str(), other_name)
            }
            None => (0, self.place.as_str(), None),
        };
        if question.has_topo && !self.has_topo {
            return None;
        }
        let fits = [
            grade_fit(&self.grades, &question.ranges),
            style_fit(&self.styles, &question.styles),
        ];
        if fits.contains(&Fit::No) {
            return None;
        }
        if fits.contains(&Fit::Unclear) {
            list = List::Unclear;
        }
        let hit = Hit {
            fit,
            order,
            entry: self,
            other_name,
        };
        Some((list, hit))
    }
}

fn list_json(mut hits: Vec<Hit>) -> SearchListJson {
    hits.sort_by(|a, b| {
        let by_fit = a.fit.cmp(&b.fit);
        by_fit
            .then_with(|| a.order.cmp(b.order))
            .then_with(|| a.entry.id.cmp(&b.entry.id))
    });
    let items = hits.iter().take(MAX_ENTRIES).map(|hit| {
        let entry = hit.entry;
        let json = Some(&*entry.json);
        SearchEntryJson {
            climb: json.filter(|_| entry.what == What::Route),
            area: json.filter(|_| entry.what == What::Area),
            other_name: hit.other_name,
            path: &entry.around.path,
            has_hazard_above: entry.around.has_hazard_above,
        }
    });
    SearchListJson {
        count: hits.len(),
        items: items.collect(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::reader::Reader;

    const TIME: &str = "2026-01-01T00:00:00Z";
    /// Four empty lists.
    const NOTHING: [Vec<u64>; 4] = [const { Vec::new() }; 4];

    fn id(number: u64) -> String {
        Uuid::from_u128(number.into()).to_string()
    }

    /// A pack with made-up objects. Each has the number of its ID.
    struct Made(Value);

    impl Made {
        fn new(area: u64) -> Made {
            Made(json!({
                "format": 1, "area": id(area), "inside": [], "around": [], "old_ids": [],
                "links": [], "tree": [], "osm": [], "openbeta": [], "photos": []
            }))
        }

        fn push(&mut self, list: &str, value: Value) {
            self.0[list].as_array_mut().unwrap().push(value);
        }

        fn object(mut self, number: u64, parents: &[u64], tags: Value, climbing: &str) -> Made {
            let mut tags = tags;
            tags["climbing"] = json!(climbing);
            self.push(
                "links",
                json!([format!("osm/node/{number}"), id(number), true]),
            );
            self.push(
                "osm",
                json!({
                    "kind": "node", "id": number, "version": 1, "edited_at": TIME,
                    "latitude": 43.9, "longitude": -73.06, "tags": tags,
                    "nodes": [], "members": [], "license": "ODbL-1.0", "synced_at": TIME
                }),
            );
            // Along the wall in the order of the numbers.
            for parent in parents {
                self.push("tree", json!([id(number), id(*parent), number, true]));
            }
            if parents.is_empty() {
                self.push("tree", json!([id(number), null, null, true]));
            }
            self
        }

        fn area(self, number: u64, parents: &[u64], tags: Value) -> Made {
            let mut made = self.object(number, parents, tags, "crag");
            made.push("inside", json!([id(number), "area"]));
            made
        }

        fn above(self, number: u64, parents: &[u64], tags: Value) -> Made {
            let mut made = self.object(number, parents, tags, "area");
            made.push("around", json!([id(number), "area"]));
            made
        }

        fn climb(self, number: u64, parents: &[u64], tags: Value) -> Made {
            let mut made = self.object(number, parents, tags, "route_bottom");
            made.push("inside", json!([id(number), "route"]));
            made
        }

        fn old_id(mut self, old: u64, current: u64) -> Made {
            self.push("old_ids", json!([id(old), id(current)]));
            self
        }
    }

    fn name(name: &str) -> Value {
        json!({ "name": name })
    }

    fn graded(name: &str, grade: &str) -> Value {
        json!({ "name": name, "climbing:grade:yds_class": grade })
    }

    /// The newest pack is first.
    fn index(packs: &[&Made]) -> SearchIndex {
        let mut index = SearchIndex::default();
        for pack in packs {
            let reader = Reader::new(&pack.0.to_string(), "").unwrap();
            reader.add_to(&mut index);
        }
        index
    }

    fn ask(index: &SearchIndex, question: &str) -> Value {
        let question = Question::read(question).unwrap();
        let answer: Value = serde_json::from_str(&index.answer(&question).unwrap()).unwrap();
        answer["search"].clone()
    }

    /// The numbers of the climbs and areas in a list.
    fn numbers(search: &Value, list: &str) -> Vec<u64> {
        let items = search[list]["items"].as_array().unwrap().iter();
        let numbers = items.map(|item| {
            let (climb, area) = (&item["climb"], &item["area"]);
            assert!(climb.is_null() != area.is_null(), "{item}");
            let id = climb["id"].as_str().or(area["id"].as_str()).unwrap();
            Uuid::parse_str(id).unwrap().as_u128() as u64
        });
        numbers.collect()
    }

    /// The numbers in all four lists.
    fn all(search: &Value) -> [Vec<u64>; 4] {
        ["areas", "climbs", "similar", "unclear"].map(|list| numbers(search, list))
    }

    /// A state (1) above a region (2) with two crags (3 and 4).
    fn region() -> Made {
        Made::new(2)
            .above(1, &[], name("Long State"))
            .area(2, &[1], name("Gorge"))
            .area(3, &[2], name("Long Wall"))
            .area(
                4,
                &[2],
                json!({ "name": "Box", "climbing:hazard:rockfall": "yes" }),
            )
            .climb(10, &[3], graded("Long Way", "5.10a"))
            .climb(11, &[3], graded("Creep Show", "5.9"))
            .climb(12, &[4], name("Longer"))
            .climb(13, &[4], graded("Ling", "5.12a"))
    }

    #[test]
    fn a_name_is_found_in_the_order_of_its_fit() {
        let index = index(&[&region()]);
        let found = ask(&index, "q=long");
        assert_eq!(all(&found), [vec![3], vec![10, 12], vec![13], vec![]]);
        assert_eq!(found["in_area"], Value::Null);
        let area = &found["areas"]["items"][0];
        assert_eq!(area["area"]["climb_count"], 2);
        assert_eq!(area["area"]["is_placed"], true);
        assert_eq!(area["area"]["first_climbs"], json!([]));
        assert_eq!(area["has_hazard_above"], false);
        let path: Vec<&Value> = area["path"].as_array().unwrap().iter().collect();
        assert_eq!(
            [&path[0]["name"], &path[1]["name"]],
            ["Long State", "Gorge"]
        );

        // Only the two lowest areas, and a hazard of an area above.
        let longer = &found["climbs"]["items"][1];
        assert_eq!(longer["climb"]["name"], "Longer");
        assert_eq!(longer["path"].as_array().unwrap().len(), 2);
        assert_eq!(longer["path"][1]["id"], id(4));
        assert_eq!(longer["path"][1]["has_hazards"], true);
        assert_eq!(longer["has_hazard_above"], true);
        assert_eq!(longer["other_name"], Value::Null);

        // An exact name is first, also if another one is before it in the alphabet.
        let more = region().climb(14, &[4], name("Long"));
        let found = ask(&self::index(&[&more]), "q=LONG");
        assert_eq!(numbers(&found, "climbs"), [14, 10, 12]);
    }

    #[test]
    fn a_climb_in_two_packs_is_there_once() {
        let older = region().climb(14, &[3], name("Only Older"));
        let mut newer = region();
        newer.0["osm"][4]["tags"]["name"] = json!("Long Renamed");
        let index = index(&[&newer, &older]);
        let found = ask(&index, "q=long");
        assert_eq!(numbers(&found, "climbs"), [10, 12]);
        assert_eq!(found["climbs"]["items"][0]["climb"]["name"], "Long Renamed");
        assert_eq!(numbers(&ask(&index, "q=only older"), "climbs"), [14]);
    }

    #[test]
    fn a_newer_pack_knows_the_old_id() {
        let newer = Made::new(20)
            .area(20, &[], name("New Crag"))
            .climb(21, &[20], name("Creep Show"))
            .old_id(30, 20)
            .old_id(31, 21);
        // The same crag and climb with their old IDs, and one more climb.
        let older = Made::new(30)
            .area(30, &[], name("New Crag"))
            .climb(31, &[30], name("Creep Show"))
            .climb(32, &[30], name("Creep Away"))
            .old_id(33, 30);
        let index = index(&[&newer, &older]);
        let found = ask(&index, "q=creep");
        assert_eq!(numbers(&found, "climbs"), [32, 21]);
        assert_eq!(numbers(&ask(&index, "q=new crag"), "areas"), [20]);
        // Also from an old ID to an old ID, and for what the older pack has in this area.
        for area in [20, 30, 33] {
            let found = ask(&index, &format!("q=creep&in={}", id(area)));
            assert_eq!(numbers(&found, "climbs"), [32, 21], "{area}");
            assert_eq!(
                found["in_area"],
                json!({ "id": id(20), "name": "New Crag" })
            );
            let found = ask(&index, &format!("q=creep&without={}", id(area)));
            assert_eq!(all(&found), NOTHING, "{area}");
        }
    }

    #[test]
    fn an_older_pack_adds_its_areas_above() {
        // The region 2 has become 20 since the older download, and the newer one is only the crag
        // in it. So no pack says that 2 leads to 20.
        let newer = Made::new(3)
            .above(20, &[], name("Gorge"))
            .area(3, &[20], name("Long Wall"))
            .climb(10, &[3], graded("Long Way", "5.10a"));
        let index = index(&[&newer, &region()]);
        for area in [1, 2, 3, 20] {
            let found = ask(&index, &format!("q=long+way&in={}", id(area)));
            assert_eq!(numbers(&found, "climbs"), [10], "{area}");
        }
        // Each is there only once, and with what the newer pack says.
        let found = ask(&index, "q=long");
        assert_eq!(all(&found), [vec![3], vec![10, 12], vec![13], vec![]]);
        assert_eq!(found["climbs"]["items"][0]["path"][0]["id"], id(20));
    }

    #[test]
    fn a_climb_in_two_areas_is_found_in_both() {
        let index = index(&[&region().climb(14, &[3, 4], name("Shared"))]);
        for area in [1, 2, 3, 4] {
            let found = ask(&index, &format!("q=shared&in={}", id(area)));
            assert_eq!(numbers(&found, "climbs"), [14], "{area}");
        }
        assert_eq!(numbers(&ask(&index, "q=shared"), "climbs"), [14]);
    }

    #[test]
    fn an_area_above_can_be_a_limit_but_no_result() {
        let index = index(&[&region()]);
        let inside = ask(&index, &format!("q=long&in={}", id(1)));
        assert_eq!(
            inside["in_area"],
            json!({ "id": id(1), "name": "Long State" })
        );
        let everywhere = ask(&index, "q=long");
        assert_eq!(all(&inside), all(&everywhere));
        assert!(!numbers(&everywhere, "areas").contains(&1));
        // The area of the limit is no result, and upper case does not matter.
        let uuid = "00000000-0000-0000-0000-00000000000A";
        let made = Made::new(10).area(10, &[], name("Long"));
        let found = ask(&self::index(&[&made]), &format!("q=long&in={uuid}"));
        assert_eq!(all(&found), NOTHING);
        assert_eq!(found["in_area"]["id"], id(10));
    }

    #[test]
    fn nothing_is_in_an_unknown_area() {
        let index = index(&[&region()]);
        // Also the ID of a climb.
        for limit in [99, 10] {
            let found = ask(&index, &format!("q=long&in={}", id(limit)));
            assert_eq!(all(&found), NOTHING);
            assert_eq!(found["in_area"], Value::Null);
        }
    }

    #[test]
    fn areas_can_be_left_out() {
        let index = index(&[&region()]);
        let found = ask(&index, &format!("q=long&without={},{}", id(3), id(99)));
        assert_eq!(all(&found), [vec![], vec![12], vec![13], vec![]]);
        let found = ask(&index, &format!("q=long&without={},{}", id(3), id(4)));
        assert_eq!(all(&found), NOTHING);
    }

    #[test]
    fn the_name_that_fits_better_is_told() {
        let others = |main: &str, other: &str| json!({ "name": main, "alt_name": other });
        let index = index(&[&Made::new(1)
            .area(1, &[], name("Crag"))
            .climb(10, &[1], others("Creep Show", "Night Train"))
            .climb(11, &[1], others("Night", "Nights"))
            .climb(12, &[1], others("The Night", "Night"))
            .climb(13, &[1], json!({ "alt_name": "Nameless Night" }))]);
        let other_name = |question: &str, number: u64| {
            let found = ask(&index, question);
            let place = numbers(&found, "climbs").iter().position(|n| *n == number);
            found["climbs"]["items"][place.unwrap()]["other_name"].clone()
        };
        assert_eq!(other_name("q=night train", 10), "Night Train");
        // The listed name fits better, and both fit equally well.
        assert_eq!(other_name("q=night", 11), Value::Null);
        assert_eq!(other_name("q=nig", 11), Value::Null);
        assert_eq!(other_name("q=night", 12), "Night");
        assert_eq!(other_name("q=nameless", 13), "Nameless Night");
        // Without a text.
        let found = ask(&index, "types=sport");
        assert_eq!(numbers(&found, "unclear"), [10, 11, 12, 13]);
        assert_eq!(found["unclear"]["items"][0]["other_name"], Value::Null);
    }

    #[test]
    fn only_a_photo_that_can_be_shown_counts() {
        let line = |file: &str| {
            json!({
                "name": file, "wikimedia_commons": format!("File:{file}"),
                "wikimedia_commons:path": "0.1,0.2|0.3,0.4B"
            })
        };
        let photo = |file: &str, climb: u64, metadata: Value| {
            json!({
                "file": file, "uploaded_at": TIME, "synced_at": TIME, "width": 4, "height": 3,
                "metadata": metadata, "climbs": [id(climb)], "copy": null
            })
        };
        let mut made = Made::new(1)
            .area(1, &[], name("Crag"))
            .climb(10, &[1], line("Good.jpg"))
            .climb(11, &[1], line("No author.jpg"))
            .climb(12, &[1], line("Not in the pack.jpg"))
            .climb(13, &[1], name("Without a photo"));
        let complete = json!({ "Artist": "A", "LicenseShortName": "CC0" });
        made.push("photos", photo("Good.jpg", 10, complete));
        let no_author = json!({ "LicenseShortName": "CC0" });
        made.push("photos", photo("No author.jpg", 11, no_author));
        let found = ask(&index(&[&made]), "topo=true");
        assert_eq!(all(&found), [vec![], vec![10], vec![], vec![]]);
    }

    #[test]
    fn a_filter_has_the_order_of_the_crags() {
        // Two crags with the same name, a climb next to them, and a crag without a name.
        let index = index(&[&Made::new(1)
            .area(1, &[], name("Gorge"))
            .area(2, &[1], name("same"))
            .area(3, &[1], name("Same"))
            .area(4, &[1], json!({}))
            .area(5, &[1], name("Another"))
            .climb(23, &[2], graded("Z", "5.9"))
            .climb(30, &[3], graded("Y", "5.9"))
            .climb(31, &[2], graded("X", "5.9"))
            .climb(32, &[3], json!({ "climbing:grade:yds_class": "5.9" }))
            .climb(33, &[4], graded("W", "5.9"))
            .climb(34, &[1], graded("V", "5.9"))
            .climb(35, &[5], graded("U", "5.9"))
            .climb(36, &[5], graded("T", "5.10a"))]);
        let found = ask(&index, "routes=yds:5.9:5.9");
        let expected = vec![34, 35, 23, 31, 30, 32, 33];
        assert_eq!(all(&found), [vec![], expected, vec![], vec![]]);
        assert_eq!(found["climbs"]["items"][5]["climb"]["name"], Value::Null);
    }

    #[test]
    fn what_is_unclear_has_its_own_list() {
        let sport = |mut tags: Value| {
            tags["climbing:sport"] = json!("yes");
            tags
        };
        let index = index(&[&Made::new(1)
            .area(1, &[], name("Creep Crag"))
            .climb(10, &[1], sport(graded("Creep", "5.9")))
            .climb(11, &[1], sport(name("Creep")))
            .climb(12, &[1], sport(name("Creap")))
            .climb(13, &[1], graded("Creep", "5.9"))
            .climb(14, &[1], graded("Creep", "5.12a"))
            .climb(15, &[1], graded("Crepe", "5.9"))
            .climb(16, &[1], sport(graded("Creep", "3rd")))]);
        let found = ask(&index, "q=creep&routes=yds:5.8:5.10");
        // An area has no grade. A similar name without a grade is only unclear.
        assert_eq!(
            all(&found),
            [vec![], vec![10, 13], vec![15], vec![11, 16, 12]]
        );
        let found = ask(&index, "routes=yds:5.8:5.10&types=sport,trad");
        // The type of 14 is missing, but its grade rules it out.
        assert_eq!(
            all(&found),
            [vec![], vec![10], vec![], vec![11, 12, 13, 15, 16]]
        );
    }

    #[test]
    fn a_loop_and_a_missing_path_end() {
        let looped = Made::new(1)
            .area(1, &[2], name("One"))
            .area(2, &[1], name("Two"))
            .climb(10, &[2], graded("Creep", "5.9"));
        let index = index(&[&looped]);
        let found = ask(&index, "q=creep");
        assert_eq!(numbers(&found, "climbs"), [10]);
        assert_eq!(found["climbs"]["items"][0]["path"], json!([]));
        for area in [1, 2] {
            let found = ask(&index, &format!("routes=yds:5.9:&in={}", id(area)));
            assert_eq!(numbers(&found, "climbs"), [10]);
        }
        // An area that is not in the pack.
        let odd = Made::new(1)
            .area(1, &[], name("One"))
            .climb(10, &[99], name("Creep"));
        assert_eq!(
            numbers(&ask(&self::index(&[&odd]), "q=creep"), "climbs"),
            [10]
        );
    }

    #[test]
    fn what_has_no_object_is_left_out() {
        let mut made = region();
        for (what, number) in [("route", 98), ("area", 99)] {
            made.push("inside", json!([id(number), what]));
            made.push("tree", json!([id(number), id(3), null, true]));
        }
        let index = index(&[&made]);
        assert_eq!(index.entries.len(), 7);
        let found = ask(&index, &format!("q=long&in={}", id(99)));
        assert_eq!(found["in_area"], Value::Null);
    }

    #[test]
    fn a_long_list_has_its_first_entries_and_the_count() {
        for (climbs, items) in [(100, 100), (101, 100)] {
            let mut made = Made::new(1).area(1, &[], name("Crag"));
            for number in 0..climbs {
                made = made.climb(1000 + number, &[1], graded("Creep", "5.9"));
            }
            let index = index(&[&made]);
            for question in ["q=creep", "routes=yds:5.9:5.9"] {
                let found = ask(&index, question);
                assert_eq!(found["climbs"]["count"], climbs);
                let expected: Vec<u64> = (1000..1000 + items).collect();
                assert_eq!(numbers(&found, "climbs"), expected);
            }
        }
    }

    #[test]
    fn nothing_is_asked() {
        let index = index(&[&region()]);
        let limit = format!("in={}", id(3));
        for question in ["", "q=", "q=%3F%3F%3F", "types=", "new=1", &limit] {
            let found = ask(&index, question);
            assert_eq!(all(&found), NOTHING, "{question}");
            let is_limited = question == limit;
            assert_eq!(found["in_area"]["name"] == "Long Wall", is_limited);
        }
        let empty = ask(&SearchIndex::default(), "q=long&types=sport");
        assert_eq!(all(&empty), NOTHING);
    }

    #[test]
    fn a_question_has_the_form_of_an_address() {
        let question = Question::read(
            "q=creep+sh%C3%B3w&types=sport,top_rope&routes=yds%3A5.10a%3A5.11a&boulders=hueco::V3\
             &topo=true&in=00000000-0000-0000-0000-000000000001&q=other\
             &without=00000000-0000-0000-0000-000000000002,00000000-0000-0000-0000-000000000003",
        );
        let range = |system: &str, from, to| GradeRange::new(System::from_name(system), from, to);
        let expected = Question {
            text: Some(NameKey::new("creep show")),
            in_area: Some(Uuid::from_u128(1)),
            without: vec![Uuid::from_u128(2), Uuid::from_u128(3)],
            styles: vec![Style::Sport, Style::TopRope],
            ranges: vec![
                range("yds", Some("5.10a"), Some("5.11a")).unwrap(),
                range("hueco", None, Some("V3")).unwrap(),
            ],
            has_topo: true,
        };
        assert_eq!(question, Some(expected));
        assert_eq!(
            Question::read("types=&new=1&in="),
            Some(Question::default())
        );
        // Of a part that is there twice, the first one counts, also if it is empty.
        assert_eq!(Question::read("topo=&topo=1"), Some(Question::default()));
        for (text, plain) in [("q=7a%2B", "7a+"), ("q=%E2%80%99x", "’x")] {
            let text = Question::read(text).unwrap().text;
            assert_eq!(text, Some(NameKey::new(plain)));
        }
        // Letters are counted, and not bytes.
        let long = |count: usize| format!("q={}", "%C3%A9".repeat(count));
        assert!(Question::read(&long(100)).is_some());
        assert_eq!(Question::read(&long(101)), None);
        for wrong in [
            "routes=yds:5.99:",
            "routes=yds:5.9",
            "routes=yds::",
            "routes=yds:5.9:5.10:5.11",
            "routes=yds:5.11a:5.10a",
            "routes=hueco:V3:",
            "boulders=yds:5.9:",
            "routes=saxon:VI:",
            "in=x",
            "without=x",
            "without=00000000-0000-0000-0000-000000000002,",
            "types=sprot",
            "types=sport,",
            "topo=1",
        ] {
            assert_eq!(Question::read(wrong), None, "{wrong}");
        }
    }
}
