//! Loads the real records in `fixtures/` and checks the user journeys of the
//! Phase 0b design. `fixtures/README.md` says where the records come from.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::{Area, AreaKind, AreaRecord};
use beta_core::grade::{Grade, System};
use beta_core::length::{Covers, Length, Unit};
use beta_core::openbeta::{self, OpenBetaObject};
use beta_core::osm::{self, OsmObject, OsmRecord};
use beta_core::photo::{self, CommonsFile, PhotoError};
use beta_core::route::{
    AnchorKind, Count, CountValue, Hazard, PlaceKind, Route, RouteRecord, Style,
};
use beta_core::source::{OpenBetaKind, OsmKind, Source, SourceInfo};
use common::{as_text, openbeta_areas, openbeta_climbs};
use serde_json::Value;

const SYNCED_AT: &str = "2026-12-23T09:00:00Z";

// ---------- Loading the files. The importers in steps 5 and 6 will do this. ----------

/// The objects of an Overpass answer, with their members and parents.
struct OsmFile(Vec<Value>);

impl OsmFile {
    fn load(json: &str) -> OsmFile {
        let answer: Value = serde_json::from_str(json).unwrap();
        OsmFile(answer["elements"].as_array().unwrap().clone())
    }

    fn red_river_gorge() -> OsmFile {
        OsmFile::load(include_str!("../../../fixtures/osm/red-river-gorge.json"))
    }

    fn quebec() -> OsmFile {
        OsmFile::load(include_str!("../../../fixtures/osm/quebec.json"))
    }

    fn single_cases() -> OsmFile {
        OsmFile::load(include_str!("../../../fixtures/osm/single-cases.json"))
    }

    fn hazards() -> OsmFile {
        OsmFile::load(include_str!("../../../fixtures/osm/hazards.json"))
    }

    /// Reads every object that is not a pitch of another one.
    fn records(&self) -> Vec<OsmRecord> {
        self.0
            .iter()
            .filter(|element| {
                !self
                    .0
                    .iter()
                    .any(|other| is_route(other) && contains(other, element))
            })
            .filter_map(|element| osm::read(&self.object(element), SYNCED_AT))
            .collect()
    }

    fn read(&self, id: u64) -> Option<OsmRecord> {
        let element = self.0.iter().find(|element| element["id"] == id).unwrap();
        osm::read(&self.object(element), SYNCED_AT)
    }

    fn route(&self, id: u64) -> RouteRecord {
        match self.read(id) {
            Some(OsmRecord::Route(record)) => record,
            other => panic!("{id} is not a route: {other:?}"),
        }
    }

    fn area(&self, id: u64) -> AreaRecord {
        match self.read(id) {
            Some(OsmRecord::Area(record)) => record,
            other => panic!("{id} is not an area: {other:?}"),
        }
    }

    fn object(&self, element: &Value) -> OsmObject {
        let position = element.get("center").unwrap_or(element);
        let members = || element["members"].as_array().into_iter().flatten();
        let find = |member| self.0.iter().find(|element| is_member(member, element));
        OsmObject {
            kind: osm_kind(element),
            id: element["id"].as_u64().unwrap(),
            version: element["version"].as_u64().unwrap() as u32,
            latitude: position["lat"].as_f64().unwrap(),
            longitude: position["lon"].as_f64().unwrap(),
            tags: tags(&element["tags"]),
            parents: self
                .0
                .iter()
                .filter(|other| !is_route(other) && contains(other, element))
                .map(|area| Source::Osm(osm_kind(area), area["id"].as_u64().unwrap()))
                .collect(),
            members: members()
                .filter_map(find)
                .map(|element| self.object(element))
                .collect(),
            has_unread_lines: members()
                .any(|member| member["type"] == "way" && find(member).is_none()),
        }
    }
}

fn osm_kind(element: &Value) -> OsmKind {
    match element["type"].as_str().unwrap() {
        "node" => OsmKind::Node,
        "way" => OsmKind::Way,
        "relation" => OsmKind::Relation,
        other => panic!("unknown type {other}"),
    }
}

fn is_route(element: &Value) -> bool {
    element["tags"]["climbing"] == "route"
}

fn is_member(member: &Value, element: &Value) -> bool {
    member["type"] == element["type"] && member["ref"] == element["id"]
}

fn contains(relation: &Value, element: &Value) -> bool {
    let mut members = relation["members"].as_array().into_iter().flatten();
    members.any(|member| is_member(member, element))
}

