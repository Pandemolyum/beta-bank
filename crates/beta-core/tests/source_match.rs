//! Checks which climbs and areas of OSM and OpenBeta are the same, with the
//! cases of the Phase 1b design. `fixtures/README.md` says where the real
//! objects come from.

mod common;

use std::collections::BTreeMap;

use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::{OsmElement, OsmId, join};
use beta_core::source::OsmKind::{Node, Relation};
use beta_core::source_match::{Matches, distance, match_sources};
use common::{
    Elements, all, line, made_up, north, openbeta_areas, openbeta_climbs, osm_elements, relation,
};

const OSM: [&str; 3] = [
    include_str!("../../../fixtures/osm/matching.json"),
    include_str!("../../../fixtures/osm/red-river-gorge.json"),
    include_str!("../../../fixtures/osm/red-river-gorge-areas.json"),
];
const OPENBETA: [&str; 2] = [
    include_str!("../../../fixtures/openbeta/matching.json"),
    include_str!("../../../fixtures/openbeta/red-river-gorge.json"),
];

const GOLDEN_SNOW_CONE: OsmId = (Node, 7_123_582_791);
const JAC_MAC: OsmId = (Node, 7_314_110_687);
const CREEP_SHOW: [OsmId; 2] = [(Node, 14_453_603_266), (Node, 14_453_603_268)];
const OPEN_PROJECT: OsmId = (Node, 7_113_006_885);
const TOWER_OF_POWER: OsmId = (Node, 7_321_847_088);
const SHOWER_OF_POWER: OsmId = (Node, 7_321_846_797);
const UNDERTOW_WALL: OsmId = (Relation, 21_776_496);
const OTHER_MAIN_WALL: OsmId = (Relation, 21_778_130);
/// Right Side, Main Wall and Left Side, with one climb of each.
const CHICA_BONITA_SIDES: [OsmId; 3] = [
    (Relation, 21_785_769),
    (Relation, 21_785_770),
    (Relation, 21_785_771),
];
const CHICA_BONITA_CLIMBS: [OsmId; 3] = [
    (Node, 7_193_205_487),
    (Node, 7_193_205_488),
    (Node, 7_193_205_495),
];

// ---------- Helpers ----------

/// Areas and climbs.
type OpenBeta = (Vec<OpenBetaObject>, Vec<OpenBetaObject>);

fn openbeta() -> OpenBeta {
    let areas = OPENBETA.iter().flat_map(|file| openbeta_areas(file));
    let climbs = OPENBETA.iter().flat_map(|file| openbeta_climbs(file));
    (areas.collect(), climbs.collect())
}

fn matches(elements: &Elements, (areas, climbs): &OpenBeta) -> Matches {
    match_sources(&join(elements).groups, elements, areas, climbs)
}

/// Matches these real objects with all OpenBeta objects in the files.
fn real(ids: &[OsmId]) -> Matches {
    matches(&osm_elements(&OSM, ids), &openbeta())
}

/// The OpenBeta object with this name, as the second half of a pair.
fn uuid(name: &str) -> String {
    let (areas, climbs) = openbeta();
    let mut objects = areas.iter().chain(&climbs).filter(|object| {
        let names = ["name", "areaName"].map(|key| object.fields.get(key));
        names.into_iter().flatten().any(|n| n == name)
    });
    let uuid = objects.next().unwrap().uuid.clone();
    assert!(objects.next().is_none(), "{name} is not unique");
    uuid
}

/// At the position of [`made_up`].
fn object(uuid: &str, key: &str, name: &str, parent: &str) -> OpenBetaObject {
    OpenBetaObject {
        uuid: uuid.to_string(),
        parent: Some(parent.to_string()),
        latitude: Some(37.7),
        longitude: Some(-83.7),
        fields: BTreeMap::from([(key.to_string(), name.to_string())]),
    }
}

fn crag(uuid: &str, name: &str) -> OpenBetaObject {
    object(uuid, "areaName", name, "region")
}

fn climb(uuid: &str, name: &str, crag: &str) -> OpenBetaObject {
    object(uuid, "name", name, crag)
}

fn point(id: u64, name: &str) -> OsmElement {
    made_up((Node, id), "route_bottom", name)
}

fn pair(id: OsmId, uuid: &str) -> (OsmId, String) {
    (id, uuid.to_string())
}

// ---------- Climbs ----------

