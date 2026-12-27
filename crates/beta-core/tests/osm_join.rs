//! Checks which OSM objects are joined, with the cases of the Phase 1a design.
//! `fixtures/README.md` says where the real objects come from.

mod common;

use std::collections::BTreeSet;

use beta_core::length::Covers;
use beta_core::osm::{self, OsmRecord};
use beta_core::osm_join::{
    Group, Joined, OsmElement, OsmId, What, Why, group_from_links, join, objects,
};
use beta_core::route::RouteRecord;
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_core::source::Source;
use common::{Elements, all, all_osm_elements, line, made_up, north, osm_elements, relation};

/// All files in `fixtures/osm/`.
const FILES: [&str; 8] = [
    include_str!("../../../fixtures/osm/matching.json"),
    include_str!("../../../fixtures/osm/red-river-gorge.json"),
    include_str!("../../../fixtures/osm/quebec.json"),
    include_str!("../../../fixtures/osm/single-cases.json"),
    include_str!("../../../fixtures/osm/shawangunks.json"),
    include_str!("../../../fixtures/osm/red-river-gorge-areas.json"),
    include_str!("../../../fixtures/osm/hazards.json"),
    include_str!("../../../fixtures/osm/falls-of-lana.json"),
];

// ---------- Helpers ----------

