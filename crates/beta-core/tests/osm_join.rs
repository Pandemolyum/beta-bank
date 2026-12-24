//! Checks which OSM objects are joined, with the cases of the Phase 1a design.
//! `fixtures/README.md` says where the real objects come from.

use std::collections::BTreeMap;

use beta_core::osm::{self, OsmRecord};
use beta_core::osm_join::{Group, Joined, OsmElement, OsmId, What, Why, join, objects};
use beta_core::route::RouteRecord;
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_core::source::{OsmKind, Source};
use serde_json::Value;

type Elements = BTreeMap<OsmId, OsmElement>;

const FILES: [&str; 4] = [
    include_str!("../../../fixtures/osm/quebec.json"),
    include_str!("../../../fixtures/osm/single-cases.json"),
    include_str!("../../../fixtures/osm/shawangunks.json"),
    include_str!("../../../fixtures/osm/red-river-gorge-areas.json"),
];

// ---------- Loading and making objects ----------

/// Loads only these objects, because the files also contain others.
fn real(ids: &[OsmId]) -> Elements {
    let elements: Elements = FILES
        .iter()
        .flat_map(|file| {
            let answer: Value = serde_json::from_str(file).unwrap();
            answer["elements"].as_array().unwrap().clone()
        })
        .map(|json| element(&json))
        .filter(|element| ids.contains(&element.id()))
        .map(|element| (element.id(), element))
        .collect();
    assert_eq!(elements.len(), ids.len(), "an object is not in the files");
    elements
}

fn element(json: &Value) -> OsmElement {
    let position = json.get("center").unwrap_or(json);
    let list = |key: &str| json[key].as_array().cloned().unwrap_or_default();
    OsmElement {
        kind: kind(&json["type"]),
        id: json["id"].as_u64().unwrap(),
        version: json["version"].as_u64().unwrap() as u32,
        latitude: position["lat"].as_f64().unwrap(),
        longitude: position["lon"].as_f64().unwrap(),
        tags: json["tags"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_string()))
            .collect(),
        nodes: list("nodes").iter().map(|n| n.as_u64().unwrap()).collect(),
        members: list("members")
            .iter()
            .map(|m| (kind(&m["type"]), m["ref"].as_u64().unwrap()))
            .collect(),
    }
}

fn kind(json: &Value) -> OsmKind {
    match json.as_str().unwrap() {
        "node" => Node,
        "way" => Way,
        "relation" => Relation,
        other => panic!("unknown type {other}"),
    }
}

/// An empty name means no `name` tag.
fn made_up(id: OsmId, climbing: &str, name: &str) -> OsmElement {
    let mut tags = BTreeMap::from([("climbing".to_string(), climbing.to_string())]);
    if !name.is_empty() {
        tags.insert("name".to_string(), name.to_string());
    }
    OsmElement {
        kind: id.0,
        id: id.1,
        version: 1,
        latitude: 37.7,
        longitude: -83.7,
        tags,
        nodes: Vec::new(),
        members: Vec::new(),
    }
}

fn line(id: u64, climbing: &str, name: &str, nodes: &[u64]) -> OsmElement {
    OsmElement {
        nodes: nodes.to_vec(),
        ..made_up((Way, id), climbing, name)
    }
}

fn relation(id: u64, climbing: &str, name: &str, members: &[OsmId]) -> OsmElement {
    OsmElement {
        members: members.to_vec(),
        ..made_up((Relation, id), climbing, name)
    }
}

/// Moves an object to the north.
fn north(metres: f64, element: OsmElement) -> OsmElement {
    OsmElement {
        latitude: element.latitude + (metres / 6_371_000.0).to_degrees(),
        ..element
    }
}

fn all(elements: impl IntoIterator<Item = OsmElement>) -> Elements {
    elements.into_iter().map(|e| (e.id(), e)).collect()
}

fn mains(joined: &Joined) -> Vec<OsmId> {
    joined.groups.iter().map(|group| group.main).collect()
}

