//! The map files, and which areas are points on the map.
//!
//! The server and the reader of packs call the same functions. The design is in
//! `docs/designs/phase-2c-map-view.md`.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::Area;
use beta_core::osm_join::What;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::format::is_sha256;
pub use crate::json::CragEntry;
use crate::json::area_entry;
use crate::object::Loaded;
use crate::tree::Child;

/// The links of the tree from above: what is directly in each area.
pub type Children = BTreeMap<Uuid, Vec<Child>>;
/// The same links from below: the parents of each area and climb, and if it is placed there.
pub type Parents = BTreeMap<Uuid, Vec<(Option<Uuid>, bool)>>;

const ENDING: &str = ".pmtiles";

/// A map file, in the answer of `/v1/map` and in a pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MapRow {
    pub name: String,
    pub bytes: u32,
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
    /// Of the OSM data in it.
    pub data_time: String,
}

/// A region in lower case, 14 digits, and 64 hexadecimal digits in lower case, with `_`
/// between them, and `.pmtiles` at the end. A region has only letters, digits and `-`.
pub fn is_map_name(name: &str) -> bool {
    let Some(name) = name.strip_suffix(ENDING) else {
        return false;
    };
    let mut parts = name.split('_');
    let (Some(region), Some(time), Some(digits), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let in_region = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
    !region.is_empty()
        && region.bytes().all(in_region)
        && time.len() == 14
        && time.bytes().all(|byte| byte.is_ascii_digit())
        && is_sha256(digits)
}

/// The areas with a climb that is sorted directly into them. Those with a position are crags.
pub fn with_sorted_climbs(children: &Children) -> Vec<Uuid> {
    let is_sorted = |child: &Child| child.what == What::Route && child.is_placed;
    let areas = children.iter();
    let areas = areas.filter(|(_, children)| children.iter().any(is_sorted));
    areas.map(|(id, _)| *id).collect()
}

/// Every area with a position and with a climb that is sorted directly into it. By ID.
/// `areas` has only those that can be a crag. The reader gives those inside the pack.
pub fn crags<'a>(
    children: &Children,
    parents: &Parents,
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
) -> Vec<CragEntry<'a>> {
    let mut crags = Vec::new();
    for id in with_sorted_climbs(children) {
        let Some(area) = areas.get(&id).map(|area| &area.item) else {
            continue;
        };
        if area.place().is_none() {
            continue;
        }
        let climb_count = climb_count(children, id);
        crags.push(CragEntry {
            area: area_entry(is_placed(parents, id), area, climb_count, Vec::new()),
            places_apart: area.places_apart().map(|metres| metres.round() as u32),
            above: above(parents, id),
        });
    }
    crags
}

/// How many climbs are in an area, at any depth. As the query of the server, counts a climb
/// in two areas once.
pub fn climb_count(children: &Children, area: Uuid) -> i64 {
    let mut count = 0;
    let mut visited = BTreeSet::new();
    visited.insert(area);
    let mut next = vec![area];
    while let Some(id) = next.pop() {
        for child in children.get(&id).into_iter().flatten() {
            // Each only once, so a loop ends.
            if visited.insert(child.id) {
                count += i64::from(child.what == What::Route);
                next.push(child.id);
            }
        }
    }
    count
}

/// That of the page of the area: of the lowest parent, where no parent is the last one.
fn is_placed(parents: &Parents, id: Uuid) -> bool {
    let parents = parents.get(&id).into_iter().flatten();
    let first = parents.min_by_key(|(parent, _)| (parent.is_none(), *parent));
    first.is_some_and(|(_, is_placed)| *is_placed)
}

/// All areas above, each once and without itself. Sorted.
fn above(parents: &Parents, id: Uuid) -> Vec<Uuid> {
    let mut visited = BTreeSet::new();
    let mut next = vec![id];
    while let Some(child) = next.pop() {
        for (parent, _) in parents.get(&child).into_iter().flatten() {
            if let Some(parent) = parent
                && visited.insert(*parent)
            {
                next.push(*parent);
            }
        }
    }
    // Not with `remove`, which would make the WASM package 4 KB larger.
    visited.into_iter().filter(|other| *other != id).collect()
}