#[test]
fn climbs_match_by_name_and_place() {
    let found = real(&[GOLDEN_SNOW_CONE, JAC_MAC]);
    let expected = [
        // The grades are 5.12d and 5.10c.
        (GOLDEN_SNOW_CONE, uuid("Golden Snow Cone")),
        (JAC_MAC, uuid("Jac Mac (closed)")),
    ];
    assert_eq!(found.climbs, expected);
    assert!(found.unclear_climbs.is_empty());
}

#[test]
fn two_climbs_with_the_name_of_one_are_unclear() {
    let found = real(&CREEP_SHOW);
    assert!(found.climbs.is_empty());
    let expected = CREEP_SHOW.map(|id| (id, uuid("Creep Show")));
    assert_eq!(found.unclear_climbs, expected);
}

#[test]
fn a_placeholder_is_not_a_name() {
    assert_eq!(real(&[OPEN_PROJECT]), Matches::default());

    // Also not at the same place.
    let mut elements = osm_elements(&OSM, &[OPEN_PROJECT]);
    let project = elements.get_mut(&OPEN_PROJECT).unwrap();
    let mega_cave = uuid("Mega Cave, The");
    let openbeta = openbeta();
    let crag = openbeta.0.iter().find(|area| area.uuid == mega_cave);
    project.latitude = crag.unwrap().latitude.unwrap();
    project.longitude = crag.unwrap().longitude.unwrap();
    assert_eq!(matches(&elements, &openbeta), Matches::default());
}

#[test]
fn a_similar_name_does_not_match() {
    let found = real(&[TOWER_OF_POWER, SHOWER_OF_POWER]);
    assert_eq!(found.climbs, [(TOWER_OF_POWER, uuid("Tower of Power"))]);
    assert_eq!(real(&[SHOWER_OF_POWER]), Matches::default());
}

#[test]
fn climbs_need_a_short_distance() {
    let mut openbeta = (vec![crag("c", "Wall")], vec![climb("1", "One", "c")]);
    let one = |metres: f64| all([north(metres, point(1, "One"))]);
    assert_eq!(
        matches(&one(999.0), &openbeta).climbs,
        [pair((Node, 1), "1")]
    );
    assert_eq!(matches(&one(1_001.0), &openbeta), Matches::default());

    // The position of the crag counts, and not that of the climb.
    openbeta.0[0].latitude = None;
    assert_eq!(matches(&one(0.0), &openbeta), Matches::default());
    openbeta.0.clear();
    assert_eq!(matches(&one(0.0), &openbeta), Matches::default());
}

#[test]
fn a_part_can_give_the_name() {
    let openbeta = (vec![crag("c", "Wall")], vec![climb("1", "One", "c")]);
    let elements = |top: &str, bottom: &str| {
        all([
            line(10, "route", "", &[1, 2]),
            made_up((Node, 1), "route_top", top),
            made_up((Node, 2), "route_bottom", bottom),
        ])
    };
    let line = (beta_core::source::OsmKind::Way, 10);
    let found = matches(&elements("Another", "One"), &openbeta);
    assert_eq!(found.climbs, [pair(line, "1")]);
    // A top does not say which climb it is.
    assert_eq!(matches(&elements("One", ""), &openbeta), Matches::default());
}

// ---------- Areas ----------

#[test]
fn an_area_matches_by_name_and_place() {
    let found = real(&[UNDERTOW_WALL]);
    assert_eq!(found.areas, [(UNDERTOW_WALL, uuid("(5) Undertow Wall"))]);
    assert!(found.inside.is_empty());
}

#[test]
fn an_area_far_away_has_no_link() {
    let osm = &osm_elements(&OSM, &[OTHER_MAIN_WALL])[&OTHER_MAIN_WALL];
    let (areas, _) = openbeta();
    let main_wall = areas.iter().find(|a| a.uuid == uuid("Main Wall")).unwrap();
    assert!(distance(osm, main_wall).unwrap() > 23_000.0);
    assert_eq!(real(&[OTHER_MAIN_WALL]), Matches::default());
}

#[test]
fn a_larger_crag_contains_osm_areas() {
    let found = real(&[&CHICA_BONITA_SIDES[..], &CHICA_BONITA_CLIMBS].concat());
    assert_eq!(found.climbs.len(), 3);
    assert!(found.areas.is_empty());
    let expected = CHICA_BONITA_SIDES.map(|id| (id, uuid("Chica Bonita Wall")));
    assert_eq!(found.inside, expected);
}

