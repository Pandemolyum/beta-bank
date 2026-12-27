//! Tests with two regions in one database. Run them with `npm run test:db`.
//!
//! The answers of the second region are made from those of the first one.

mod common;

use std::collections::BTreeSet;

use beta_core::source::OsmKind::Way;
use beta_ingest::region::REGIONS;
use common::{
    OPENBETA_FILE, SECOND, TreeRow, at, count, file, imported, imported_in, openbeta_area,
    openbeta_at, openbeta_imported, openbeta_imported_in, second, second_openbeta, tree,
};
use sqlx::PgPool;

/// Both sources for both regions, with data of the same time.
async fn both(pool: &PgPool) {
    imported(pool, &at(1, file())).await;
    openbeta_imported(pool, &openbeta_at(1, OPENBETA_FILE)).await;
    imported_in(pool, &REGIONS[1], &second(1)).await;
    openbeta_imported_in(pool, &REGIONS[1], &second_openbeta(1)).await;
}

/// All rows of a region in both tables, as text.
async fn rows_of(pool: &PgPool, region: usize) -> Vec<String> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT 'tree ' || t::text FROM tree_link t WHERE region = $1
         UNION ALL SELECT 'osm ' || o::text FROM osm_object o WHERE region = $1 ORDER BY 1",
    )
    .bind(REGIONS[region].name)
    .fetch_all(pool)
    .await
    .unwrap();
    assert!(!rows.is_empty());
    rows
}

/// Everything below an area, and the area itself.
fn below(rows: &[TreeRow], area: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::from([area.to_string()]);
    loop {
        let children = rows.iter().filter(|(_, parent, ..)| {
            let parent = parent.as_ref();
            parent.is_some_and(|parent| found.contains(parent))
        });
        let children: Vec<String> = children.map(|(child, ..)| child.clone()).collect();
        let before = found.len();
        found.extend(children);
        if found.len() == before {
            return found;
        }
    }
}