#[cfg(test)]
mod tests {
    use beta_core::area::{AreaKind, AreaRecord};
    use beta_core::route::{Place, PlaceKind};
    use beta_core::source::{OsmKind, Source, SourceInfo};
    use serde_json::{Value, json};

    use super::*;

    fn id(number: u128) -> Uuid {
        Uuid::from_u128(number)
    }

    /// An area with a record at each of these latitudes. `None` is one without a position.
    fn area(number: u128, latitudes: &[Option<f64>]) -> (Uuid, Loaded<Area>) {
        let mut area = Area::new(id(number).to_string());
        for (record, latitude) in (1..).zip(latitudes) {
            let info = SourceInfo {
                source: Source::Osm(OsmKind::Node, record),
                version: None,
                license: "ODbL-1.0".to_string(),
                synced_at: "2026-12-24T00:00:00Z".to_string(),
                original: BTreeMap::new(),
            };
            let mut record = AreaRecord::new(info, AreaKind::Crag);
            record.place = latitude.map(|latitude| Place {
                latitude,
                longitude: -83.7,
                what: PlaceKind::Centre,
            });
            area.set_record(record);
        }
        let loaded = Loaded {
            item: area,
            missing_since: BTreeMap::new(),
            edited_at: BTreeMap::new(),
        };
        (id(number), loaded)
    }

    /// From a child, its kind, its parent, and if it is placed there.
    fn tree(links: &[(u128, What, Option<u128>, bool)]) -> (Children, Parents) {
        let (mut children, mut parents) = (Children::new(), Parents::new());
        for (child, what, parent, is_placed) in links {
            let parent = parent.map(id);
            let own = parents.entry(id(*child)).or_default();
            own.push((parent, *is_placed));
            if let Some(parent) = parent {
                children.entry(parent).or_default().push(Child {
                    id: id(*child),
                    what: *what,
                    wall_order: None,
                    is_placed: *is_placed,
                });
            }
        }
        (children, parents)
    }

    fn found(links: &[(u128, What, Option<u128>, bool)], areas: &[(Uuid, Loaded<Area>)]) -> Value {
        let (children, parents) = tree(links);
        let areas = areas.iter().cloned().collect();
        serde_json::to_value(crags(&children, &parents, &areas)).unwrap()
    }

    fn ids(crags: &Value) -> Vec<&str> {
        let crags = crags.as_array().unwrap().iter();
        crags.map(|crag| crag["id"].as_str().unwrap()).collect()
    }

    const PLACE: &[Option<f64>] = &[Some(37.7)];

    #[test]
    fn a_crag_has_a_sorted_climb_and_a_position() {
        let links = [
            (1, What::Area, None, true),
            // Only areas, and a climb that is not sorted.
            (2, What::Area, Some(1), true),
            (100, What::Route, Some(1), false),
            (3, What::Area, Some(2), true),
            (101, What::Route, Some(3), true),
            // Only a climb that is not sorted.
            (4, What::Area, Some(1), false),
            (102, What::Route, Some(4), false),
            // Without a position.
            (5, What::Area, Some(1), true),
            (103, What::Route, Some(5), true),
            // Empty.
            (6, What::Area, Some(1), true),
            // Not loaded, as an area that is not inside a pack.
            (7, What::Area, Some(1), true),
            (104, What::Route, Some(7), true),
        ];
        let areas = [1, 2, 3, 4, 6].map(|number| area(number, PLACE));
        let areas = [&areas[..], &[area(5, &[None])]].concat();
        let crags = found(&links, &areas);
        assert_eq!(ids(&crags), [id(3).to_string()]);
        let crag = &crags[0];
        assert_eq!(crag["climb_count"], 1);
        assert_eq!(crag["first_climbs"], json!([]));
        assert_eq!(crag["place"]["latitude"], 37.7);
        assert_eq!(crag["places_apart"], Value::Null);
        assert_eq!(crag["above"], json!([id(1), id(2)]));
    }

