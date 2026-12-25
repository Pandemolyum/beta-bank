//! Makes answers, imports them, and reads the database.

// Each test file uses only a part of this module.
#![allow(dead_code)]

use std::collections::BTreeMap;

use beta_core::osm_join::{OsmElement, OsmId};
use beta_core::source::OsmKind::{Node, Way};
use beta_ingest::openbeta::{self, OpenBetaAnswer};
use beta_ingest::openbeta_store;
use beta_ingest::overpass::{Answer, Details, read};
use beta_ingest::region::REGIONS;
use beta_ingest::report::{OpenBetaReport, Report};
use beta_ingest::store::{Outcome, import};
use sqlx::PgPool;

pub const TABLES: [&str; 7] = [
    "import_run",
    "osm_object",
    "osm_member",
    "openbeta_object",
    "climbing_id",
    "source_link",
    "tree_link",
];

pub const FILE: &str = include_str!("../import.json");

/// Made up. A region with two crags. The first has a climb for each climb of
/// `import.json` that has a name, and the second a climb that OSM does not have.
pub const OPENBETA_FILE: &str = include_str!("../openbeta.json");

/// `(source, id)` and `is_main`.
pub type Links = BTreeMap<(String, String), bool>;

// ---------- Answers ----------

pub fn file() -> Answer {
    read(FILE).unwrap()
}

/// `day` is in January 2026. The file is from day 10.
pub fn at(day: u32, mut answer: Answer) -> Answer {
    answer.data_time = time(day);
    answer
}

pub fn time(day: u32) -> String {
    format!("2026-01-{day:02}T00:00:00Z")
}

pub fn empty() -> Answer {
    let mut answer = file();
    answer.elements.clear();
    answer.details.clear();
    answer
}

pub fn add(answer: &mut Answer, id: OsmId, climbing: &str, nodes: &[u64]) {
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

/// Adds a member without a role to a relation. Both must be in the answer.
pub fn add_member(answer: &mut Answer, relation: OsmId, member: OsmId) {
    let element = answer.elements.get_mut(&relation).unwrap();
    element.members.push(member);
    let details = answer.details.get_mut(&relation).unwrap();
    details.roles.push(String::new());
}

/// Climbs that are single points, with the IDs from `first` on.
pub fn points(first: u64, count: u64) -> Answer {
    let mut answer = empty();
    for id in first..first + count {
        add(&mut answer, (Node, id), "route_bottom", &[]);
    }
    answer
}

pub fn lines(lines: &[(u64, &[u64])], points: &[u64]) -> Answer {
    let mut answer = empty();
    for (id, nodes) in lines {
        add(&mut answer, (Way, *id), "route", nodes);
    }
    for id in points {
        add(&mut answer, (Node, *id), "route_bottom", &[]);
    }
    answer
}

// ---------- Answers from OpenBeta ----------

/// 2026-01-01.
const FIRST_DAY: u64 = 1_767_225_600;

pub fn openbeta_file() -> OpenBetaAnswer {
    openbeta_at(10, OPENBETA_FILE)
}

/// `day` is in January 2026.
pub fn openbeta_at(day: u32, answer: &str) -> OpenBetaAnswer {
    openbeta::read(&openbeta::wrap(seconds(day), answer), &REGIONS[0]).unwrap()
}

pub fn seconds(day: u32) -> u64 {
    FIRST_DAY + u64::from(day - 1) * 24 * 60 * 60
}

/// The UUID of a crag in `openbeta.json`: 1 is "Long Wall", 2 is "Other Wall".
pub fn crag(number: u32) -> String {
    format!("00000000-0000-4000-8000-0000000000a{number}")
}

/// The UUID of a climb in `openbeta.json`: 1 to 4 are in crag 1, and 5 in crag 2.
pub fn climb(number: u32) -> String {
    format!("00000000-0000-4000-8000-0000000000c{number}")
}

/// The source text of an area.
pub fn openbeta_area(uuid: &str) -> String {
    format!("openbeta/area/{uuid}")
}

/// The source texts of USA, Kentucky and the region.
pub fn region_path() -> [String; 3] {
    let path = REGIONS[0].openbeta_path;
    [path[0], path[1], path[2]].map(openbeta_area)
}

// ---------- The database ----------

pub async fn openbeta_imported(pool: &PgPool, answer: &OpenBetaAnswer) -> OpenBetaReport {
    let outcome = openbeta_store::import(pool, &REGIONS[0], answer, false).await;
    match outcome.unwrap() {
        Outcome::Imported(report) => report,
        Outcome::TooManyGone(report) => panic!("stopped:\n{report}"),
    }
}

pub async fn imported(pool: &PgPool, answer: &Answer) -> Report {
    match import(pool, &REGIONS[0], answer, false).await.unwrap() {
        Outcome::Imported(report) => report,
        Outcome::TooManyGone(report) => panic!("stopped:\n{report}"),
    }
}

pub async fn count(pool: &PgPool, table: &str) -> i64 {
    let query = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Every row of every table as text.
pub async fn dump(pool: &PgPool) -> Vec<String> {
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

pub async fn links(pool: &PgPool) -> Links {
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
pub fn main_id(links: &Links, source: &str) -> String {
    let mut mains = links.iter().filter(|(_, is_main)| **is_main);
    let ((_, id), _) = mains.find(|((s, _), _)| s == source).unwrap();
    id.clone()
}

/// Child, parent, order along the wall, and if it is placed.
pub type TreeRow = (String, Option<String>, Option<i64>, bool);

/// The tree, with the main objects in place of the IDs, sorted.
pub async fn tree(pool: &PgPool) -> Vec<TreeRow> {
    let rows: Vec<TreeRow> = sqlx::query_as(
        "SELECT c.source, p.source, t.wall_order, t.is_placed
         FROM tree_link t
         JOIN source_link c ON c.id = t.child AND c.is_main
         LEFT JOIN source_link p ON p.id = t.parent AND p.is_main",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(rows.len() as i64, count(pool, "tree_link").await);
    let mut rows = rows;
    rows.sort();
    rows
}