fn link(child: &str, parent: &str) -> TreeRow {
    (
        openbeta_area(child),
        Some(openbeta_area(parent)),
        None,
        true,
    )
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_import_does_not_change_the_other_region(pool: PgPool) {
    both(&pool).await;
    let [first, second] = [rows_of(&pool, 0).await, rows_of(&pool, 1).await];
    assert_eq!(first.len(), second.len());
    let tree_before = tree(&pool).await;

    let report = imported(&pool, &at(1, file())).await;
    assert_eq!((report.known, report.newly_gone), (9, 0));
    let matching = report.matching.unwrap();
    // Only the objects of its own region are matched.
    assert_eq!((matching.climbs.matched, matching.climbs.only_osm), (4, 0));
    openbeta_imported(&pool, &openbeta_at(1, OPENBETA_FILE)).await;
    assert_eq!(rows_of(&pool, 1).await, second);
    assert_eq!(tree(&pool).await, tree_before);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn only_objects_of_the_imported_region_can_be_gone(pool: PgPool) {
    both(&pool).await;
    let first = rows_of(&pool, 0).await;
    let mut answer = second(1);
    let way = (Way, 13 + SECOND);
    answer.elements.remove(&way).unwrap();
    answer.details.remove(&way).unwrap();
    let report = imported_in(&pool, &REGIONS[1], &answer).await;
    assert_eq!((report.known, report.newly_gone), (9, 1));
    let gone: Vec<i64> =
        sqlx::query_scalar("SELECT osm_id FROM osm_object WHERE missing_since IS NOT NULL")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(gone, [1_000_013]);
    assert_eq!(rows_of(&pool, 0).await, first);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn areas_above_both_regions_are_shared(pool: PgPool) {
    both(&pool).await;
    let rows = tree(&pool).await;
    let usa = openbeta_area(REGIONS[0].openbeta_path[0]);
    let tops: Vec<&TreeRow> = rows.iter().filter(|row| row.1.is_none()).collect();
    assert_eq!(tops, [&(usa.clone(), None, None, true)]);
    // USA is counted once: every area and climb of both regions is below it.
    let all = below(&rows, &usa);
    assert_eq!(all.len(), rows.len());
    for source in ["osm/way/13", "osm/way/1000013"] {
        assert!(all.contains(source), "{source}");
    }
    let shared: i64 = sqlx::query_scalar("SELECT count(*) FROM tree_link WHERE region IS NULL")
        .fetch_one(&pool)
        .await
        .unwrap();
    // USA, Kentucky, Vermont and Central Vermont.
    assert_eq!(shared, 4);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_area_above_a_region_can_move(pool: PgPool) {
    both(&pool).await;
    let first = rows_of(&pool, 0).await;
    let [usa, vermont, central, _] = REGIONS[1].openbeta_path else {
        panic!("another path");
    };
    let old = link(central, vermont);
    assert!(tree(&pool).await.contains(&old));

    let mut answer = second_openbeta(2);
    let area = answer.above.iter_mut().find(|area| area.uuid == *central);
    area.unwrap().parent = Some(usa.to_string());
    openbeta_imported_in(&pool, &REGIONS[1], &answer).await;
    let rows = tree(&pool).await;
    assert!(!rows.contains(&old));
    assert!(rows.contains(&link(central, usa)));
    assert!(rows.contains(&link(REGIONS[0].openbeta_path[1], usa)));
    assert_eq!(rows_of(&pool, 0).await, first);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_region_can_have_a_tree_without_the_other(pool: PgPool) {
    imported(&pool, &at(1, file())).await;
    assert_eq!(count(&pool, "tree_link").await, 0);
    imported_in(&pool, &REGIONS[1], &second(1)).await;
    openbeta_imported_in(&pool, &REGIONS[1], &second_openbeta(1)).await;
    let rows = tree(&pool).await;
    assert!(rows.iter().any(|(child, ..)| child == "osm/way/1000013"));
    assert!(!rows.iter().any(|(child, ..)| child == "osm/way/13"));
    let regions: Vec<Option<String>> =
        sqlx::query_scalar("SELECT DISTINCT region FROM tree_link ORDER BY 1")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(regions, [Some("falls-of-lana".to_string()), None]);
}

#[sqlx::test(migrations = false)]
#[ignore = "needs a database"]
async fn the_migration_gives_everything_to_the_first_region(pool: PgPool) {
    let migrator = sqlx::migrate!();
    migrator.run_to(4, &pool).await.unwrap();
    let [usa, kentucky, region] = REGIONS[0].openbeta_path else {
        panic!("another path");
    };
    sqlx::raw_sql(
        "INSERT INTO osm_object
             (kind, osm_id, version, edited_at, tags, place, node_ids, synced_at)
         VALUES ('node', 1, 1, now(), '{}', ST_SetSRID(ST_MakePoint(-83.7, 37.7), 4326), '{}', now())",
    )
    .execute(&pool)
    .await
    .unwrap();
    // The area above the region first. Only that of the region has a region.
    let mut parent: Option<String> = None;
    for (uuid, of) in [
        (usa, None),
        (kentucky, None),
        (region, Some(REGIONS[0].name)),
    ] {
        sqlx::query(
            "INSERT INTO openbeta_object (kind, uuid, region, fields, synced_at)
             VALUES ('area', $1::text::uuid, $2, '{}', now())",
        )
        .bind(uuid)
        .bind(of)
        .execute(&pool)
        .await
        .unwrap();
        parent = Some(add_link(&pool, &openbeta_area(uuid), "area", parent).await);
    }
    add_link(&pool, "osm/node/1", "route", parent).await;
    migrator.run(&pool).await.unwrap();

    let regions: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT l.source, t.region FROM tree_link t JOIN source_link l ON l.id = t.child",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let first = Some(REGIONS[0].name.to_string());
    let expected = BTreeSet::from([
        (openbeta_area(usa), None),
        (openbeta_area(kentucky), None),
        (openbeta_area(region), first.clone()),
        ("osm/node/1".to_string(), first.clone()),
    ]);
    assert_eq!(BTreeSet::from_iter(regions), expected);
    let region: Option<String> = sqlx::query_scalar("SELECT region FROM osm_object")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(region, first);
}

/// Adds an ID with a main object and a tree link, and returns it.
async fn add_link(pool: &PgPool, source: &str, what: &str, parent: Option<String>) -> String {
    sqlx::query_scalar(
        "WITH new AS (
             INSERT INTO climbing_id (what) VALUES ($1) RETURNING id
         ), main AS (
             INSERT INTO source_link (source, id, is_main) SELECT $2, id, true FROM new
         )
         INSERT INTO tree_link (child, parent, is_placed)
         SELECT id, $3::text::uuid, true FROM new RETURNING child::text",
    )
    .bind(what)
    .bind(source)
    .bind(parent)
    .fetch_one(pool)
    .await
    .unwrap()
}
