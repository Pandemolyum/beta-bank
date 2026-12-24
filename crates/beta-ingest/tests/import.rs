//! Tests with a database. Run them with `npm run test:db`.
//!
//! `import.json` is made up. It has a relation with two pitches, two lines that
//! share a top, a line with a bottom point, and a crag that contains them.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::osm_join::{OsmElement, OsmId};
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_ingest::overpass::{Answer, Details, REGIONS, read};
use beta_ingest::report::{Joins, Report, Unreadable};
use beta_ingest::store::{Outcome, import, write};
use sqlx::PgPool;

const TABLES: [&str; 5] = [
    "import_run",
    "osm_object",
    "osm_member",
    "climbing_id",
    "source_link",
];

const FILE: &str = include_str!("import.json");

/// `(source, id)` and `is_main`.
type Links = BTreeMap<(String, String), bool>;

// ---------- Answers ----------

fn file() -> Answer {
    read(FILE).unwrap()
}

/// `day` is in January 2026. The file is from day 10.
fn at(day: u32, mut answer: Answer) -> Answer {
    answer.data_time = time(day);
    answer
}

fn time(day: u32) -> String {
    format!("2026-01-{day:02}T00:00:00Z")
}

fn empty() -> Answer {
    let mut answer = file();
    answer.elements.clear();
    answer.details.clear();
    answer
}

fn add(answer: &mut Answer, id: OsmId, climbing: &str, nodes: &[u64]) {
    let element = OsmElement {
        kind: id.0,
        id: id.1,
        version: 1,
        latitude: 37.6,
        longitude: -83.6,
        tags: BTreeMap::from([("climbing".to_string(), climbing.to_string())]),
        nodes: nodes.to_vec(),
        members: Vec::new(),
    };
    let details = Details {
        edited_at: time(1),
        roles: Vec::new(),
    };
    answer.elements.insert(id, element);
    answer.details.insert(id, details);
}

/// Climbs that are single points, with the IDs from `first` on.
fn points(first: u64, count: u64) -> Answer {
    let mut answer = empty();
    for id in first..first + count {
        add(&mut answer, (Node, id), "route_bottom", &[]);
    }
    answer
}

fn lines(lines: &[(u64, &[u64])], points: &[u64]) -> Answer {
    let mut answer = empty();
    for (id, nodes) in lines {
        add(&mut answer, (Way, *id), "route", nodes);
    }
    for id in points {
        add(&mut answer, (Node, *id), "route_bottom", &[]);
    }
    answer
}

// ---------- The database ----------

