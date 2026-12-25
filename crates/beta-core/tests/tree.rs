//! Checks which area contains what, with the cases of the Phase 1c design.
//! `fixtures/README.md` says where the real objects come from.

mod common;

use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::{OsmElement, OsmId, What, join};
use beta_core::source::OsmKind::{Node, Relation};
use beta_core::source::{OpenBetaKind, Source};
use beta_core::source_match::match_sources;
use beta_core::tree::{Input, Tree, TreeLink, build, list_key};
use common::{
    Elements, all, climb, crag, object, openbeta_areas, openbeta_climbs, osm_elements, point,
    relation,
};

const OSM: [&str; 2] = [
    include_str!("../../../fixtures/osm/matching.json"),
    include_str!("../../../fixtures/osm/red-river-gorge.json"),
];
const OPENBETA: [&str; 2] = [
    include_str!("../../../fixtures/openbeta/matching.json"),
    include_str!("../../../fixtures/openbeta/red-river-gorge.json"),
];

const USA: &str = "1db1e8ba-a40e-587c-88a4-64f5ea814b8e";
const KENTUCKY: &str = "8677a1b5-08b9-5ce8-b15f-0653205bbc48";
const RED_RIVER_GORGE: &str = "78da26bc-cd94-5ac8-8e1c-815f7f30a28b";
const MILITARY_WALL: &str = "e27049c2-69b8-50c5-97ad-c9a630cd69a0";
const CHICA_BONITA_WALL: &str = "c04f1589-062e-5259-bb95-e3751af2151d";

const GOOD_GRAVY: OsmId = (Node, 7_193_205_487);
const JAC_MAC: OsmId = (Node, 7_314_110_687);
const RIGHT_SIDE: OsmId = (Relation, 21_785_769);
const UNDERTOW_WALL: OsmId = (Relation, 21_776_496);
const OTHER_MAIN_WALL: OsmId = (Relation, 21_778_130);

// ---------- Helpers ----------

/// Areas and climbs.
type OpenBeta = (Vec<OpenBetaObject>, Vec<OpenBetaObject>);

fn tree(elements: &Elements, (areas, climbs): &OpenBeta, region_area: &str) -> Tree {
    let groups = join(elements).groups;
    let matches = match_sources(&groups, elements, areas, climbs);
    build(&Input {
        groups: &groups,
        matches: &matches,
        areas,
        climbs,
        region_area,
    })
}

fn openbeta() -> OpenBeta {
    let areas = OPENBETA.iter().flat_map(|file| openbeta_areas(file));
    let climbs = OPENBETA.iter().flat_map(|file| openbeta_climbs(file));
    (areas.collect(), climbs.collect())
}

/// The tree of these real objects and all OpenBeta objects in the files.
fn real(ids: &[OsmId]) -> Tree {
    tree(&osm_elements(&OSM, ids), &openbeta(), RED_RIVER_GORGE)
}

/// The made-up area "region", and these objects of it.
fn region(areas: &[OpenBetaObject], climbs: &[OpenBetaObject]) -> OpenBeta {
    let region = OpenBetaObject {
        parent: None,
        ..crag("region", "Region")
    };
    let areas = [region].into_iter().chain(areas.iter().cloned());
    (areas.collect(), climbs.to_vec())
}

fn made_up_tree(
    elements: impl IntoIterator<Item = OsmElement>,
    areas: &[OpenBetaObject],
    climbs: &[OpenBetaObject],
) -> Tree {
    tree(&all(elements), &region(areas, climbs), "region")
}

/// An area in another one than the region.
fn area_in(uuid: &str, name: &str, parent: &str) -> OpenBetaObject {
    object(uuid, "areaName", name, parent)
}

/// With a place in the order along the wall.
fn ordered(mut climb: OpenBetaObject, order: u32) -> OpenBetaObject {
    let field = ("metadata.leftRightIndex".to_string(), order.to_string());
    climb.fields.extend([field]);
    climb
}

fn osm((kind, id): OsmId) -> Source {
    Source::Osm(kind, id)
}

fn area(uuid: &str) -> Source {
    Source::OpenBeta(OpenBetaKind::Area, uuid.to_string())
}

