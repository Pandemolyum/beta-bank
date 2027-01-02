//! Makes answers, imports them, and reads the database.

// Each test file uses only a part of this module.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use beta_core::osm_join::{OsmElement, OsmId};
use beta_core::source::OsmKind::{Node, Way};
use beta_ingest::commons::{self, CommonsAnswer};
use beta_ingest::commons_store;
use beta_ingest::map::MapInfo;
use beta_ingest::openbeta::{self, OpenBetaAnswer};
use beta_ingest::openbeta_store;
use beta_ingest::overpass::{Answer, Details, read};
use beta_ingest::region::{MapBox, REGIONS, Region};
use beta_ingest::report::{OpenBetaReport, Report};
use beta_ingest::store::{Outcome, import};
use serde_json::Value;
use sqlx::PgPool;

pub const TABLES: [&str; 11] = [
    "import_run",
    "osm_object",
    "osm_member",
    "openbeta_object",
    "climbing_id",
    "source_link",
    "tree_link",
    "photo_link",
    "commons_photo",
    "photo_copy",
    "map_file",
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
    openbeta_in(&REGIONS[0], day, answer)
}

pub fn openbeta_in(region: &Region, day: u32, answer: &str) -> OpenBetaAnswer {
    openbeta::read(&openbeta::wrap(seconds(day), answer), region).unwrap()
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

// ---------- Answers for the second region ----------

/// `import.json` with other numbers, and moved into the box of the second region. The
/// number of an object is this much higher than in the file.
pub const SECOND: u64 = 1_000_000;

pub fn second(day: u32) -> Answer {
    let first = file();
    let mut answer = at(day, empty());
    let moved = |(kind, id): OsmId| (kind, id + SECOND);
    for (id, mut element) in first.elements {
        element.id += SECOND;
        element.latitude += 6.2;
        element.longitude += 10.64;
        element.nodes.iter_mut().for_each(|node| *node += SECOND);
        element.members = element.members.into_iter().map(moved).collect();
        answer.elements.insert(moved(id), element);
    }
    let details = first.details.into_iter();
    answer.details = details.map(|(id, value)| (moved(id), value)).collect();
    answer
}

/// `openbeta.json` with other UUIDs, moved in the same way, and below Vermont and Central
/// Vermont.
pub fn second_openbeta(day: u32) -> OpenBetaAnswer {
    let [_, kentucky, first] = REGIONS[0].openbeta_path else {
        panic!("another path");
    };
    let [_, vermont, central, second] = REGIONS[1].openbeta_path else {
        panic!("another path");
    };
    let text = OPENBETA_FILE
        .replace("-4000-8000-", "-4000-a000-")
        .replace(first, second)
        .replace(kentucky, central);
    let mut answer: Value = serde_json::from_str(&text).unwrap();
    add_ancestor(&mut answer, central, vermont);
    let mut above = answer["data"]["above1"].clone();
    answer["data"]["above2"] = above.clone();
    above["uuid"] = Value::from(*vermont);
    above["ancestors"].as_array_mut().unwrap().pop();
    answer["data"]["above1"] = above;
    let mut answer = openbeta_in(&REGIONS[1], day, &answer.to_string());
    for object in answer.areas.iter_mut().chain(&mut answer.climbs) {
        object.latitude = object.latitude.map(|latitude| latitude + 6.2);
        object.longitude = object.longitude.map(|longitude| longitude + 10.64);
    }
    answer
}

/// Puts `new` before `area` in each list of ancestors.
fn add_ancestor(value: &mut Value, area: &str, new: &str) {
    match value {
        Value::Array(entries) => {
            if let Some(index) = entries.iter().position(|entry| entry == area) {
                entries.insert(index, Value::from(new));
            }
            entries.iter_mut().for_each(|v| add_ancestor(v, area, new));
        }
        Value::Object(fields) => fields.values_mut().for_each(|v| add_ancestor(v, area, new)),
        _ => {}
    }
}

// ---------- The database ----------

pub async fn openbeta_imported(pool: &PgPool, answer: &OpenBetaAnswer) -> OpenBetaReport {
    openbeta_imported_in(pool, &REGIONS[0], answer).await
}

pub async fn openbeta_imported_in(
    pool: &PgPool,
    region: &Region,
    answer: &OpenBetaAnswer,
) -> OpenBetaReport {
    let outcome = openbeta_store::import(pool, region, answer, false).await;
    match outcome.unwrap() {
        Outcome::Imported(report) => report,
        Outcome::TooManyGone(report) => panic!("stopped:\n{report}"),
    }
}

pub async fn imported(pool: &PgPool, answer: &Answer) -> Report {
    imported_in(pool, &REGIONS[0], answer).await
}

pub async fn imported_in(pool: &PgPool, region: &Region, answer: &Answer) -> Report {
    match import(pool, region, answer, false).await.unwrap() {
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

// ---------- Photos of Falls of Lana ----------

/// Real answers from OSM and Commons.
pub const LANA_CLIMBS: &str = include_str!("../../../../fixtures/osm/falls-of-lana.json");
pub const LANA_PHOTOS: &str = include_str!("../../../../fixtures/commons/falls-of-lana.json");

/// Imports the photos after `edit`. The climbs must be there.
pub async fn import_lana_photos(pool: &PgPool, edit: impl Fn(&mut CommonsAnswer)) {
    let mut answer = commons::read(LANA_PHOTOS).unwrap();
    edit(&mut answer);
    commons_store::import(pool, &REGIONS[1], &answer)
        .await
        .unwrap();
}

/// As if somebody uploaded a new version after the saved answer.
pub fn replace_photo(answer: &mut CommonsAnswer, file: &str) {
    let mut photos = answer.photos.iter_mut();
    let photo = photos.find(|photo| photo.file == file).unwrap();
    photo.photo.timestamp = "2026-12-28T00:00:00Z".to_string();
}

// ---------- A map file ----------

/// A real cut around "Made-up Wall".
pub const MAP_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/map/made-up-wall.pmtiles"
);

/// What belongs to [`MAP_FILE`]. The command could not import it, because its zooms start
/// at 12.
pub fn map_info() -> MapInfo {
    MapInfo {
        area: MapBox {
            south: 37.6903,
            west: -83.7103,
            north: 37.7103,
            east: -83.6903,
        },
        data_time: "2027-01-01T04:00:00Z".to_string(),
        build: "20270101.pmtiles".to_string(),
    }
}

// ---------- Folders ----------

/// The names of the files, sorted.
pub fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A folder for one test, which does not exist yet.
pub fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    folder
}