    #[test]
    fn a_crag_in_two_areas_is_there_once() {
        let links = [
            (1, What::Area, None, true),
            (2, What::Area, Some(1), true),
            (3, What::Area, Some(1), true),
            (4, What::Area, Some(3), true),
            (4, What::Area, Some(2), false),
            (101, What::Route, Some(4), true),
            // Without a parent, which counts last.
            (5, What::Area, None, false),
            (5, What::Area, Some(3), true),
            (102, What::Route, Some(5), true),
        ];
        let areas = [1, 2, 3, 4, 5].map(|number| area(number, PLACE));
        let crags = found(&links, &areas);
        assert_eq!(ids(&crags), [id(4).to_string(), id(5).to_string()]);
        assert_eq!(crags[0]["above"], json!([id(1), id(2), id(3)]));
        assert_eq!(crags[0]["is_placed"], false);
        assert_eq!(crags[1]["above"], json!([id(1), id(3)]));
        assert_eq!(crags[1]["is_placed"], true);
    }

    #[test]
    fn a_climb_counts_once_and_at_any_depth() {
        let links = [
            (1, What::Area, None, true),
            (100, What::Route, Some(1), true),
            (2, What::Area, Some(1), true),
            (3, What::Area, Some(1), true),
            (101, What::Route, Some(2), true),
            (101, What::Route, Some(3), true),
        ];
        let crags = found(&links, &[area(1, PLACE)]);
        assert_eq!(crags[0]["climb_count"], 2);
    }

    #[test]
    fn a_loop_ends() {
        let links = [
            (1, What::Area, Some(2), true),
            (2, What::Area, Some(1), true),
            (100, What::Route, Some(1), true),
        ];
        let crags = found(&links, &[area(1, PLACE)]);
        assert_eq!(crags[0]["climb_count"], 1);
        assert_eq!(crags[0]["above"], json!([id(2)]));
    }

    #[test]
    fn a_crag_says_if_its_records_disagree() {
        let links = [(100, What::Route, Some(1), true)];
        // 1000 m, and a bit less than 200 m.
        for (latitude, expected) in [(37.708_993, json!(1000)), (37.701_79, Value::Null)] {
            let crags = found(&links, &[area(1, &[Some(37.7), Some(latitude)])]);
            assert_eq!(crags[0]["places_apart"], expected);
            assert_eq!(crags[0]["is_placed"], false);
        }
    }

    #[test]
    fn a_map_name_can_not_lead_out_of_its_folder() {
        let digits = "0123456789abcdef".repeat(4);
        let time = "20270101040000";
        for region in ["red-river-gorge", "x", "area-51"] {
            let name = format!("{region}_{time}_{digits}.pmtiles");
            assert!(is_map_name(&name), "{name}");
        }
        for name in [
            format!("../x_{time}_{digits}.pmtiles"),
            format!("x/../y_{time}_{digits}.pmtiles"),
            format!("X_{time}_{digits}.pmtiles"),
            format!("x_{time}_{}.pmtiles", digits.to_uppercase()),
            format!("x_{time}_{}.pmtiles", &digits[1..]),
            format!("x_{time}_{digits}0.pmtiles"),
            format!("x_{}_{digits}.pmtiles", &time[1..]),
            format!("x_2027-01-01T04_{digits}.pmtiles"),
            format!("_{time}_{digits}.pmtiles"),
            format!("{time}_{digits}.pmtiles"),
            format!("a_b_{time}_{digits}.pmtiles"),
            format!("x_{time}_{digits}.jpg"),
            format!("x_{time}_{digits}.pmtiles.part"),
            format!("x_{time}_{digits}"),
            String::new(),
        ] {
            assert!(!is_map_name(&name), "{name}");
        }
    }
}
