//! Tests of the links between OSM and OpenBeta, with a database. Run them with
//! `npm run test:db`.
//!
//! The answers are `import.json` and `openbeta.json`. Every import checks that
//! the links of the OpenBeta objects to their own IDs stay.

mod common;

use std::collections::BTreeSet;

use beta_core::osm_join::OsmId;
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_ingest::openbeta::OpenBetaAnswer;
use beta_ingest::overpass::Answer;
use beta_ingest::region::REGIONS;
use beta_ingest::report::{MatchCounts, MatchReport};
use common::{
    Links, OPENBETA_FILE, add, at, climb, count, crag, file, imported, links, main_id, openbeta_at,
    openbeta_imported,
};
use sqlx::PgPool;

const LEFT: OsmId = (Way, 13);
const RIGHT: OsmId = (Way, 14);

// ---------- Answers ----------

/// `import.json` with two more areas. "Right Side" is inside "Long Wall", as
/// "Made-up Wall" is, and "Other Wall" is the same as crag 2.
fn osm(day: u32) -> Answer {
    let mut answer = at(day, file());
    add(&mut answer, (Relation, 103), "crag", &[]);
    name(&mut answer, (Relation, 103), "Right Side");
    answer.elements.get_mut(&(Relation, 103)).unwrap().members = vec![RIGHT];
    answer.details.get_mut(&(Relation, 103)).unwrap().roles = vec![String::new()];
    add(&mut answer, (Node, 104), "crag", &[]);
    name(&mut answer, (Node, 104), "Other Wall");
    place(&mut answer, (Node, 104), 37.7101);
    answer
}

fn openbeta(day: u32) -> OpenBetaAnswer {
    openbeta_at(day, OPENBETA_FILE)
}

fn name(answer: &mut Answer, id: OsmId, name: &str) {
    let element = answer.elements.get_mut(&id).unwrap();
    element.tags.insert("name".to_string(), name.to_string());
}

fn place(answer: &mut Answer, id: OsmId, latitude: f64) {
    let element = answer.elements.get_mut(&id).unwrap();
    (element.latitude, element.longitude) = (latitude, -83.71);
}

fn without(mut answer: Answer, id: OsmId) -> Answer {
    answer.elements.remove(&id).unwrap();
    answer.details.remove(&id).unwrap();
    answer
}

// ---------- Imports ----------

/// The links of the OpenBeta objects to their own IDs.
fn own_ids(links: &Links) -> BTreeSet<(String, String)> {
    let mains = links.iter().filter(|(_, is_main)| **is_main);
    let mains = mains.map(|(link, _)| link.clone());
    mains
        .filter(|(source, _)| source.starts_with("openbeta/"))
        .collect()
}

async fn check_links(pool: &PgPool, before: &Links) {
    let after = links(pool).await;
    let own = own_ids(&after);
    assert!(own_ids(before).is_subset(&own), "a main link has changed");
    let ids: BTreeSet<&String> = own.iter().map(|(_, id)| id).collect();
    for (source, id) in after.keys() {
        assert!(
            !source.starts_with("osm/") || !ids.contains(id),
            "{source} is linked to the ID of an OpenBeta object"
        );
    }
}

async fn import_osm(pool: &PgPool, answer: &Answer) -> MatchReport {
    let before = links(pool).await;
    let report = imported(pool, answer).await;
    check_links(pool, &before).await;
    report.matching.unwrap()
}

async fn import_openbeta(pool: &PgPool, answer: &OpenBetaAnswer) -> MatchReport {
    let before = links(pool).await;
    let report = openbeta_imported(pool, answer).await;
    check_links(pool, &before).await;
    report.matching.unwrap()
}

/// Both sources, OSM first.
async fn both(pool: &PgPool) -> Links {
    let before = links(pool).await;
    let report = imported(pool, &osm(1)).await;
    assert_eq!(report.matching, None);
    check_links(pool, &before).await;
    import_openbeta(pool, &openbeta(1)).await;
    links(pool).await
}

fn openbeta_climb(number: u32) -> String {
    format!("openbeta/climb/{}", climb(number))
}