/// Parent, order along the wall, and if it is placed.
type Place = (Option<Source>, Option<u32>, bool);

fn places(tree: &Tree, child: &Source) -> Vec<Place> {
    let links = tree.links.iter().filter(|link| link.child == *child);
    links
        .map(|link: &TreeLink| (link.parent.clone(), link.wall_order, link.is_placed))
        .collect()
}

fn placed(parent: Source) -> Place {
    (Some(parent), None, true)
}

fn not_placed(region: &str) -> Place {
    (Some(area(region)), None, false)
}

// ---------- Real areas and climbs ----------

#[test]
fn a_climb_is_only_in_its_most_exact_area() {
    let tree = real(&[GOOD_GRAVY, RIGHT_SIDE]);
    let right_side = osm(RIGHT_SIDE);
    let expected = [(Some(right_side.clone()), Some(38), true)];
    assert_eq!(places(&tree, &osm(GOOD_GRAVY)), expected);
    let expected = [placed(area(CHICA_BONITA_WALL))];
    assert_eq!(places(&tree, &right_side), expected);
    assert!(tree.loops.is_empty());
}

#[test]
fn a_match_is_one_child() {
    let tree = real(&[UNDERTOW_WALL, JAC_MAC]);
    assert_eq!(places(&tree, &osm(UNDERTOW_WALL)).len(), 1);
    let undertow_wall = area("2496123b-7080-5b5f-8d4d-f26c6abc5c32");
    assert!(places(&tree, &undertow_wall).is_empty());

    let expected = [(Some(area(MILITARY_WALL)), Some(29), true)];
    assert_eq!(places(&tree, &osm(JAC_MAC)), expected);
    let jac_mac = "91cca9ba-74ca-55e8-8df1-ffb45f805227".to_string();
    let jac_mac = Source::OpenBeta(OpenBetaKind::Climb, jac_mac);
    assert!(places(&tree, &jac_mac).is_empty());
}

#[test]
fn an_area_without_a_link_is_not_placed() {
    let tree = real(&[OTHER_MAIN_WALL]);
    let expected = [not_placed(RED_RIVER_GORGE)];
    assert_eq!(places(&tree, &osm(OTHER_MAIN_WALL)), expected);
}

#[test]
fn the_region_and_the_areas_above_it_are_placed() {
    let tree = real(&[]);
    assert_eq!(places(&tree, &area(USA)), [(None, None, true)]);
    assert_eq!(places(&tree, &area(KENTUCKY)), [placed(area(USA))]);
    let expected = [placed(area(KENTUCKY))];
    assert_eq!(places(&tree, &area(RED_RIVER_GORGE)), expected);
}

#[test]
fn every_area_and_climb_is_in_the_tree() {
    let tree = real(&[GOOD_GRAVY, RIGHT_SIDE, JAC_MAC, UNDERTOW_WALL]);
    let (areas, climbs) = openbeta();
    let count = |what: What| tree.links.iter().filter(|link| link.what == what).count();
    // "Right Side" is only in OSM. The other three are in both.
    assert_eq!(count(What::Area), areas.len() + 1);
    assert_eq!(count(What::Route), climbs.len());
}

// ---------- Not placed ----------

#[test]
fn a_climb_without_an_area_is_not_placed() {
    let tree = made_up_tree([point(1, "One")], &[], &[]);
    assert_eq!(places(&tree, &osm((Node, 1))), [not_placed("region")]);
}

#[test]
fn a_parent_that_is_not_among_the_objects_is_ignored() {
    let areas = [area_in("a", "A", "gone")];
    let climbs = [ordered(climb("1", "One", "gone"), 3)];
    let tree = made_up_tree([], &areas, &climbs);
    assert_eq!(places(&tree, &area("a")), [not_placed("region")]);
    let one = Source::OpenBeta(OpenBetaKind::Climb, "1".to_string());
    assert_eq!(places(&tree, &one), [not_placed("region")]);
}

#[test]
fn without_the_region_area_nothing_is_above() {
    let tree = tree(&all([point(1, "One")]), &(vec![], vec![]), "region");
    assert_eq!(places(&tree, &osm((Node, 1))), [(None, None, false)]);
    assert!(tree.loops.is_empty());
}