#[test]
fn the_climbs_of_an_area_decide_between_two_with_the_same_name() {
    let openbeta = (
        vec![crag("wall", "Wall"), crag("other", "Other")],
        vec![climb("1", "One", "other")],
    );
    let walls = |members: &[OsmId]| {
        all([
            relation(1, "crag", "Wall", members),
            relation(2, "crag", "Wall", &[]),
            point(1, "One"),
        ])
    };
    let found = matches(&walls(&[(Node, 1)]), &openbeta);
    assert_eq!(found.areas, [pair((Relation, 2), "wall")]);
    assert_eq!(found.inside, [pair((Relation, 1), "other")]);
    assert!(found.unclear_areas.is_empty());

    let found = matches(&walls(&[]), &openbeta);
    assert!(found.areas.is_empty());
    let expected = [1, 2].map(|id| pair((Relation, id), "wall"));
    assert_eq!(found.unclear_areas, expected);
}

#[test]
fn an_area_matches_a_larger_one_above_the_crag_of_its_climbs() {
    // The Zoo is an area with two crags in OpenBeta, and one crag in OSM.
    let below = |uuid: &str, name: &str, parent: &str| object(uuid, "areaName", name, parent);
    let openbeta = |crag_name: &str, above_zoo: &str| {
        (
            vec![
                below("zoo", "The Zoo", above_zoo),
                below("part", "Part", "zoo"),
                below("left", crag_name, "part"),
                below("right", "Right", "part"),
            ],
            vec![climb("1", "One", "left"), climb("2", "Two", "right")],
        )
    };
    let osm = |name: &str, members: &[OsmId]| {
        all([
            relation(1, "crag", name, members),
            point(1, "One"),
            point(2, "Two"),
        ])
    };
    let zoo = (Relation, 1);

    // One more matched climb does not change the result.
    for members in [&[(Node, 1)][..], &[(Node, 1), (Node, 2)]] {
        let found = matches(&osm("Zoo", members), &openbeta("Left", "region"));
        assert_eq!(found.areas, [pair(zoo, "zoo")], "{members:?}");
        assert!(found.inside.is_empty(), "{members:?}");
    }

    // The closest area with the name counts.
    let found = matches(&osm("Zoo", &[(Node, 1)]), &openbeta("Zoo", "region"));
    assert_eq!(found.areas, [pair(zoo, "left")]);
    assert!(found.unclear_areas.is_empty());

    // An area next to the crag is a different one.
    let found = matches(&osm("Right", &[(Node, 1)]), &openbeta("Left", "region"));
    assert!(found.areas.is_empty());
    assert_eq!(found.inside, [pair(zoo, "left")]);

    // Areas above each other in a loop don't stop the import.
    let found = matches(&osm("Right", &[(Node, 1)]), &openbeta("Left", "left"));
    assert!(found.areas.is_empty());
    assert_eq!(found.inside, [pair(zoo, "left")]);
}

#[test]
fn an_area_with_climbs_in_two_crags_belongs_to_none() {
    let openbeta = (
        vec![crag("a", "A"), crag("b", "B")],
        vec![climb("1", "One", "a"), climb("2", "Two", "b")],
    );
    let found = matches(
        &all([
            relation(1, "crag", "Wall", &[(Node, 1), (Node, 2)]),
            point(1, "One"),
            point(2, "Two"),
        ]),
        &openbeta,
    );
    let crags = vec!["a".to_string(), "b".to_string()];
    assert_eq!(found.split_areas, [((Relation, 1), crags)]);
    assert!(found.inside.is_empty());
    assert_eq!(found.climbs.len(), 2);
}

// ---------- Order ----------

#[test]
fn the_order_of_the_input_does_not_matter() {
    let ids = [
        &CHICA_BONITA_SIDES[..],
        &CHICA_BONITA_CLIMBS,
        &CREEP_SHOW,
        &[JAC_MAC, UNDERTOW_WALL, TOWER_OF_POWER],
    ]
    .concat();
    let elements = osm_elements(&OSM, &ids);
    let (mut areas, mut climbs) = openbeta();
    let mut groups = join(&elements).groups;
    let before = match_sources(&groups, &elements, &areas, &climbs);
    assert_eq!((before.climbs.len(), before.areas.len()), (5, 1));
    groups.reverse();
    areas.reverse();
    climbs.reverse();
    assert_eq!(match_sources(&groups, &elements, &areas, &climbs), before);
}