fn tags(value: &Value) -> BTreeMap<String, String> {
    let tags = value.as_object().into_iter().flatten();
    tags.map(|(key, value)| (key.clone(), value.as_str().unwrap().to_string()))
        .collect()
}

const OPENBETA: &str = include_str!("../../../fixtures/openbeta/red-river-gorge.json");

fn climbs() -> Vec<RouteRecord> {
    let climbs = openbeta_climbs(OPENBETA);
    let records = climbs.iter().map(|c| openbeta::read_climb(c, SYNCED_AT));
    records.collect()
}

fn climb(name: &str) -> RouteRecord {
    let is_match = |record: &RouteRecord| record.names.main.as_deref() == Some(name);
    climbs().into_iter().find(is_match).unwrap()
}

fn openbeta_area_records() -> Vec<AreaRecord> {
    let areas = openbeta_areas(OPENBETA);
    let records = areas.iter().map(|a| openbeta::read_area(a, SYNCED_AT));
    records.collect()
}

fn commons_files() -> Vec<CommonsFile> {
    let answer: Value =
        serde_json::from_str(include_str!("../../../fixtures/commons/photos.json")).unwrap();
    let pages = answer["query"]["pages"].as_array().unwrap().iter();
    pages
        .map(|page| {
            let info = &page["imageinfo"][0];
            let metadata = info["extmetadata"].as_object().unwrap().iter();
            CommonsFile {
                title: as_text(&page["title"]),
                timestamp: as_text(&info["timestamp"]),
                width: info["width"].as_u64().unwrap() as u32,
                height: info["height"].as_u64().unwrap() as u32,
                metadata: metadata
                    .map(|(key, entry)| (key.clone(), as_text(&entry["value"])))
                    .collect(),
            }
        })
        .collect()
}

// ---------- Helpers for the checks ----------

/// The lowest and highest grade in its own system.
fn range(grade: &Grade) -> (String, String) {
    grade.convert(grade.system()).unwrap()
}

fn single(grade: &str) -> (String, String) {
    (grade.to_string(), grade.to_string())
}

fn metres(record: &RouteRecord) -> Option<f64> {
    record.length.as_ref()?.metres
}

fn number(count: Option<&Count>) -> Option<CountValue> {
    count.map(|count| count.value)
}

fn unreadable(records: &[RouteRecord]) -> usize {
    let grade = |grade: &Grade| usize::from(grade.rows().is_none());
    let length =
        |length: &Option<Length>| usize::from(length.as_ref().is_some_and(|l| l.metres.is_none()));
    let count = |count: Option<&Count>| usize::from(number(count) == Some(CountValue::Unreadable));
    records
        .iter()
        .map(|record| {
            let pitches = record.pitches.iter();
            record.grades.iter().map(grade).sum::<usize>()
                + length(&record.length)
                + count(record.bolts.as_ref())
                + count(record.pitch_count.as_ref())
                + count(
                    record
                        .anchor
                        .as_ref()
                        .and_then(|anchor| anchor.bolt_count.as_ref()),
                )
                + record
                    .topo_lines
                    .iter()
                    .filter(|line| line.path.is_none())
                    .count()
                + pitches
                    .map(|pitch| {
                        pitch.grades.iter().map(grade).sum::<usize>() + length(&pitch.length)
                    })
                    .sum::<usize>()
        })
        .sum()
}

/// A made-up OSM route, for cases that no saved record has.
fn made_up(climbing: &str, more: &[(&str, &str)]) -> RouteRecord {
    let mut tags = BTreeMap::from([("climbing".to_string(), climbing.to_string())]);
    tags.extend(
        more.iter()
            .map(|(key, value)| (key.to_string(), value.to_string())),
    );
    let object = OsmObject {
        kind: OsmKind::Node,
        id: 1,
        version: 1,
        latitude: 37.6,
        longitude: -83.7,
        tags,
        parents: Vec::new(),
        members: Vec::new(),
        has_unread_lines: false,
    };
    match osm::read(&object, SYNCED_AT) {
        Some(OsmRecord::Route(record)) => record,
        other => panic!("not a route: {other:?}"),
    }
}

// ---------- All records ----------