fn part_ids(group: &Group) -> Vec<OsmId> {
    group.parts.iter().map(|(id, _)| *id).collect()
}

fn group(joined: &Joined, main: OsmId) -> &Group {
    let mut groups = joined.groups.iter();
    groups.find(|group| group.main == main).unwrap()
}

/// The only group. Fails if there are more.
fn only(joined: &Joined) -> &Group {
    assert_eq!(joined.groups.len(), 1, "{joined:?}");
    &joined.groups[0]
}

fn route_records(group: &Group, elements: &Elements) -> Vec<RouteRecord> {
    let records = objects(group, elements)
        .into_iter()
        .map(|object| osm::read(&object, "2026-12-24T00:00:00Z"));
    records
        .map(|record| match record {
            Some(OsmRecord::Route(record)) => record,
            other => panic!("not a route: {other:?}"),
        })
        .collect()
}

// ---------- Climbs ----------

#[test]
fn a_relation_contains_its_pitches() {
    let fantasme = (Relation, 22_983_527);
    let pitches = [(Way, 1_592_390_282), (Way, 1_592_390_281)];
    let elements = real(&[fantasme, pitches[0], pitches[1]]);
    let joined = join(&elements);
    let climb = only(&joined);
    assert_eq!((climb.what, climb.main), (What::Route, fantasme));
    // The order of the relation, not of the numbers.
    assert_eq!(climb.parts, pitches.map(|id| (id, Why::Pitch)));

    let read = objects(climb, &elements);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].members.len(), 2);
    let record = &route_records(climb, &elements)[0];
    assert_eq!(record.length.as_ref().unwrap().metres, Some(45.0));
    let lengths = record.pitches.iter().map(|p| p.length.as_ref()?.metres);
    assert_eq!(lengths.collect::<Vec<_>>(), [Some(30.0), Some(15.0)]);
}

#[test]
fn a_point_between_two_pitches_fits_one_climb() {
    let mut point = made_up((Node, 2), "route_bottom", "");
    point
        .tags
        .insert("climbing:grade:yds_class".into(), "5.8".into());
    let elements = all([
        relation(1, "route", "Long", &[(Way, 11), (Way, 10), (Way, 11)]),
        line(10, "route", "", &[1, 2]),
        line(11, "route", "", &[2, 3]),
        point,
    ]);
    let joined = join(&elements);
    let climb = only(&joined);
    assert_eq!(
        climb.parts,
        [
            ((Way, 11), Why::Pitch),
            ((Way, 10), Why::Pitch),
            ((Node, 2), Why::PointOnLine)
        ]
    );
    assert!(joined.kept_apart.is_empty());
    let records = route_records(climb, &elements);
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].grades[0].text(), "5.8");
}

#[test]
fn a_line_has_a_bottom_and_a_top() {
    let sixish = (Way, 1_424_649_043);
    let (bottom, top) = ((Node, 11_875_610_988), (Node, 13_094_894_863));
    let elements = real(&[sixish, bottom, top]);
    let joined = join(&elements);
    let climb = only(&joined);
    assert_eq!(climb.main, sixish);
    assert_eq!(climb.parts, [(bottom, Why::PointOnLine), (top, Why::Top)]);
    let records = route_records(climb, &elements);
    let with_grade = records.iter().filter(|record| !record.grades.is_empty());
    assert_eq!(with_grade.count(), 2);

    let variation = (Way, 1_169_773_383);
    let top_without_name = (Node, 10_876_889_770);
    let joined = join(&real(&[variation, top_without_name]));
    let climb = only(&joined);
    assert_eq!(climb.main, variation);
    assert_eq!(climb.parts, [(top_without_name, Why::Top)]);
}