async fn imported(pool: &PgPool, answer: &Answer) -> Report {
    match import(pool, &REGIONS[0], answer, false).await.unwrap() {
        Outcome::Imported(report) => report,
        Outcome::TooManyGone(report) => panic!("stopped:\n{report}"),
    }
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    let query = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Every row of every table as text.
async fn dump(pool: &PgPool) -> Vec<String> {
    let mut rows = Vec::new();
    for table in TABLES {
        let query = format!("SELECT t::text FROM {table} t ORDER BY 1");
        let table_rows: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .fetch_all(pool)
            .await
            .unwrap();
        rows.extend(table_rows.into_iter().map(|row| format!("{table} {row}")));
    }
    rows
}

async fn links(pool: &PgPool) -> Links {
    let rows: Vec<(String, String, bool)> =
        sqlx::query_as("SELECT source, id::text, is_main FROM source_link")
            .fetch_all(pool)
            .await
            .unwrap();
    let rows = rows.into_iter();
    rows.map(|(source, id, is_main)| ((source, id), is_main))
        .collect()
}

/// The ID whose main object this is.
fn main_id(links: &Links, source: &str) -> String {
    let mut mains = links.iter().filter(|(_, is_main)| **is_main);
    let ((_, id), _) = mains.find(|((s, _), _)| s == source).unwrap();
    id.clone()
}

async fn missing_since(pool: &PgPool, id: i64) -> Option<String> {
    sqlx::query_scalar(
        "SELECT to_char(missing_since AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM osm_object WHERE osm_id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap()
}

// ---------- Storing ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_migration_creates_empty_tables(pool: PgPool) {
    for table in TABLES {
        assert_eq!(count(&pool, table).await, 0, "{table}");
    }
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_tables_with_osm_data_name_their_license(pool: PgPool) {
    for table in ["osm_object", "osm_member"] {
        let comment: Option<String> =
            sqlx::query_scalar("SELECT obj_description($1::text::regclass, 'pg_class')")
                .bind(table)
                .fetch_one(&pool)
                .await
                .unwrap();
        let comment = comment.unwrap_or_default();
        assert!(comment.contains("© OpenStreetMap contributors"), "{table}");
        assert!(comment.contains("ODbL 1.0"), "{table}");
    }
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_second_import_changes_nothing(pool: PgPool) {
    let first = imported(&pool, &file()).await;
    assert_eq!((first.read, first.new, first.known), (9, 9, 0));
    assert_eq!((first.climbs, first.areas, first.ids_new), (4, 1, 5));
    let joins = Joins {
        pitches: 1,
        points_on_lines: 1,
        tops: 2,
        areas_in_relations: 0,
        nearby_areas: 0,
    };
    assert_eq!(first.joins, joins);
    assert!(first.climbs_without_area.is_empty());
    // "zero" is the length of a pitch, and "many" are the bolts of an anchor that both climbs
    // with the top have.
    let unreadable = Unreadable {
        lengths: 1,
        bolts: 2,
        ..Unreadable::default()
    };
    assert_eq!(first.unreadable, unreadable);
    assert_eq!(count(&pool, "osm_object").await, 9);
    assert_eq!(count(&pool, "osm_member").await, 6);
    let before = links(&pool).await;
    // 5 main objects, 2 pitches, 1 point, and the top twice.
    assert_eq!(before.len(), 10);

    let second = imported(&pool, &file()).await;
    assert_eq!((second.read, second.new, second.changed), (9, 0, 0));
    assert_eq!((second.known, second.newly_gone, second.back), (9, 0, 0));
    assert_eq!((second.ids_kept, second.ids_new), (5, 0));
    assert_eq!(links(&pool).await, before);
    assert_eq!(count(&pool, "climbing_id").await, 5);
    assert_eq!(count(&pool, "osm_member").await, 6);
    assert_eq!(count(&pool, "import_run").await, 2);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn objects_are_stored_as_osm_has_them(pool: PgPool) {
    imported(&pool, &file()).await;
    let row: (i32, String, String, f64, f64, Vec<i64>) = sqlx::query_as(
        "SELECT version, tags->>'name', (edited_at AT TIME ZONE 'UTC')::text,
                ST_X(place), ST_Y(place), node_ids
         FROM osm_object WHERE kind = 'way' AND osm_id = 15",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let edited_at = "2026-01-02 03:04:05".to_string();
    let name = "With a Point".to_string();
    assert_eq!(row, (1, name, edited_at, -83.7001, 37.7002, vec![1, 33]));

    let members: Vec<(i32, String, i64, String)> = sqlx::query_as(
        "SELECT position, kind, osm_id, role FROM osm_member
         WHERE relation_id = 101 ORDER BY position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let way = || "way".to_string();
    let expected = [
        (0, way(), 12, "second".to_string()),
        (1, way(), 11, String::new()),
    ];
    assert_eq!(members, expected);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_edited_object_keeps_its_id(pool: PgPool) {
    imported(&pool, &file()).await;
    let before = links(&pool).await;
    let mut edited = at(11, file());
    let left = edited.elements.get_mut(&(Way, 13)).unwrap();
    left.version = 2;
    left.tags.insert("name".into(), "New Name".into());
    let crag = edited.elements.get_mut(&(Relation, 102)).unwrap();
    crag.members.pop();
    let report = imported(&pool, &edited).await;
    assert_eq!((report.changed, report.new, report.ids_kept), (1, 0, 5));
    assert_eq!(report.climbs_without_area[0].object, (Way, 15));
    assert_eq!(links(&pool).await, before);
    assert_eq!(count(&pool, "osm_member").await, 5);

    let row: (String, i32, bool) = sqlx::query_as(
        "SELECT tags->>'name', version, synced_at = '2026-01-11T00:00:00Z'
         FROM osm_object WHERE osm_id = 13",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row, ("New Name".to_string(), 2, true));
    // Also an object that did not change was synced.
    let synced: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM osm_object WHERE synced_at = '2026-01-11T00:00:00Z'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(synced, 9);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_missing_object_is_marked_and_can_return(pool: PgPool) {
    let named = |day, first, name: &str| {
        let mut answer = at(day, points(1, 2));
        add(&mut answer, (Node, first), "route_bottom", &[]);
        let tags = &mut answer.elements.get_mut(&(Node, first)).unwrap().tags;
        tags.insert("name".into(), name.into());
        answer
    };
    imported(&pool, &named(1, 3, "Gone Soon")).await;
    let before = links(&pool).await;

    // Another climb with the same name appears.
    let report = imported(&pool, &named(2, 4, "gone soon!")).await;
    assert_eq!((report.newly_gone, report.new), (1, 1));
    let missing = &report.newly_missing_climbs[0];
    assert_eq!(missing.id, main_id(&before, "osm/node/3"));
    assert_eq!(missing.main.name.as_deref(), Some("Gone Soon"));
    assert_eq!(missing.new_with_same_name, [(Node, 4)]);
    assert_eq!(missing_since(&pool, 3).await, Some(time(2)));

    let report = imported(&pool, &named(3, 4, "gone soon!")).await;
    assert_eq!((report.newly_gone, report.known), (0, 3));
    assert!(report.newly_missing_climbs.is_empty());
    assert_eq!(missing_since(&pool, 3).await, Some(time(2)));

    let mut back = named(4, 3, "Gone Soon");
    add(&mut back, (Node, 4), "route_bottom", &[]);
    let report = imported(&pool, &back).await;
    assert_eq!((report.back, report.new, report.ids_new), (1, 0, 0));
    assert_eq!(missing_since(&pool, 3).await, None);
    let after = links(&pool).await;
    assert!(before.iter().all(|link| after.contains_key(link.0)));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn ids_follow_the_main_object(pool: PgPool) {
    // A line replaces a point.
    imported(&pool, &at(1, lines(&[], &[1, 5]))).await;
    let before = links(&pool).await;
    let id = main_id(&before, "osm/node/1");
    let report = imported(&pool, &at(2, lines(&[(1, &[1, 2])], &[1, 5]))).await;
    assert_eq!((report.ids_taken_over, report.ids_kept), (1, 1));
    let drawn = links(&pool).await;
    assert_eq!(main_id(&drawn, "osm/way/1"), id);
    assert!(!drawn[&("osm/node/1".to_string(), id.clone())]);

    // Two climbs are connected: the other ID leads to the line.
    let other = main_id(&before, "osm/node/5");
    let report = imported(&pool, &at(3, lines(&[(1, &[1, 2, 5])], &[1, 5]))).await;
    assert_eq!(report.climbs, 1);
    assert_eq!(report.ids_leading_elsewhere, std::slice::from_ref(&other));
    let connected = links(&pool).await;
    assert_eq!(main_id(&connected, "osm/way/1"), id);
    assert!(connected[&("osm/node/5".to_string(), other)]);
    assert!(!connected[&("osm/node/5".to_string(), id)]);

    // And separated again.
    imported(&pool, &at(4, lines(&[(1, &[1, 2])], &[1, 5]))).await;
    assert_eq!(links(&pool).await, drawn);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn links_of_other_sources_stay(pool: PgPool) {
    imported(&pool, &file()).await;
    sqlx::query(
        "INSERT INTO source_link (source, id, is_main)
         SELECT 'openbeta/climb/a-b', id, false FROM source_link WHERE source = 'osm/way/13'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = links(&pool).await;
    imported(&pool, &at(11, file())).await;
    assert_eq!(links(&pool).await, before);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_import_without_a_commit_changes_nothing(pool: PgPool) {
    imported(&pool, &file()).await;
    let before = dump(&pool).await;
    let mut tx = pool.begin().await.unwrap();
    let report = write(&mut tx, &REGIONS[0], &at(11, points(1000, 3)))
        .await
        .unwrap();
    assert_eq!((report.new, report.newly_gone), (3, 9));
    drop(tx);
    assert_eq!(dump(&pool).await, before);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn mapper_data_is_not_stored(pool: PgPool) {
    imported(&pool, &file()).await;
    let rows = dump(&pool).await.join("\n");
    for text in ["MapperName", "123456789", "987654321"] {
        assert!(FILE.contains(text), "{text} is not in the file");
        assert!(!rows.contains(text), "{text} is stored");
    }
}

// ---------- Stopping ----------

/// No database: such an answer never reaches it, because `import` needs an
/// [`Answer`], and `read` gives none.
#[test]
fn a_bad_answer_is_not_read() {
    let error = |text: &str| read(text).unwrap_err().to_string();
    let with_remark = FILE.replacen('{', "{\"remark\": \"runtime error: \\u001b[2J\",", 1);
    let message = error(&with_remark);
    assert!(message.contains("runtime error"), "{message}");
    assert!(!message.contains('\u{1b}'));

    let without_time = FILE.replace("timestamp_osm_base", "something_else");
    assert!(error(&without_time).contains("how old"));
    assert!(error(&FILE.replace("osm3s", "other")).contains("how old"));
    assert!(error(&FILE[..FILE.len() / 2]).contains("JSON"));
    let header = r#"{"osm3s": {"timestamp_osm_base": "2026-01-10T00:00:00Z"}"#;
    for no_objects in [
        format!("{header}}}"),
        format!("{header}, \"elements\": []}}"),
    ] {
        assert!(error(&no_objects).contains("no objects"));
    }
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn older_data_stops(pool: PgPool) {
    imported(&pool, &file()).await;
    let before = dump(&pool).await;
    let error = import(&pool, &REGIONS[0], &at(9, file()), true).await;
    assert!(error.unwrap_err().to_string().contains("the last import"));
    assert_eq!(dump(&pool).await, before);
    imported(&pool, &at(10, file())).await;
}

/// Imports `total` objects, and then all but `gone`. Returns if it passed.
async fn passes(pool: &PgPool, total: u64, gone: u64) -> bool {
    sqlx::query("TRUNCATE import_run, osm_object, osm_member, climbing_id, source_link")
        .execute(pool)
        .await
        .unwrap();
    imported(pool, &at(1, points(1, total))).await;
    let before = dump(pool).await;
    let rest = at(2, points(gone + 1, total - gone));
    let (report, passed) = match import(pool, &REGIONS[0], &rest, false).await.unwrap() {
        Outcome::Imported(report) => (report, true),
        Outcome::TooManyGone(report) => (report, false),
    };
    assert_eq!(report.newly_gone, gone as usize);
    assert_eq!(report.newly_missing_climbs.len(), gone as usize);
    assert_eq!(report.ids_kept, (total - gone) as usize);
    assert_eq!(report.too_many_gone, !passed);
    assert_eq!(dump(pool).await == before, !passed);
    passed
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn too_many_missing_objects_stop(pool: PgPool) {
    assert!(passes(&pool, 100, 20).await);
    assert!(passes(&pool, 200, 20).await);
    assert!(!passes(&pool, 200, 21).await);
    assert!(passes(&pool, 220, 22).await);
    assert!(!passes(&pool, 220, 23).await);

    // Accepted once, the next import passes without the option.
    let rest = at(2, points(24, 197));
    let outcome = import(&pool, &REGIONS[0], &rest, true).await.unwrap();
    assert!(matches!(outcome, Outcome::Imported(_)));
    let report = imported(&pool, &rest).await;
    assert_eq!((report.known, report.newly_gone), (197, 0));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_object_without_a_position_is_skipped(pool: PgPool) {
    let without = |text: &str| {
        let position = r#""lat": 37.7001, "lon": -83.7001, "#;
        assert!(text.contains(position));
        read(&text.replacen(position, "", 1)).unwrap()
    };
    let report = imported(&pool, &without(FILE)).await;
    assert_eq!(report.without_position, [(Node, 1)]);
    assert_eq!((report.read, report.new), (9, 8));
    assert_eq!(count(&pool, "osm_object").await, 8);

    imported(&pool, &file()).await;
    let before = links(&pool).await;
    let report = imported(&pool, &without(FILE)).await;
    assert_eq!(report.newly_gone, 0);
    assert_eq!(missing_since(&pool, 1).await, None);
    assert_eq!(links(&pool).await, before);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_report_escapes_control_characters(pool: PgPool) {
    let mut answer = points(1, 1);
    let tags = &mut answer.elements.get_mut(&(Node, 1)).unwrap().tags;
    tags.insert("name".into(), "Été \u{1b}[2J\n\u{85}".into());
    let text = imported(&pool, &answer).await.to_string();
    assert!(text.contains(r"Été \u{1b}[2J\n\u{85}"), "{text}");
    let controls: BTreeSet<char> = text.chars().filter(|c| c.is_control()).collect();
    assert_eq!(controls, BTreeSet::from(['\n']));
}