#[test]
fn all_records_load_with_the_known_number_of_unreadable_values() {
    // A change that makes more values unreadable fails here.
    for (name, file, routes, areas, expected) in [
        ("red-river-gorge", OsmFile::red_river_gorge(), 5, 3, 0),
        // The length `0` of Dolní leb.
        ("quebec", OsmFile::quebec(), 6, 0, 1),
        // The Saxon grade `VI`, and the YDS grade `4`.
        ("single-cases", OsmFile::single_cases(), 6, 3, 2),
    ] {
        let records = file.records();
        let route_records: Vec<_> = records
            .iter()
            .filter_map(|record| match record {
                OsmRecord::Route(route) => Some(route.clone()),
                OsmRecord::Area(_) => None,
            })
            .collect();
        assert_eq!(route_records.len(), routes, "{name}");
        assert_eq!(records.len() - route_records.len(), areas, "{name}");
        assert_eq!(unreadable(&route_records), expected, "{name}");
    }
    assert_eq!(climbs().len(), 6);
    assert_eq!(unreadable(&climbs()), 0);
}

#[test]
fn every_record_knows_its_source() {
    let osm = OsmFile::red_river_gorge().route(7123582791).info;
    assert_eq!(osm.source.to_string(), "osm/node/7123582791");
    assert_eq!(osm.version.as_deref(), Some("6"));
    assert_eq!(osm.license, "ODbL-1.0");
    assert_eq!(osm.synced_at, SYNCED_AT);
    assert_eq!(osm.original["climbing:grade:yds_class"], "5.12d");

    let openbeta = climb("Golden Snow Cone").info;
    let source = "openbeta/climb/91a8acd6-ef35-56a7-9b9a-63e1b222ebf3";
    assert_eq!(openbeta.source.to_string(), source);
    assert_eq!(openbeta.version, None);
    assert_eq!(openbeta.license, "CC0-1.0");
    // Not recorded as a length, but kept as OpenBeta wrote it.
    assert_eq!(openbeta.original["length"], "-1");
}

// ---------- CUJ 1: a route that two sources describe ----------

#[test]
fn two_sources_keep_their_own_names_and_grades() {
    let osm = OsmFile::red_river_gorge();
    let cases = [
        (
            7123582791,
            "Golden Snow Cone",
            "Golden Snow Cone",
            "5.12d",
            "5.10c",
            16.0,
            13,
        ),
        (
            7123582586,
            "Sams Boy Toy",
            "Sam's Boy Toy",
            "5.11c",
            "5.11c",
            22.0,
            8,
        ),
        (
            7123582489,
            "Barren Gold",
            "Barren Gold",
            "5.11d",
            "5.12a",
            19.0,
            16,
        ),
        (
            7116988891,
            "Alpha Dog",
            "Alpha Dog",
            "5.9",
            "5.9+",
            20.0,
            23,
        ),
    ];
    for (id, osm_name, openbeta_name, osm_grade, openbeta_grade, length, order) in cases {
        let (a, b) = (osm.route(id), climb(openbeta_name));
        let (osm_source, openbeta_source) = (a.info.source.clone(), b.info.source.clone());
        let mut route = Route::new("r1".to_string());
        route.set_record(a);
        route.set_record(b);

        let names: Vec<_> = route
            .names()
            .into_iter()
            .map(|(source, names)| (source, names.main.as_deref().unwrap()))
            .collect();
        assert_eq!(
            names,
            [(&osm_source, osm_name), (&openbeta_source, openbeta_name)]
        );

        let grades: Vec<_> = route
            .grades()
            .into_iter()
            .map(|(s, g)| (s, g.text()))
            .collect();
        assert_eq!(
            grades,
            [(&osm_source, osm_grade), (&openbeta_source, openbeta_grade)]
        );

        let lengths: Vec<_> = route
            .lengths()
            .into_iter()
            .map(|(s, l)| (s, l.metres))
            .collect();
        assert_eq!(lengths, [(&osm_source, Some(length))]);

        assert_eq!(
            route.records()[1].parents[0].order,
            Some(order),
            "{osm_name}"
        );
        assert!(!route.has_local_edits());

        // Only the point from OSM is the start of the route.
        let places: Vec<_> = route
            .places()
            .into_iter()
            .map(|(_, place)| place.what)
            .collect();
        assert_eq!(places, [PlaceKind::Start, PlaceKind::ItsArea]);
    }
}

#[test]
fn red_river_gorge_details() {
    let osm = OsmFile::red_river_gorge();

    // `climbing:pitches=1` is the only reason to say "whole route".
    let covers = |id| osm.route(id).length.unwrap().covers;
    assert_eq!(covers(7116988891), Covers::WholeRoute);
    assert_eq!(covers(7123582791), Covers::NotStated);

    let hot_september = osm.route(7313037216);
    assert_eq!(metres(&hot_september), Some(30.48));
    assert_eq!(
        number(hot_september.bolts.as_ref()),
        Some(CountValue::Number(0))
    );
    assert_eq!(hot_september.styles, BTreeSet::from([Style::Trad]));
    let long_wall = Source::Osm(OsmKind::Relation, 22867475);
    assert_eq!(hot_september.parents[0].area, long_wall);
    assert_eq!(hot_september.parents[0].order, None);

    let area = osm.area(22867475);
    assert_eq!(area.info.source, long_wall);
    assert_eq!(area.names.main.as_deref(), Some("Long Wall"));
    assert_eq!(area.kind, AreaKind::Crag);
    assert_eq!(area.place.unwrap().what, PlaceKind::Centre);
}