/// The ID that an object is a part of.
fn part_id(links: &Links, source: &str) -> Option<String> {
    let mut parts = links.iter().filter(|(_, is_main)| !**is_main);
    parts
        .find(|((s, _), _)| s == source)
        .map(|((_, id), _)| id.clone())
}

/// New, lost and moved matches.
fn changes(counts: &MatchCounts) -> (usize, usize, usize) {
    (counts.new, counts.lost, counts.moved)
}

/// Each OpenBeta object with a match, and the main object of the ID that it is a
/// part of.
fn matched(links: &Links) -> BTreeSet<(String, String)> {
    let parts = links
        .iter()
        .filter(|((source, _), is_main)| source.starts_with("openbeta/") && !**is_main);
    parts
        .map(|((source, id), _)| {
            let mut mains = links.iter().filter(|(_, is_main)| **is_main);
            let ((main, _), _) = mains.find(|((_, other), _)| other == id).unwrap();
            (source.clone(), main.clone())
        })
        .collect()
}

// ---------- The report ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn both_sources_are_matched(pool: PgPool) {
    imported(&pool, &osm(1)).await;
    let report = import_openbeta(&pool, &openbeta(1)).await;
    let climbs = MatchCounts {
        matched: 4,
        only_osm: 0,
        only_openbeta: 1,
        new: 4,
        ..MatchCounts::default()
    };
    let areas = MatchCounts {
        matched: 1,
        only_osm: 2,
        only_openbeta: 2,
        new: 1,
        ..MatchCounts::default()
    };
    assert_eq!((&report.climbs, &report.areas), (&climbs, &areas));
    let inside: Vec<_> = report.inside.iter().map(|line| line.osm).collect();
    assert_eq!(inside, [(Relation, 102), (Relation, 103)]);
    let long_wall = format!("openbeta/area/{}", crag(1));
    assert!(report.inside.iter().all(|line| line.openbeta == long_wall));
    assert!(report.unclear.is_empty() && report.split_areas.is_empty());
    assert!(report.areas_without_link.is_empty());

    let expected = [
        ("osm/node/104", format!("openbeta/area/{}", crag(2))),
        ("osm/relation/101", openbeta_climb(4)),
        ("osm/way/13", openbeta_climb(1)),
        ("osm/way/14", openbeta_climb(2)),
        ("osm/way/15", openbeta_climb(3)),
    ];
    let links = links(&pool).await;
    let expected_links = expected
        .clone()
        .map(|(osm, other)| (other, osm.to_string()));
    assert_eq!(matched(&links), BTreeSet::from(expected_links));

    // The list has one line for each match, sorted by the text of the source.
    let text = report.list_text();
    let (license, lines) = text.split_once('\n').unwrap();
    assert!(license.contains("© OpenStreetMap contributors, ODbL 1.0"));
    let lines: Vec<&str> = lines.lines().collect();
    assert_eq!(lines.len(), expected.len());
    for (line, (osm, other)) in lines.iter().zip(&expected) {
        assert!(line.starts_with(&format!("{osm}\t{other}\t")), "{line}");
    }
    // The grades of the line and of its point, and then that of OpenBeta.
    assert!(
        lines[4].ends_with("\tWith a Point\tWith a Point\t5.5, 5.6\t5.6"),
        "{}",
        lines[4]
    );
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn unclear_climbs_and_strange_names_are_reported(pool: PgPool) {
    let mut answer = osm(1);
    name(&mut answer, LEFT, "Two\u{1b}[2J");
    name(&mut answer, RIGHT, "Two\u{1b}[2J");
    imported(&pool, &answer).await;
    let mut other = openbeta(1);
    for object in &mut other.climbs {
        if object.uuid == climb(1) {
            object.fields.insert("name".into(), "Two\t[2J".into());
        }
        // In another crag than the other climbs of the OSM area.
        if object.uuid == climb(3) {
            object.parent = Some(crag(2));
        }
    }
    // Near enough for the climbs.
    let crag_2 = other.areas.iter_mut().find(|area| area.uuid == crag(2));
    let crag_2 = crag_2.unwrap();
    (crag_2.latitude, crag_2.longitude) = (Some(37.705), Some(-83.705));
    let report = import_openbeta(&pool, &other).await;
    let unclear: Vec<_> = report.unclear.iter().map(|line| line.osm).collect();
    assert_eq!(unclear, [LEFT, RIGHT]);
    let crags = [1, 2].map(|number| format!("openbeta/area/{}", crag(number)));
    assert_eq!(report.split_areas.len(), 1);
    assert_eq!(report.split_areas[0].0.object, (Relation, 102));
    assert_eq!(report.split_areas[0].1, crags);
    let without_link: Vec<_> = report.areas_without_link.iter().map(|a| a.object).collect();
    assert_eq!(without_link, [(Relation, 102), (Relation, 103)]);

    let text = report.to_string();
    assert!(text.contains(r"Two\u{1b}[2J"), "{text}");
    assert!(text.contains(r"Two\t[2J"), "{text}");
    let controls: BTreeSet<char> = text.chars().filter(|c| c.is_control()).collect();
    assert_eq!(controls, BTreeSet::from(['\n', '\t']));
}

