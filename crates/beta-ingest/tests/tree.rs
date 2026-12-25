//! Tests of the stored area tree, with a database. Run them with
//! `npm run test:db`.
//!
//! The answers are `import.json` and `openbeta.json`.

mod common;

use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_ingest::openbeta::OpenBetaAnswer;
use beta_ingest::openbeta_store;
use beta_ingest::overpass::Answer;
use beta_ingest::region::REGIONS;
use beta_ingest::report::{MatchReport, TreeReport};
use beta_ingest::store::{Outcome, import};
use common::{
    OPENBETA_FILE, TreeRow, add, at, climb, count, crag, file, imported, openbeta_at,
    openbeta_imported, points, tree,
};
use sqlx::PgPool;

const LEFT: &str = "osm/way/13";

fn openbeta(day: u32) -> OpenBetaAnswer {
    openbeta_at(day, OPENBETA_FILE)
}

/// `import.json` with a climb without an area.
fn osm(day: u32) -> Answer {
    let mut answer = at(day, file());
    add(&mut answer, (Node, 200), "route_bottom", &[]);
    answer
}

fn openbeta_climb(number: u32) -> String {
    format!("openbeta/climb/{}", climb(number))
}

fn openbeta_area(uuid: &str) -> String {
    format!("openbeta/area/{uuid}")
}

/// The last area in the path of the region, and those above it.
fn path() -> [String; 3] {
    let path = REGIONS[0].openbeta_path;
    [path[0], path[1], path[2]].map(openbeta_area)
}

fn row(child: &str, parent: &str, order: Option<i64>) -> TreeRow {
    (child.to_string(), Some(parent.to_string()), order, true)
}

/// The rows of these climbs or areas.
async fn rows_of(pool: &PgPool, child: &str) -> Vec<TreeRow> {
    let rows = tree(pool).await.into_iter();
    rows.filter(|(other, ..)| other == child).collect()
}

/// The tree of both sources.
fn expected() -> Vec<TreeRow> {
    let [usa, kentucky, region] = path();
    let (long_wall, other_wall) = (openbeta_area(&crag(1)), openbeta_area(&crag(2)));
    let made_up_wall = "osm/relation/102";
    let mut rows = vec![
        (usa.clone(), None, None, true),
        row(&kentucky, &usa, None),
        row(&region, &kentucky, None),
        row(&long_wall, &region, None),
        row(&other_wall, &region, None),
        // OSM has it inside "Long Wall", with the order of that crag.
        row(made_up_wall, &long_wall, None),
        row(LEFT, made_up_wall, Some(0)),
        row("osm/way/14", made_up_wall, Some(1)),
        row("osm/way/15", made_up_wall, Some(2)),
        row("osm/relation/101", made_up_wall, None),
        row(&openbeta_climb(5), &other_wall, Some(0)),
        ("osm/node/200".to_string(), Some(region), None, false),
    ];
    rows.sort();
    rows
}

fn tree_report(matching: Option<MatchReport>) -> TreeReport {
    matching.unwrap().tree
}