// ---------- CUJ 2 and other lengths ----------

#[test]
fn a_length_that_could_mislead_says_so() {
    let length = OsmFile::quebec().route(6506335143).length.unwrap();
    assert_eq!(length.metres, Some(50.0));
    assert_eq!(length.unit, None);
    assert_eq!(length.covers, Covers::NotStated);
}

#[test]
fn pitches_of_a_relation() {
    let quebec = OsmFile::quebec();

    let fantasme = quebec.route(22983527);
    let pitches: Vec<_> = fantasme
        .pitches
        .iter()
        .map(|pitch| {
            let source = pitch.info.as_ref().unwrap().source.to_string();
            let length = pitch.length.as_ref().unwrap();
            assert_eq!(length.covers, Covers::NotStated);
            (
                pitch.number,
                source,
                pitch.grades[0].text(),
                length.metres.unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pitches,
        [
            (1, "osm/way/1592390282".to_string(), "5.9+", 30.0),
            (2, "osm/way/1592390281".to_string(), "5.11d", 15.0),
        ]
    );
    assert_eq!(fantasme.longest_pitch(), Some(30.0));
    let length = fantasme.length.unwrap();
    assert_eq!(
        (length.metres, length.covers),
        (Some(45.0), Covers::WholeRoute)
    );
    assert_eq!(fantasme.place.unwrap().what, PlaceKind::Centre);

    // With a third pitch that is not mapped, 45 m may not be the whole route.
    let mut answer = OsmFile::quebec();
    let mut elements = answer.0.iter_mut();
    let relation = elements.find(|e| e["id"] == 22983527).unwrap();
    relation["tags"]["climbing:pitches"] = "3".into();
    let incomplete = answer.route(22983527);
    assert_eq!(incomplete.longest_pitch(), None);
    assert_eq!(incomplete.length.unwrap().covers, Covers::NotStated);

    let trad_sale = quebec.route(22983531);
    assert_eq!(trad_sale.pitches.len(), 5);
    assert_eq!(trad_sale.longest_pitch(), None);
    assert_eq!(trad_sale.length.unwrap().covers, Covers::NotStated);
    // It has `climbing:sport=no`.
    assert_eq!(trad_sale.styles, BTreeSet::from([Style::Trad]));
}

#[test]
fn zero_is_not_a_length_and_feet_are_converted() {
    let zero = OsmFile::quebec().route(5312859811).length.unwrap();
    assert_eq!((zero.text.as_str(), zero.metres), ("0", None));

    let feet = OsmFile::single_cases().route(14453950784).length.unwrap();
    assert!((feet.metres.unwrap() - 15.24).abs() < 0.000_001);
    assert_eq!(feet.unit, Some(Unit::Feet));
}

// ---------- Names ----------

#[test]
fn other_names_and_no_name() {
    let quebec = OsmFile::quebec();
    let names = quebec.route(5314022511).names;
    assert_eq!(names.main.as_deref(), Some("L'Envoutée"));
    assert_eq!(names.others, ["Yukon BC"]);
    assert!(!names.has_no_name);

    let names = quebec.route(5314022506).names;
    assert_eq!(names.main, None);
    assert!(names.has_no_name);

    let names = made_up(
        "route",
        &[("name:cs", "Cesta"), ("name:etymology:wikidata", "Q42")],
    )
    .names;
    assert_eq!(names.others, ["Cesta"]);
}

// ---------- Topo lines and photos ----------

#[test]
fn topo_lines_find_their_photos() {
    let photos: Vec<_> = commons_files()
        .iter()
        .map(|file| photo::read(file, SYNCED_AT).unwrap())
        .collect();

    let route = OsmFile::single_cases().route(11570532444);
    assert_eq!(route.topo_lines.len(), 2);
    for (tag, name, points) in [
        ("wikimedia_commons:path", "Roviště - El Krakonoš2.jpg", 8),
        ("wikimedia_commons:2:path", "Roviště - El Krakonoš.jpg", 5),
    ] {
        let line = route
            .topo_lines
            .iter()
            .find(|line| line.tag == tag)
            .unwrap();
        assert_eq!(line.photo.as_deref(), Some(name));
        let path = line.path.as_ref().unwrap();
        assert_eq!(path.points().len(), points);
        assert_eq!(
            path.points()
                .iter()
                .filter(|point| point.dotted_after)
                .count(),
            1
        );
        assert_eq!(path.encode(), line.text);

        let source = Source::Commons(name.to_string());
        let photo = photos
            .iter()
            .find(|photo| photo.info.source == source)
            .unwrap();
        assert_eq!(photo.author, "Jvaclavik");
        assert!(photo.info.original["Artist"].contains("<a "));
        let url = photo.license_url.as_deref().unwrap();
        assert!(
            url.contains("creativecommons.org/publicdomain/zero"),
            "{url}"
        );
        assert_eq!(photo.info.license, "CC0");
    }

    let mut climb = Route::new("1".to_string());
    climb.set_record(route);
    let names = ["Roviště - El Krakonoš2.jpg", "Roviště - El Krakonoš.jpg"];
    assert_eq!(climb.photos(), names);

    let first = photos.iter().find(|photo| photo.width == 2997).unwrap();
    assert_eq!(first.height, 3422);
    assert_eq!(first.info.version.as_deref(), Some("2024-01-30T19:46:14Z"));
}

#[test]
fn topo_lines_are_in_the_order_of_their_numbers() {
    let line = "0.1,0.2|0.3,0.4";
    let record = made_up(
        "route_bottom",
        &[
            ("wikimedia_commons", "File:B.jpg"),
            ("wikimedia_commons:path", line),
            ("wikimedia_commons:10", "File:A.jpg"),
            ("wikimedia_commons:10:path", line),
            ("wikimedia_commons:2", "File:b.jpg"),
            ("wikimedia_commons:2:path", line),
            ("wikimedia_commons:3", "File:Unreadable.jpg"),
            ("wikimedia_commons:3:path", "x"),
            ("wikimedia_commons:4:path", line),
            ("wikimedia_commons:5", "File:Without a line.jpg"),
        ],
    );
    let tags: Vec<&str> = record.topo_lines.iter().map(|l| l.tag.as_str()).collect();
    let numbers = ["", ":2", ":3", ":4", ":10"];
    let expected = numbers.map(|number| format!("wikimedia_commons{number}:path"));
    assert_eq!(tags, expected);
    // `b.jpg` is the same file as `B.jpg`.
    let mut climb = Route::new("1".to_string());
    climb.set_record(record);
    assert_eq!(climb.photos(), ["B.jpg", "A.jpg"]);
}

#[test]
fn a_coordinate_above_1_is_kept() {
    let route = OsmFile::single_cases().route(11691593341);
    let path = route.topo_lines[0].path.as_ref().unwrap();
    assert_eq!(path.points()[0].y.number(), 1.001);
    assert_eq!(path.encode(), route.topo_lines[0].text);
}

#[test]
fn a_photo_without_an_author_or_a_license_is_rejected() {
    let file = commons_files().remove(0);
    for (key, error) in [
        ("Artist", PhotoError::MissingAuthor),
        ("LicenseShortName", PhotoError::MissingLicense),
    ] {
        let mut blank = file.clone();
        blank.metadata.insert(key.to_string(), " ".to_string());
        assert_eq!(photo::read(&blank, SYNCED_AT), Err(error));
        blank.metadata.remove(key);
        assert_eq!(photo::read(&blank, SYNCED_AT), Err(error));
    }
}

// ---------- Single OSM cases ----------

#[test]
fn a_grade_in_an_unsupported_system_keeps_its_text() {
    let grades = OsmFile::single_cases().route(13894159167).grades;
    let texts: Vec<_> = grades
        .iter()
        .map(|g| (g.system().clone(), g.text()))
        .collect();
    assert_eq!(
        texts,
        [
            (System::Other("saxon".to_string()), "VI"),
            (System::Uiaa, "6")
        ]
    );
    assert_eq!(grades[0].rows(), None);
    assert_eq!(range(&grades[1]), single("6"));

    let scramble = OsmFile::single_cases().route(523596925);
    assert_eq!(scramble.grades[0].text(), "4");
    assert_eq!(scramble.grades[0].rows(), None);
    assert_eq!(scramble.place.unwrap().what, PlaceKind::Centre);
}

#[test]
fn the_top_of_a_route_has_only_an_anchor_and_a_place() {
    let top = OsmFile::single_cases().route(10937117028);
    let anchor = top.anchor.clone().unwrap();
    assert_eq!(anchor.kind, Some(AnchorKind::Bolted));
    assert_eq!(
        number(anchor.bolt_count.as_ref()),
        Some(CountValue::Number(2))
    );
    assert_eq!(anchor.tags["climbing:abseil_point"], "yes");
    assert!(!anchor.unstable);
    let place = top.place.clone().unwrap();
    assert_eq!(place.what, PlaceKind::Top);

    let mut expected = RouteRecord::new(top.info.clone());
    expected.anchor = Some(anchor);
    expected.place = Some(place);
    assert_eq!(top, expected);
}

#[test]
fn an_area_can_have_two_parents() {
    let crag = OsmFile::single_cases().area(867765399);
    let parents = [11864923, 11864924].map(|id| Source::Osm(OsmKind::Relation, id));
    assert_eq!(crag.parents, parents);
}

#[test]
fn an_object_without_a_climbing_tag_gives_no_record() {
    assert_eq!(OsmFile::single_cases().read(408401001), None);
}

// ---------- OpenBeta ----------

#[test]
fn openbeta_details() {
    // `V2` in the field for YDS grades. The Font grade `5+` is ignored.
    let boulder = climb("Perfect Puzzle");
    let grades: Vec<_> = boulder
        .grades
        .iter()
        .map(|g| (g.system(), g.text()))
        .collect();
    assert_eq!(grades, [(&System::Hueco, "V2")]);
    assert_eq!(boulder.info.original["grades.font"], "5+");
    assert_eq!(boulder.styles, BTreeSet::from([Style::Boulder]));
    // OpenBeta has `unknown`, `UNSPECIFIED` and `-1`.
    assert_eq!(boulder.first_ascent, None);
    assert_eq!(boulder.safety, None);
    assert_eq!((boulder.length, boulder.bolts), (None, None));

    let trad = climb("Old People Are Awesome");
    assert_eq!(trad.safety.as_deref(), Some("R"));
    let first_ascent = "Dan Beck, Rae Hartley, Drew Stewart (2013)";
    assert_eq!(trad.first_ascent.as_deref(), Some(first_ascent));
}

#[test]
fn openbeta_grades_that_are_calculated_are_used_only_alone() {
    let grades = |fields: &[(&str, &str)]| {
        let fields = fields
            .iter()
            .map(|(k, v)| (format!("grades.{k}"), v.to_string()));
        let object = OpenBetaObject {
            uuid: "made-up".to_string(),
            parent: None,
            latitude: None,
            longitude: None,
            fields: fields.collect(),
        };
        let record = openbeta::read_climb(&object, SYNCED_AT);
        assert_eq!((record.place, record.parents.len()), (None, 0));
        record
            .grades
            .iter()
            .map(|g| g.text().to_string())
            .collect::<Vec<_>>()
    };
    // Even if the YDS grade is unreadable.
    assert_eq!(grades(&[("yds", "4th"), ("french", "2a")]), ["4th"]);
    assert_eq!(grades(&[("yds", "V2"), ("vscale", "v2")]), ["V2"]);
    assert_eq!(grades(&[("yds", "5.9"), ("vscale", "V2")]), ["5.9", "V2"]);
    assert_eq!(grades(&[("french", "6a"), ("uiaa", "6+")]), ["6a", "6+"]);
}

#[test]
fn openbeta_areas_form_a_tree() {
    let areas = openbeta_area_records();
    let names: Vec<_> = areas
        .iter()
        .map(|a| a.names.main.as_deref().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "USA",
            "Kentucky",
            "Red River Gorge",
            "Bald Rock Fork Recreational Preserve (BRRP)",
            "Bear's Den, The",
        ]
    );
    assert_eq!(areas[0].parents, []);
    for pair in areas.windows(2) {
        assert_eq!(pair[1].parents, [pair[0].info.source.clone()]);
        assert_eq!(pair[0].kind, AreaKind::Area);
    }
    assert_eq!(areas[4].kind, AreaKind::Crag);
    assert_eq!(climb("Barren Gold").parents[0].area, areas[4].info.source);
}

#[test]
fn an_area_links_records_like_a_route() {
    let record = openbeta_area_records().remove(4);
    let source = Source::OpenBeta(
        OpenBetaKind::Area,
        "dfaefd99-8fd5-574c-b8ba-f870ad066e53".to_string(),
    );
    let mut area = Area::new("a1".to_string());
    area.set_record(record.clone());
    area.set_record(record.clone());
    assert_eq!((area.id(), area.records().len()), ("a1", 1));
    assert_eq!(area.names(), [(&source, &record.names)]);
    assert_eq!(area.places(), [(&source, record.place.as_ref().unwrap())]);
    assert!(!area.has_local_edits());
    assert_eq!(area.remove_record(&source), Some(record));
    assert_eq!(area.records(), []);
}

// ---------- CUJ 4: unreadable values ----------

#[test]
fn a_record_with_unreadable_values_still_loads() {
    let record = made_up(
        "route_bottom",
        &[
            ("name", "Projekt"),
            ("climbing:grade:french", "progetto/WIP"),
            ("wikimedia_commons", "File:A.jpg"),
            ("wikimedia_commons:path", "File:B.jpg"),
            ("climbing:pitches", "0"),
        ],
    );
    assert_eq!(record.names.main.as_deref(), Some("Projekt"));
    assert_eq!(record.place.as_ref().unwrap().latitude, 37.6);
    assert_eq!(record.grades[0].text(), "progetto/WIP");
    assert_eq!(record.grades[0].rows(), None);
    assert_eq!(record.topo_lines[0].text, "File:B.jpg");
    assert_eq!(record.topo_lines[0].path, None);
    assert_eq!(
        number(record.pitch_count.as_ref()),
        Some(CountValue::Unreadable)
    );
    assert_eq!(unreadable(&[record]), 3);
}

// ---------- CUJ 5: a value from a user ----------

#[test]
fn a_user_value_survives_the_next_import() {
    let imported = OsmFile::quebec().route(5314022506);
    assert_eq!(imported.length, None);
    let user = Source::User("contribution-1".to_string());
    let mut added = RouteRecord::new(SourceInfo {
        source: user.clone(),
        version: None,
        license: "given by the caller".to_string(),
        synced_at: SYNCED_AT.to_string(),
        original: BTreeMap::new(),
    });
    added.length = Some(Length::read("25 m", Covers::WholeRoute));

    let mut route = Route::new("r1".to_string());
    route.set_record(imported.clone());
    route.set_record(added);
    route.set_record(imported.clone());

    let lengths: Vec<_> = route
        .lengths()
        .into_iter()
        .map(|(s, l)| (s, l.metres))
        .collect();
    assert_eq!(lengths, [(&user, Some(25.0))]);
    assert_eq!(route.records()[0], imported);
    // The user gave no name, so only OSM is listed.
    assert_eq!(route.names().len(), 1);
    assert!(route.has_local_edits());
}

// ---------- Anchors and bolts ----------

#[test]
fn anchors() {
    let anchor = |tags: &[(&str, &str)]| made_up("route", tags).anchor;
    assert_eq!(anchor(&[("climbing:bolts", "5")]), None);

    let missing = ("climbing:hazard:missing_anchor", "yes");
    let unstable = ("climbing:hazard:unstable_anchor", "yes");
    let bolted = ("climbing:anchor", "bolted");
    for (tags, kind, is_unstable) in [
        (vec![missing], Some(AnchorKind::Missing), false),
        (vec![missing, bolted], Some(AnchorKind::Missing), false),
        (vec![unstable, bolted], Some(AnchorKind::Bolted), true),
        (vec![("climbing:lower_off", "yes")], None, false),
        (
            vec![("climbing:anchor", "textile")],
            Some(AnchorKind::Sling),
            false,
        ),
        (
            vec![("climbing:anchor", "tree")],
            Some(AnchorKind::Tree),
            false,
        ),
        (
            vec![("climbing:anchor", "trad")],
            Some(AnchorKind::TradGear),
            false,
        ),
        (
            vec![("climbing:anchor", "ring")],
            Some(AnchorKind::Other("ring".into())),
            false,
        ),
    ] {
        let result = anchor(&tags).unwrap();
        assert_eq!(
            (result.kind, result.unstable),
            (kind, is_unstable),
            "{tags:?}"
        );
        assert_eq!(result.tags.len(), tags.len());
    }
}

#[test]
fn bolts_belong_to_the_route_or_to_the_anchor() {
    for (text, value) in [
        ("yes", CountValue::SomeNumber),
        ("no", CountValue::Number(0)),
        ("8", CountValue::Number(8)),
        ("a few", CountValue::Unreadable),
    ] {
        let tags = [("climbing:bolts", text), ("climbing:lower_off", "yes")];
        let route = made_up("route", &tags);
        assert_eq!(number(route.bolts.as_ref()), Some(value));
        assert_eq!(route.anchor.unwrap().bolt_count, None);

        let top = made_up("route_top", &tags);
        assert_eq!(top.bolts, None);
        let anchor = top.anchor.unwrap();
        assert_eq!(number(anchor.bolt_count.as_ref()), Some(value));
        assert_eq!(anchor.tags["climbing:bolts"], text);
    }

    // The bolts of a top are enough to describe its anchor.
    let top = made_up("route_top", &[("climbing:bolts", "2")]);
    let anchor = top.anchor.unwrap();
    assert_eq!(
        number(anchor.bolt_count.as_ref()),
        Some(CountValue::Number(2))
    );
    assert_eq!(anchor.kind, None);
    assert_eq!(made_up("route_top", &[]).anchor, None);
}

// ---------- Hazards ----------

/// Kind and text of each hazard.
fn hazards(hazards: &[Hazard]) -> Vec<(&str, &str)> {
    let hazards = hazards.iter();
    hazards
        .map(|hazard| (hazard.kind.as_str(), hazard.text.as_str()))
        .collect()
}

fn route_of(record: RouteRecord) -> Route {
    let mut route = Route::new("r1".to_string());
    route.set_record(record);
    route
}

#[test]
fn hazards_of_climbs_and_areas() {
    let file = OsmFile::hazards();
    let vlny = file.route(11580044121);
    assert_eq!(hazards(&vlny.hazards), [("long_runout", "yes")]);
    assert!(route_of(vlny).has_hazards());

    let yes = |kinds: &[&'static str]| -> Vec<_> { kinds.iter().map(|k| (*k, "yes")).collect() };
    for (id, kinds) in [
        // "Ephel Duath" has 13 hazard tags that all say `no`.
        (694147020, &[][..]),
        // "Konstein"
        (
            21355220,
            &["bad_protection", "first_bolt_high", "long_runout"],
        ),
        // "Zubák - SZ stěna"
        (17641260, &["loose_rock", "missing_anchor"]),
    ] {
        let record = file.area(id);
        assert_eq!(hazards(&record.hazards), yes(kinds), "{id}");
        let mut area = Area::new("a1".to_string());
        area.set_record(record);
        assert_eq!(area.has_hazards(), !kinds.is_empty(), "{id}");
    }
}

#[test]
fn a_hazard_can_have_any_kind_and_text() {
    let tags = [
        ("climbing:hazard:falling_ice", "yes"),
        ("climbing:hazard:long_runout", "8"),
        ("climbing:hazard:unstable_anchor", "yes"),
        ("climbing:hazard:wet", "no"),
        ("climbing:hazard", "yes"),
    ];
    let expected = [
        ("falling_ice", "yes"),
        ("long_runout", "8"),
        ("unstable_anchor", "yes"),
    ];
    let route = made_up("route", &tags);
    assert_eq!(hazards(&route.hazards), expected);
    // It still describes the anchor.
    assert!(route.anchor.as_ref().unwrap().unstable);

    let top = made_up("route_top", &tags);
    assert_eq!(hazards(&top.hazards), expected);
    assert!(route_of(top).has_hazards());

    let without = made_up("route", &[("climbing:hazard:wet", "no")]);
    assert_eq!(hazards(&without.hazards), []);
    assert!(!route_of(without).has_hazards());
}

#[test]
fn a_hazard_of_a_pitch_is_a_hazard_of_the_climb() {
    let mut file = OsmFile::quebec();
    // The second pitch of "Fantasme".
    let mut elements = file.0.iter_mut();
    let pitch = elements.find(|e| e["id"] == 1592390281).unwrap();
    pitch["tags"]["climbing:hazard:missing_anchor"] = "yes".into();
    let fantasme = file.route(22983527);
    assert_eq!(hazards(&fantasme.hazards), []);
    assert_eq!(hazards(&fantasme.pitches[0].hazards), []);
    let expected = [("missing_anchor", "yes")];
    assert_eq!(hazards(&fantasme.pitches[1].hazards), expected);
    assert!(route_of(fantasme).has_hazards());
    assert!(!route_of(OsmFile::quebec().route(22983527)).has_hazards());
}

#[test]
fn a_placeholder_is_not_an_order_along_the_wall() {
    let order = |value: &str| {
        let mut climb = openbeta_climbs(OPENBETA).remove(0);
        let key = "metadata.leftRightIndex".to_string();
        climb.fields.insert(key, value.to_string());
        openbeta::read_climb(&climb, SYNCED_AT).parents[0].order
    };
    assert_eq!(order("0"), Some(0));
    assert_eq!(order("13"), Some(13));
    assert_eq!(order("-1"), None);
    assert_eq!(order("999999"), None);
}