// ---------- Loops ----------

#[test]
fn openbeta_counts_before_osm() {
    // OSM has A in B.
    let (a, b) = ((Relation, 1), (Relation, 2));
    let elements = [
        relation(1, "crag", "A", &[]),
        relation(2, "area", "B", &[a]),
    ];
    let areas = [crag("a", "A"), area_in("b", "B", "a")];
    let tree = made_up_tree(elements, &areas, &[]);
    assert_eq!(places(&tree, &osm(b)), [placed(osm(a))]);
    assert_eq!(places(&tree, &osm(a)), [placed(area("region"))]);
    assert_eq!(tree.loops, [(osm(a), osm(b))]);
}

#[test]
fn three_osm_areas_in_a_loop() {
    let ids = [1, 2, 3].map(|id| (Relation, id));
    // 1 is in 3, 2 is in 1, and 3 is in 2.
    let tree = made_up_tree(
        [
            relation(1, "area", "One", &[ids[1]]),
            relation(2, "area", "Two", &[ids[2]]),
            relation(3, "area", "Three", &[ids[0]]),
        ],
        &[],
        &[],
    );
    assert_eq!(tree.loops, [(osm(ids[2]), osm(ids[1]))]);
    assert_eq!(places(&tree, &osm(ids[0])), [placed(osm(ids[2]))]);
    assert_eq!(places(&tree, &osm(ids[1])), [placed(osm(ids[0]))]);
    assert_eq!(places(&tree, &osm(ids[2])), [not_placed("region")]);
}

#[test]
fn two_openbeta_areas_in_a_loop() {
    let areas = [area_in("a", "A", "b"), area_in("b", "B", "a")];
    let tree = made_up_tree([], &areas, &[]);
    assert_eq!(tree.loops, [(area("b"), area("a"))]);
    assert_eq!(places(&tree, &area("a")), [placed(area("b"))]);
    assert_eq!(places(&tree, &area("b")), [not_placed("region")]);

    // An area in itself.
    let tree = made_up_tree([], &[area_in("a", "A", "a")], &[]);
    assert_eq!(tree.loops, [(area("a"), area("a"))]);
    assert_eq!(places(&tree, &area("a")), [not_placed("region")]);
}

#[test]
fn an_osm_area_around_the_region() {
    let (region, around) = ((Relation, 1), (Relation, 2));
    let elements = [
        relation(1, "area", "Region", &[]),
        relation(2, "area", "Around", &[region]),
    ];
    let tree = made_up_tree(elements, &[], &[]);
    assert_eq!(places(&tree, &osm(around)), [(None, None, false)]);
    assert_eq!(places(&tree, &osm(region)), [placed(osm(around))]);
    assert_eq!(tree.loops, [(osm(around), osm(region))]);
}

// ---------- Several areas ----------

#[test]
fn a_climb_in_two_areas_has_the_order_only_in_its_crag() {
    let (inside, other) = ((Relation, 1), (Relation, 2));
    let elements = [
        relation(1, "crag", "Right Side", &[(Node, 1)]),
        // Its other climb is in another crag, so it belongs to none.
        relation(2, "crag", "Left Side", &[(Node, 1), (Node, 2)]),
        point(1, "One"),
        point(2, "Two"),
    ];
    let areas = [crag("c", "Wall"), crag("d", "Other")];
    let climbs = [
        ordered(climb("1", "One", "c"), 7),
        ordered(climb("2", "Two", "d"), 0),
    ];
    let tree = made_up_tree(elements, &areas, &climbs);
    let expected = [
        (Some(osm(inside)), Some(7), true),
        (Some(osm(other)), None, true),
    ];
    assert_eq!(places(&tree, &osm((Node, 1))), expected);
    assert_eq!(places(&tree, &osm(inside)), [placed(area("c"))]);
    assert_eq!(places(&tree, &osm(other)), [not_placed("region")]);
    // The first in the order along the wall is 0, and not unknown.
    let expected = [
        (Some(osm(other)), None, true),
        (Some(area("d")), Some(0), true),
    ];
    assert_eq!(places(&tree, &osm((Node, 2))), expected);
}