// ---------- Storing ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_tree_does_not_depend_on_the_order_of_the_imports(pool: PgPool) {
    imported(&pool, &osm(1)).await;
    let report = openbeta_imported(&pool, &openbeta(1)).await;
    assert_eq!(tree(&pool).await, expected());
    let counts = TreeReport {
        areas: 6,
        climbs: 6,
        climbs_not_placed: 1,
        ..TreeReport::default()
    };
    assert_eq!(tree_report(report.matching), counts);

    // As in a new database.
    sqlx::query(
        "TRUNCATE import_run, osm_object, osm_member, openbeta_object, climbing_id, source_link,
             tree_link",
    )
    .execute(&pool)
    .await
    .unwrap();
    openbeta_imported(&pool, &openbeta(1)).await;
    let report = imported(&pool, &osm(1)).await;
    assert_eq!(tree(&pool).await, expected());
    assert_eq!(tree_report(report.matching), counts);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_second_import_gives_the_same_rows(pool: PgPool) {
    imported(&pool, &osm(1)).await;
    openbeta_imported(&pool, &openbeta(1)).await;
    let rows = async || -> Vec<String> {
        let rows = sqlx::query_scalar("SELECT t::text FROM tree_link t ORDER BY 1");
        rows.fetch_all(&pool).await.unwrap()
    };
    let before = rows().await;
    openbeta_imported(&pool, &openbeta(1)).await;
    assert_eq!(rows().await, before);
    imported(&pool, &osm(1)).await;
    assert_eq!(rows().await, before);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn without_openbeta_there_is_no_tree(pool: PgPool) {
    let report = imported(&pool, &osm(1)).await;
    assert_eq!(count(&pool, "tree_link").await, 0);
    let text = report.to_string();
    assert!(!text.to_lowercase().contains("tree"), "{text}");

    let report = openbeta_imported(&pool, &openbeta(1)).await;
    assert_eq!(tree(&pool).await, expected());
    let text = report.to_string();
    let lines = [
        "\nArea tree\n",
        "  areas: 6, of which 0 are not placed\n",
        "  climbs: 6, of which 1 are not placed\n",
        "  in several areas: 0\n",
        "  links left out because of a loop: 0\n",
    ];
    assert!(text.ends_with(&lines.concat()), "{text}");
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn openbeta_alone_has_a_tree(pool: PgPool) {
    openbeta_imported(&pool, &openbeta(1)).await;
    let [usa, kentucky, region] = path();
    let (long_wall, other_wall) = (openbeta_area(&crag(1)), openbeta_area(&crag(2)));
    let mut expected = vec![
        (usa.clone(), None, None, true),
        row(&kentucky, &usa, None),
        row(&region, &kentucky, None),
        row(&long_wall, &region, None),
        row(&other_wall, &region, None),
        row(&openbeta_climb(1), &long_wall, Some(0)),
        row(&openbeta_climb(2), &long_wall, Some(1)),
        row(&openbeta_climb(3), &long_wall, Some(2)),
        row(&openbeta_climb(4), &long_wall, None),
        row(&openbeta_climb(5), &other_wall, Some(0)),
    ];
    expected.sort();
    assert_eq!(tree(&pool).await, expected);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_that_is_gone_has_no_link(pool: PgPool) {
    imported(&pool, &osm(1)).await;
    openbeta_imported(&pool, &openbeta(1)).await;
    // This climb is only in OpenBeta.
    let only = openbeta_climb(5);
    let mut without = openbeta(2);
    without.climbs.retain(|object| object.uuid != climb(5));
    openbeta_imported(&pool, &without).await;
    assert!(rows_of(&pool, &only).await.is_empty());
    let mut rest = expected();
    rest.retain(|(child, ..)| *child != only);
    assert_eq!(tree(&pool).await, rest);

    openbeta_imported(&pool, &openbeta(3)).await;
    assert_eq!(tree(&pool).await, expected());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_lost_match_gives_two_climbs(pool: PgPool) {
    imported(&pool, &osm(1)).await;
    openbeta_imported(&pool, &openbeta(1)).await;
    let mut renamed = osm(2);
    let left = renamed.elements.get_mut(&(Way, 13)).unwrap();
    left.tags.insert("name".into(), "Another Name".into());
    let report = imported(&pool, &renamed).await;
    assert_eq!(tree_report(report.matching).climbs, 7);
    // OSM does not have the order.
    let expected = [row(LEFT, "osm/relation/102", None)];
    assert_eq!(rows_of(&pool, LEFT).await, expected);
    let other = openbeta_climb(1);
    let expected = [row(&other, &openbeta_area(&crag(1)), Some(0))];
    assert_eq!(rows_of(&pool, &other).await, expected);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_stopped_import_does_not_change_the_tree(pool: PgPool) {
    imported(&pool, &at(1, points(1, 100))).await;
    openbeta_imported(&pool, &openbeta(1)).await;
    let before = tree(&pool).await;
    // The 100 climbs, the 5 areas and the 5 climbs of OpenBeta.
    assert_eq!(before.len(), 110);

    let rest = at(2, points(31, 70));
    let outcome = import(&pool, &REGIONS[0], &rest, false).await.unwrap();
    let (report, passed) = outcome.into_report();
    assert!(!passed);
    // The report describes what the import would have done.
    assert_eq!(tree_report(report.matching).climbs, 75);
    assert_eq!(tree(&pool).await, before);

    let mut few = openbeta(2);
    few.total_climbs = 1_000;
    let outcome = openbeta_store::import(&pool, &REGIONS[0], &few, false).await;
    assert!(matches!(outcome.unwrap(), Outcome::TooManyGone(_)));
    assert_eq!(tree(&pool).await, before);
}

// ---------- The report ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn loops_and_climbs_in_several_areas_are_reported(pool: PgPool) {
    let mut answer = osm(1);
    // Two areas without a match contain each other and the same climb.
    for (id, other, name) in [(301, 302, "One\u{1b}[2J"), (302, 301, "Two")] {
        add(&mut answer, (Relation, id), "area", &[]);
        let area = answer.elements.get_mut(&(Relation, id)).unwrap();
        area.tags.insert("name".into(), name.into());
        area.members = vec![(Relation, other)];
        let details = answer.details.get_mut(&(Relation, id)).unwrap();
        details.roles = vec![String::new()];
    }
    for id in [303, 304] {
        add(&mut answer, (Relation, id), "crag", &[]);
        let area = answer.elements.get_mut(&(Relation, id)).unwrap();
        area.members = vec![(Node, 200)];
        let details = answer.details.get_mut(&(Relation, id)).unwrap();
        details.roles = vec![String::new()];
    }
    imported(&pool, &answer).await;
    let report = openbeta_imported(&pool, &openbeta(1)).await;
    let text = report.to_string();
    let report = tree_report(report.matching);
    assert_eq!((report.areas, report.areas_not_placed), (10, 3));
    assert_eq!((report.climbs, report.climbs_not_placed), (6, 0));
    let expected = [("osm/node/200".to_string(), None)];
    assert_eq!(report.in_several_areas, expected);
    let one = ("osm/relation/301".to_string(), Some("One\u{1b}[2J".into()));
    let two = ("osm/relation/302".to_string(), Some("Two".into()));
    assert_eq!(report.loops, [[two, one]]);
    assert!(text.contains("osm/node/200 (no name)"), "{text}");
    let line = r#"osm/relation/302 "Two" in osm/relation/301 "One\u{1b}[2J""#;
    assert!(text.contains(line), "{text}");
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_table_names_its_license(pool: PgPool) {
    let comment: Option<String> =
        sqlx::query_scalar("SELECT obj_description('tree_link'::regclass, 'pg_class')")
            .fetch_one(&pool)
            .await
            .unwrap();
    let comment = comment.unwrap_or_default();
    assert!(comment.contains("© OpenStreetMap contributors, ODbL 1.0"));
    assert!(comment.contains("OpenBeta"));
}