// ---------- IDs ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_second_import_changes_no_link(pool: PgPool) {
    let before = both(&pool).await;
    let ids = count(&pool, "climbing_id").await;
    for report in [
        import_openbeta(&pool, &openbeta(1)).await,
        import_osm(&pool, &osm(1)).await,
        import_openbeta(&pool, &openbeta(2)).await,
    ] {
        assert_eq!(changes(&report.climbs), (0, 0, 0));
        assert_eq!(changes(&report.areas), (0, 0, 0));
        assert_eq!((report.climbs.matched, report.areas.matched), (4, 1));
    }
    assert_eq!(links(&pool).await, before);
    assert_eq!(count(&pool, "climbing_id").await, ids);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_order_of_the_imports_does_not_matter(pool: PgPool) {
    let osm_first = both(&pool).await;
    // The two areas above the region also have an ID.
    assert_eq!(own_ids(&osm_first).len(), 10);

    // As in a new database.
    sqlx::query(
        "TRUNCATE import_run, osm_object, osm_member, openbeta_object, climbing_id, source_link,
             tree_link, photo_link",
    )
    .execute(&pool)
    .await
    .unwrap();
    let alone = import_openbeta(&pool, &openbeta(1)).await;
    assert_eq!((alone.climbs.matched, alone.climbs.only_openbeta), (0, 5));
    assert_eq!((alone.areas.matched, alone.areas.only_openbeta), (0, 3));
    let own = own_ids(&links(&pool).await);
    assert_eq!((own.len(), links(&pool).await.len()), (10, 10));

    import_osm(&pool, &osm(1)).await;
    let openbeta_first = links(&pool).await;
    assert_eq!(own_ids(&openbeta_first), own);
    assert_eq!(matched(&openbeta_first), matched(&osm_first));
    let sources = |links: &Links| -> Vec<(String, bool)> {
        let links = links.iter().map(|((s, _), is_main)| (s.clone(), *is_main));
        let mut sources: Vec<_> = links.collect();
        sources.sort();
        sources
    };
    assert_eq!(sources(&openbeta_first), sources(&osm_first));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn without_openbeta_an_osm_import_makes_no_links(pool: PgPool) {
    let report = imported(&pool, &osm(1)).await;
    assert_eq!(report.matching, None);
    assert!(!report.to_string().contains("OpenBeta"));
    assert!(matched(&links(&pool).await).is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn osm_adds_a_climb_that_openbeta_had(pool: PgPool) {
    imported(&pool, &without(osm(1), LEFT)).await;
    import_openbeta(&pool, &openbeta(1)).await;
    let before = links(&pool).await;
    assert_eq!(part_id(&before, &openbeta_climb(1)), None);

    let report = import_osm(&pool, &osm(2)).await;
    assert_eq!(changes(&report.climbs), (1, 0, 0));
    let after = links(&pool).await;
    let id = main_id(&after, "osm/way/13");
    assert!(before.keys().all(|(_, old)| *old != id));
    assert_eq!(part_id(&after, &openbeta_climb(1)), Some(id));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_renamed_climb_loses_its_match_and_gets_it_back(pool: PgPool) {
    let before = both(&pool).await;
    let ids = count(&pool, "climbing_id").await;
    let mut renamed = osm(2);
    name(&mut renamed, LEFT, "Another Name");
    let report = import_osm(&pool, &renamed).await;
    assert_eq!(changes(&report.climbs), (0, 1, 0));
    let apart = links(&pool).await;
    assert_eq!(part_id(&apart, &openbeta_climb(1)), None);
    let id = main_id(&before, "osm/way/13");
    assert_eq!(main_id(&apart, "osm/way/13"), id);

    let report = import_osm(&pool, &osm(3)).await;
    assert_eq!(changes(&report.climbs), (1, 0, 0));
    assert_eq!(links(&pool).await, before);
    assert_eq!(count(&pool, "climbing_id").await, ids);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_deleted_osm_climb_keeps_its_id(pool: PgPool) {
    let before = both(&pool).await;
    let report = import_osm(&pool, &without(osm(2), LEFT)).await;
    assert_eq!(changes(&report.climbs), (0, 1, 0));
    let mut expected = before.clone();
    let id = main_id(&before, "osm/way/13");
    expected.remove(&(openbeta_climb(1), id.clone())).unwrap();
    // The top that it shared is still in the answer, and now only on the other line.
    expected.remove(&("osm/node/9".to_string(), id)).unwrap();
    assert_eq!(links(&pool).await, expected);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_match_moves_to_a_climb_that_is_drawn_again(pool: PgPool) {
    let before = both(&pool).await;
    let mut answer = without(osm(2), LEFT);
    add(&mut answer, (Way, 23), "route", &[41, 9]);
    name(&mut answer, (Way, 23), "Left");
    place(&mut answer, (Way, 23), 37.7002);
    let report = import_osm(&pool, &answer).await;
    assert_eq!(changes(&report.climbs), (0, 0, 1));
    let after = links(&pool).await;
    let id = main_id(&after, "osm/way/23");
    assert_ne!(id, main_id(&before, "osm/way/13"));
    assert_eq!(part_id(&after, &openbeta_climb(1)), Some(id));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn openbeta_replaces_a_climb(pool: PgPool) {
    let before = both(&pool).await;
    let mut answer = openbeta(2);
    let replaced = answer.climbs.iter_mut().find(|c| c.uuid == climb(1));
    replaced.unwrap().uuid = climb(9);
    let report = import_openbeta(&pool, &answer).await;
    assert_eq!(changes(&report.climbs), (1, 0, 0));
    let after = links(&pool).await;
    // The old one keeps its links.
    assert!(
        before
            .iter()
            .all(|(link, main)| after.get(link) == Some(main))
    );
    let id = main_id(&after, "osm/way/13");
    assert_eq!(part_id(&after, &openbeta_climb(9)), Some(id));
    let own = main_id(&after, &openbeta_climb(9));
    assert!(before.keys().all(|(_, old)| *old != own));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_that_becomes_an_area_loses_its_match(pool: PgPool) {
    both(&pool).await;
    let mut answer = osm(2);
    let left = answer.elements.get_mut(&LEFT).unwrap();
    left.tags.insert("climbing".into(), "crag".into());
    let report = import_osm(&pool, &answer).await;
    assert_eq!(changes(&report.climbs), (0, 1, 0));
    assert_eq!(part_id(&links(&pool).await, &openbeta_climb(1)), None);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_with_its_center_outside_the_box_is_matched(pool: PgPool) {
    let edge = REGIONS[0].south;
    let mut answer = osm(1);
    add(&mut answer, (Way, 50), "route", &[51, 52]);
    name(&mut answer, (Way, 50), "Only in OpenBeta");
    place(&mut answer, (Way, 50), edge - 0.001);
    add(&mut answer, (Node, 51), "route_bottom", &[]);
    place(&mut answer, (Node, 51), edge + 0.001);
    imported(&pool, &answer).await;
    let mut other = openbeta(1);
    let crag_2 = other.areas.iter_mut().find(|area| area.uuid == crag(2));
    crag_2.unwrap().latitude = Some(edge);
    let report = import_openbeta(&pool, &other).await;
    assert_eq!((report.climbs.matched, report.climbs.only_osm), (5, 0));
    let links = links(&pool).await;
    let id = main_id(&links, "osm/way/50");
    assert_eq!(part_id(&links, "osm/node/51"), Some(id.clone()));
    assert_eq!(part_id(&links, &openbeta_climb(5)), Some(id));
}