#[test]
fn an_area_is_not_also_in_the_area_above_its_parent() {
    let (top, middle, bottom) = ((Relation, 1), (Relation, 2), (Relation, 3));
    let elements = [
        relation(1, "area", "Top", &[middle, bottom]),
        relation(2, "area", "Middle", &[bottom]),
        relation(3, "crag", "Bottom", &[]),
    ];
    let tree = made_up_tree(elements, &[], &[]);
    assert_eq!(places(&tree, &osm(bottom)), [placed(osm(middle))]);
    assert_eq!(places(&tree, &osm(middle)), [placed(osm(top))]);
}

/// The region area is above an area that is not placed, as above any other.
#[test]
fn nothing_is_also_in_the_region_above_an_area_that_is_not_placed() {
    let (around, wall) = ((Relation, 1), (Relation, 2));
    let elements = [
        // Its climbs are in several OpenBeta areas, so it belongs to none.
        relation(1, "area", "Around", &[wall, (Node, 1), (Node, 2)]),
        relation(2, "crag", "Wall", &[]),
        point(1, "One"),
        point(2, "Two"),
    ];
    let areas = [crag("w", "Wall"), crag("d", "Other")];
    let climbs = [
        ordered(climb("1", "One", "region"), 4),
        climb("2", "Two", "d"),
    ];
    let tree = made_up_tree(elements, &areas, &climbs);
    assert_eq!(places(&tree, &osm(around)), [not_placed("region")]);
    assert_eq!(places(&tree, &osm(wall)), [placed(osm(around))]);
    let expected = [(Some(osm(around)), Some(4), true)];
    assert_eq!(places(&tree, &osm((Node, 1))), expected);
    assert!(tree.loops.is_empty());
}

// ---------- Order ----------

#[test]
fn the_order_of_the_input_does_not_matter() {
    let real = [
        osm_elements(&OSM, &[GOOD_GRAVY, RIGHT_SIDE, JAC_MAC, OTHER_MAIN_WALL]),
        // Two loops, which share an area.
        all([
            relation(1, "area", "One", &[(Relation, 2), (Relation, 3)]),
            relation(2, "area", "Two", &[(Relation, 1)]),
            relation(3, "area", "Three", &[(Relation, 1)]),
        ]),
    ];
    let elements: Elements = real.into_iter().flatten().collect();
    let (mut areas, mut climbs) = openbeta();
    let mut groups = join(&elements).groups;
    let mut matches = match_sources(&groups, &elements, &areas, &climbs);
    let before = build(&Input {
        groups: &groups,
        matches: &matches,
        areas: &areas,
        climbs: &climbs,
        region_area: RED_RIVER_GORGE,
    });
    assert_eq!(before.loops.len(), 2);
    assert!(
        before
            .links
            .is_sorted_by_key(|link| (&link.child, &link.parent))
    );

    groups.reverse();
    groups.iter_mut().for_each(|group| group.areas.reverse());
    areas.reverse();
    climbs.reverse();
    matches.climbs.reverse();
    matches.areas.reverse();
    matches.inside.reverse();
    let after = build(&Input {
        groups: &groups,
        matches: &matches,
        areas: &areas,
        climbs: &climbs,
        region_area: RED_RIVER_GORGE,
    });
    assert_eq!(after, before);
}

#[test]
fn a_list_has_a_fixed_order() {
    // Placed, order along the wall, name, ID.
    let sorted = [
        (true, Some(0), Some("Z"), "9"),
        (true, Some(2), None, "8"),
        (true, Some(10), Some("A"), "7"),
        (true, None, Some("alpha"), "6"),
        (true, None, Some("Beta"), "4"),
        (true, None, Some("beta"), "5"),
        (true, None, None, "2"),
        (true, None, None, "3"),
        (false, Some(0), Some("A"), "1"),
        (false, None, None, "0"),
    ];
    let key = |(is_placed, order, name, id): (bool, Option<i64>, Option<&str>, &str)| {
        list_key(is_placed, order, name, id)
    };
    assert!(sorted.is_sorted_by(|a, b| key(*a) < key(*b)));
}