#[test]
fn a_point_on_two_lines_needs_a_name() {
    for (name, main) in [("one!", Some((Way, 10))), ("", None), ("Three", None)] {
        let joined = join(&all([
            line(10, "route", "One", &[1, 2]),
            line(11, "route", "Two", &[1, 3]),
            made_up((Node, 1), "route_bottom", name),
        ]));
        match main {
            Some(main) => {
                assert_eq!(mains(&joined), [(Way, 10), (Way, 11)]);
                let parts = &group(&joined, main).parts;
                assert_eq!(parts, &[((Node, 1), Why::PointOnLine)]);
                assert!(joined.kept_apart.is_empty());
            }
            None => {
                assert_eq!(mains(&joined), [(Way, 10), (Way, 11), (Node, 1)]);
                assert_eq!(joined.kept_apart, [(Node, 1)], "{name:?}");
            }
        }
    }
}

#[test]
fn a_point_with_another_name_is_kept_apart() {
    let joined = join(&all([
        line(10, "route", "One", &[1, 2]),
        made_up((Node, 1), "route_bottom", "Two"),
    ]));
    assert_eq!(mains(&joined), [(Way, 10), (Node, 1)]);
    assert_eq!(joined.kept_apart, [(Node, 1)]);
}

#[test]
fn a_shared_top_is_a_part_of_both_climbs() {
    let joined = join(&all([
        line(10, "route", "One", &[1, 3]),
        line(11, "route", "Two", &[2, 3]),
        made_up((Node, 3), "route_top", "One"),
    ]));
    assert_eq!(mains(&joined), [(Way, 10), (Way, 11)]);
    for climb in &joined.groups {
        assert_eq!(climb.parts, [((Node, 3), Why::Top)]);
    }
    assert!(joined.loose_tops.is_empty());
}

#[test]
fn a_top_on_no_line_is_loose() {
    let (bottom, top) = ((Node, 10_937_117_017), (Node, 10_937_117_028));
    let joined = join(&real(&[bottom, top]));
    assert_eq!(only(&joined).main, bottom);
    assert!(only(&joined).parts.is_empty());
    assert_eq!(joined.loose_tops, [top]);
}

#[test]
fn climbs_with_the_same_name_stay_apart() {
    let creep_show = [(Node, 14_453_603_266), (Node, 14_453_603_268)];
    let joined = join(&real(&creep_show));
    assert_eq!(mains(&joined), creep_show);
    assert!(joined.kept_apart.is_empty());
}

// ---------- Areas ----------

#[test]
fn a_relation_and_its_cliff_line_are_one_area() {
    for (relation, way) in [(22_867_492, 1_341_148_984), (23_147_509, 373_888_468)] {
        let joined = join(&real(&[(Relation, relation), (Way, way)]));
        let area = only(&joined);
        assert_eq!((area.what, area.main), (What::Area, (Relation, relation)));
        assert_eq!(area.parts, [((Way, way), Why::AreaInRelation)]);
        assert!(area.areas.is_empty(), "it contains itself");
    }
}

#[test]
fn an_area_contains_its_climbs() {
    let midnight_surf = (Relation, 22_532_884);
    let climbs = [14_442_275_644, 14_453_603_267, 14_453_603_269].map(|id| (Node, id));
    let line = (Way, 652_159_296);
    let elements = real(&[midnight_surf, line, climbs[0], climbs[1], climbs[2]]);
    let joined = join(&elements);
    assert_eq!(part_ids(group(&joined, midnight_surf)), [line]);
    assert_eq!(joined.groups.len(), 4);
    for climb in climbs {
        let climb = group(&joined, climb);
        assert_eq!(climb.areas, [midnight_surf]);
        let record = &route_records(climb, &elements)[0];
        let parent = &record.parents[0].area;
        assert_eq!(*parent, Source::Osm(Relation, 22_532_884));
    }
}