fn real(ids: &[OsmId]) -> Elements {
    osm_elements(&FILES, ids)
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
fn a_pitch_that_is_not_in_the_answer_can_be_the_longest() {
    let with_length = |mut element: OsmElement, metres: &str| {
        let tag = ("climbing:length".to_string(), metres.to_string());
        element.tags.extend([tag]);
        element
    };
    // The answer has the first pitch, but not the other member.
    let read = |other: OsmId, pitches: Option<&str>| {
        let mut climb = relation(1, "route", "Long", &[(Way, 10), other]);
        if let Some(pitches) = pitches {
            climb.tags.insert("climbing:pitches".into(), pitches.into());
        }
        let pitch = line(10, "route", "", &[1, 2]);
        let elements = all([with_length(climb, "20"), with_length(pitch, "20")]);
        let record = route_records(only(&join(&elements)), &elements).remove(0);
        assert_eq!(record.pitches.len(), 1);
        (record.longest_pitch(), record.length.unwrap().covers)
    };
    let unknown = (None, Covers::NotStated);
    let known = (Some(20.0), Covers::WholeRoute);
    assert_eq!(read((Way, 11), None), unknown);
    assert_eq!(read((Way, 11), Some("2")), unknown);
    // The other line is not a pitch, because the climb has only one.
    assert_eq!(read((Way, 11), Some("1")), known);
    // A point is never a pitch.
    assert_eq!(read((Node, 11), None), known);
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

// ---------- A group from its links ----------

/// The group of an ID that has these links, from the objects that a server loads:
/// those of the links, and the lines in their relations.
fn from_links(group: &Group, elements: &Elements) -> (Group, Elements) {
    let linked: BTreeSet<OsmId> = part_ids(group).into_iter().collect();
    let mut loaded: Elements = elements.clone();
    let lines: BTreeSet<OsmId> = linked
        .iter()
        .chain([&group.main])
        .filter_map(|id| elements.get(id))
        .flat_map(|element| element.members.iter().copied())
        .filter(|(kind, _)| *kind == Way)
        .collect();
    loaded.retain(|id, _| *id == group.main || linked.contains(id) || lines.contains(id));
    let group = group_from_links(group.what, group.main, &linked, &loaded);
    (group, loaded)
}

#[test]
fn links_give_the_same_objects_as_the_join() {
    let mut with_pitches = 0;
    for file in FILES {
        let elements = all_osm_elements(file);
        for mut group in join(&elements).groups {
            // The tree has the areas.
            group.areas.clear();
            let (linked, loaded) = from_links(&group, &elements);
            assert!(linked.areas.is_empty());
            assert_eq!(part_ids(&linked), part_ids(&group));
            assert_eq!(objects(&linked, &loaded), objects(&group, &elements));
            let is_pitch = |(_, why): &(OsmId, Why)| *why == Why::Pitch;
            assert_eq!(
                linked.parts.iter().filter(|part| is_pitch(part)).count(),
                group.parts.iter().filter(|part| is_pitch(part)).count()
            );
            with_pitches += usize::from(group.parts.iter().any(is_pitch));
        }
    }
    assert_eq!(with_pitches, 2);
}

/// A relation with two pitches, one of them twice, and points on them.
fn long_climb() -> Elements {
    all([
        relation(
            1,
            "route",
            "Long",
            &[(Way, 12), (Node, 5), (Way, 11), (Way, 12)],
        ),
        line(11, "route", "", &[1, 2]),
        line(12, "route", "", &[2, 3]),
        made_up((Node, 1), "route_bottom", ""),
        made_up((Node, 3), "route_top", ""),
    ])
}

#[test]
fn links_give_pitches_in_the_order_of_the_relation() {
    let elements = long_climb();
    let mut group = only(&join(&elements)).clone();
    let (linked, loaded) = from_links(&group, &elements);
    let expected = [
        ((Way, 12), Why::Pitch),
        ((Way, 11), Why::Pitch),
        ((Node, 1), Why::Linked),
        ((Node, 3), Why::Linked),
    ];
    assert_eq!(linked.parts, expected);
    assert_eq!(objects(&linked, &loaded), objects(&group, &elements));

    // Another climb can have the same line as a pitch.
    let mut elements = elements;
    let other = relation(2, "route", "Other", &[(Way, 11)]);
    elements.insert(other.id(), other);
    for main in [(Relation, 1), (Relation, 2)] {
        group = self::group(&join(&elements), main).clone();
        let (linked, loaded) = from_links(&group, &elements);
        assert_eq!(objects(&linked, &loaded), objects(&group, &elements));
    }
}

#[test]
fn a_linked_pitch_that_was_not_loaded_is_unread() {
    let mut elements = long_climb();
    elements.remove(&(Way, 11));
    // The caller leaves out what is gone, also from the links.
    let linked = BTreeSet::from([(Way, 12)]);
    let group = group_from_links(What::Route, (Relation, 1), &linked, &elements);
    let objects = objects(&group, &elements);
    assert_eq!(objects.len(), 1);
    assert!(objects[0].has_unread_lines);
    let members: Vec<u64> = objects[0].members.iter().map(|m| m.id).collect();
    assert_eq!(members, [12]);

    // Also if the link is still there.
    let linked = BTreeSet::from([(Way, 11), (Way, 12)]);
    let group = group_from_links(What::Route, (Relation, 1), &linked, &elements);
    let objects = self::objects(&group, &elements);
    assert_eq!((objects.len(), objects[0].members.len()), (1, 1));
    assert!(objects[0].has_unread_lines);
}

#[test]
fn a_line_that_is_not_linked_is_not_a_pitch() {
    let elements = long_climb();
    let linked = BTreeSet::from([(Way, 12)]);
    let group = group_from_links(What::Route, (Relation, 1), &linked, &elements);
    assert_eq!(group.parts, [((Way, 12), Why::Pitch)]);
    let read = objects(&group, &elements);
    assert_eq!((read.len(), read[0].members.len()), (1, 1));
    // It could be the longest pitch.
    assert!(read[0].has_unread_lines);

    // A line that is not a climb can't be a pitch.
    let mut elements = elements;
    let line = elements.get_mut(&(Way, 11)).unwrap();
    line.tags.insert("climbing".into(), "crag".into());
    assert!(!objects(&group, &elements)[0].has_unread_lines);

    // A linked line that is no longer a climb is an object of its own.
    let line = elements.get_mut(&(Way, 12)).unwrap();
    line.tags.insert("climbing".into(), "crag".into());
    let group = group_from_links(What::Route, (Relation, 1), &linked, &elements);
    assert_eq!(group.parts, [((Way, 12), Why::Linked)]);
}

/// Its length would look like that of the whole climb.
#[test]
fn a_former_pitch_is_not_read_as_the_whole_climb() {
    let mut elements = long_climb();
    let long = elements.get_mut(&(Relation, 1)).unwrap();
    long.members.retain(|member| *member != (Way, 11));
    let linked = BTreeSet::from([(Way, 11), (Way, 12), (Node, 1)]);
    let group = group_from_links(What::Route, (Relation, 1), &linked, &elements);
    let expected = [((Way, 12), Why::Pitch), ((Node, 1), Why::Linked)];
    assert_eq!(group.parts, expected);
    // The relation no longer has it, so nothing is missing.
    assert!(!objects(&group, &elements)[0].has_unread_lines);

    // Also if the relation was deleted first, and a pitch took its ID.
    let elements = long_climb();
    let linked = BTreeSet::from([(Relation, 1), (Way, 12)]);
    let group = group_from_links(What::Route, (Way, 11), &linked, &elements);
    assert_eq!(group.parts, [((Relation, 1), Why::Linked)]);
    let read = objects(&group, &elements);
    assert!(read[1].members.is_empty());
    assert!(read[1].has_unread_lines);
}

#[test]
fn a_line_that_replaced_another_one_keeps_its_record() {
    let elements = all([line(1, "route", "Old", &[]), line(2, "route", "New", &[])]);
    let linked = BTreeSet::from([(Way, 1)]);
    let group = group_from_links(What::Route, (Way, 2), &linked, &elements);
    assert_eq!(group.parts, [((Way, 1), Why::Linked)]);
}