#[test]
fn an_area_contains_an_area_with_another_name() {
    let (cascade, cascade_ete) = ((Way, 867_765_399), (Relation, 11_864_923));
    let joined = join(&real(&[cascade, cascade_ete]));
    assert_eq!(mains(&joined), [cascade_ete, cascade]);
    assert_eq!(group(&joined, cascade).areas, [cascade_ete]);
    assert!(group(&joined, cascade_ete).areas.is_empty());
}

#[test]
fn a_climb_on_the_line_of_a_crag_is_in_it() {
    let (moots_madness, hideout) = ((Node, 3_773_189_718), (Way, 373_888_471));
    let joined = join(&real(&[moots_madness, hideout]));
    assert_eq!(group(&joined, moots_madness).areas, [hideout]);
}

#[test]
fn separate_objects_nearby_are_one_area() {
    let metres = |main: OsmId, part: OsmId| {
        let joined = join(&real(&[main, part]));
        let area = only(&joined);
        assert_eq!(area.main, main);
        match area.parts.as_slice() {
            [(id, Why::AreaNearby { metres })] if *id == part => metres.round(),
            other => panic!("{other:?}"),
        }
    };
    let fortress_wall = metres((Relation, 22_867_478), (Way, 275_859_874));
    let coffin_ridge = metres((Way, 377_735_310), (Node, 13_207_378_155));
    assert_eq!((fortress_wall, coffin_ridge), (16.0, 232.0));

    let backside = [(Relation, 21_778_182), (Node, 13_204_853_073)];
    assert_eq!(mains(&join(&real(&backside))), backside);
}

#[test]
fn nearby_areas_need_a_short_distance_and_a_single_match() {
    let wall = |id: OsmId| made_up(id, "crag", "Wall");
    let count = |elements: Elements| join(&elements).groups.len();
    let (line, point) = ((Way, 1), (Node, 1));
    assert_eq!(count(all([wall(line), north(299.0, wall(point))])), 1);
    assert_eq!(count(all([wall(line), north(301.0, wall(point))])), 2);
    // The same type.
    assert_eq!(count(all([wall(line), north(10.0, wall((Way, 2)))])), 2);
    // A third one near both, and one that is near only the point.
    for metres in [20.0, 400.0] {
        let third = north(metres, wall((Relation, 1)));
        assert_eq!(
            count(all([wall(line), north(200.0, wall(point)), third])),
            3
        );
    }
}

#[test]
fn the_first_relation_takes_a_shared_line() {
    let joined = join(&all([
        north(9_000.0, relation(2, "area", "Wall", &[(Way, 5)])),
        relation(1, "area", "Wall", &[(Way, 5)]),
        line(5, "crag", "Wall", &[]),
    ]));
    assert_eq!(mains(&joined), [(Relation, 1), (Relation, 2)]);
    assert_eq!(part_ids(&joined.groups[0]), [(Way, 5)]);
    // The other relation contains an object of this area.
    assert_eq!(joined.groups[0].areas, [(Relation, 2)]);
}

// ---------- Names and order ----------

#[test]
fn names_are_compared_by_letters_and_digits() {
    for (a, b, same) in [
        ("Sam's Boy Toy", "Sams Boy Toy", true),
        ("ÉTÉ", "été", true),
        ("Été", "Ete", false),
        ("Wall 1", "Wall 2", false),
        ("", "", false),
        ("???", "!!!", false),
    ] {
        let joined = join(&all([
            line(1, "crag", a, &[]),
            made_up((Node, 1), "crag", b),
        ]));
        assert_eq!(joined.groups.len() == 1, same, "{a:?} and {b:?}");
    }
}

#[test]
fn groups_have_a_fixed_order() {
    let joined = join(&all([
        made_up((Node, 1), "route_bottom", "A"),
        line(2, "crag", "B", &[]),
        relation(4, "route", "C", &[]),
        relation(3, "area", "D", &[]),
        made_up((Node, 9), "traverse", "Not a climb"),
    ]));
    let order = [(Relation, 3), (Relation, 4), (Way, 2), (Node, 1)];
    assert_eq!(mains(&joined), order);
}
