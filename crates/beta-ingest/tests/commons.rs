//! Tests of the photos. Run them with `npm run test:db`.
//!
//! The climbs and the four photos of Falls of Lana are real. The other three photos in the
//! saved answer are made up: a renamed one, one that Commons does not have, and one without
//! any field for the credit.

mod common;

use std::env;
use std::process::{Command, Output};

use beta_core::osm_join::OsmId;
use beta_core::photo::PhotoError;
use beta_core::source::OsmKind::{Node, Way};
use beta_ingest::commons::{CommonsAnswer, SavedFile, StoredPhoto, is_forbidden, read};
use beta_ingest::commons_store::{files, import};
use beta_ingest::overpass::{self, Answer};
use beta_ingest::region::{REGIONS, Region};
use beta_ingest::report::PhotoReport;
use common::{
    OPENBETA_FILE, add, at, count, dump, empty, file, imported, imported_in, openbeta_at,
    openbeta_imported,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const OSM: &str = include_str!("../../../fixtures/osm/falls-of-lana.json");
const COMMONS: &str = include_str!("../../../fixtures/commons/falls-of-lana.json");
const LANA: &Region = &REGIONS[1];

const BASE: &str = "North Overhangs base.jpg";
const BOX: &str = "The Box at Lana.jpg";
const OTTER: &str = "Otter, a.k.a. The Crack.jpg";
const SQUIRREL: &str = "Red Squirrel climbing route at Falls of Lana.jpg";

// ---------- Helpers ----------

fn climbs() -> Answer {
    overpass::read(OSM).unwrap()
}

fn answer() -> CommonsAnswer {
    read(COMMONS).unwrap()
}

/// The saved answers, after `edit` changed each of them.
fn edited(edit: impl Fn(u32, &mut Value)) -> String {
    let mut saved: SavedFile = serde_json::from_str(COMMONS).unwrap();
    for request in &mut saved.requests {
        let mut answer = serde_json::from_str(&request.answer).unwrap();
        edit(request.width, &mut answer);
        request.answer = answer.to_string();
    }
    serde_json::to_string(&saved).unwrap()
}

/// The page of a file in one answer.
fn page<'a>(answer: &'a mut Value, title: &str) -> &'a mut Value {
    let pages = answer["query"]["pages"].as_array_mut().unwrap();
    let mut pages = pages.iter_mut();
    pages.find(|page| page["title"] == title).unwrap()
}

/// `minutes` after the time of the saved answers.
async fn photos_imported(pool: &PgPool, minutes: u64, mut answer: CommonsAnswer) -> PhotoReport {
    answer.fetched_at += minutes * 60;
    import(pool, LANA, &answer).await.unwrap()
}

fn photo<'a>(answer: &'a CommonsAnswer, file: &str) -> &'a StoredPhoto {
    let mut photos = answer.photos.iter();
    photos.find(|photo| photo.file == file).unwrap()
}

/// Moves a photo of the answer to those that Commons does not have.
fn without(file: &str) -> CommonsAnswer {
    let mut answer = answer();
    answer.photos.retain(|photo| photo.file != file);
    answer.missing.push(file.to_string());
    answer
}

/// File and climb, by the name of the climb.
async fn lines(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT l.file, o.tags->>'name' FROM photo_link l
         JOIN source_link s ON s.id = l.climb AND s.is_main
         JOIN osm_object o ON s.source = 'osm/' || o.kind || '/' || o.osm_id ORDER BY 1, 2",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn is_missing(pool: &PgPool, file: &str) -> Option<bool> {
    sqlx::query_scalar("SELECT missing_since IS NOT NULL FROM commons_photo WHERE file = $1")
        .bind(file)
        .fetch_optional(pool)
        .await
        .unwrap()
}

/// Adds a climb with these tags of photos and lines.
fn add_climb(answer: &mut Answer, id: OsmId, tags: &[(&str, &str)]) {
    add(answer, id, "route_bottom", &[]);
    let element = answer.elements.get_mut(&id).unwrap();
    let tags = tags.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    element.tags.extend(tags);
}

// ---------- Which climb is on which photo ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn every_climb_with_a_line_is_on_its_photos(pool: PgPool) {
    let report = imported_in(&pool, LANA, &climbs()).await;
    assert_eq!((report.climbs, report.photos), (7, 4));
    let expected = [
        (BASE, "Fisher"),
        (BASE, "Groundhog"),
        (BASE, "Otter"),
        (BASE, "Raccoon"),
        (BASE, "Red Squirrel"),
        (BASE, "The Box"),
        (BASE, "The Box (Left)"),
        (OTTER, "Otter"),
        (SQUIRREL, "Red Squirrel"),
        (BOX, "The Box"),
        (BOX, "The Box (Left)"),
    ];
    let mut expected = expected.map(|(file, name)| (file.to_string(), name.to_string()));
    expected.sort();
    let mut found = lines(&pool).await;
    found.sort();
    assert_eq!(found, expected);
    assert_eq!(files(&pool, LANA).await.unwrap().len(), 4);
    let text = report.to_string();
    let end = "\nPhotos with lines: 4. Update their credits with:\n  \
               npm run import:commons -- falls-of-lana\n";
    assert!(text.ends_with(end), "{text}");

    // The same again, and without changes from the other region.
    let before = lines(&pool).await;
    imported(&pool, &file()).await;
    openbeta_imported(&pool, &openbeta_at(10, OPENBETA_FILE)).await;
    assert_eq!(lines(&pool).await, before);
    imported_in(&pool, LANA, &climbs()).await;
    assert_eq!(lines(&pool).await, before);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_that_loses_its_line_is_no_longer_on_the_photo(pool: PgPool) {
    imported_in(&pool, LANA, &climbs()).await;
    let mut edited = climbs();
    let fisher = edited.elements.get_mut(&(Way, 1076927497)).unwrap();
    assert_eq!(fisher.tags["name"], "Fisher");
    fisher.tags.remove("wikimedia_commons:path").unwrap();
    // One that is gone.
    edited.elements.remove(&(Way, 1076927496)).unwrap();
    edited.details.remove(&(Way, 1076927496)).unwrap();
    imported_in(&pool, LANA, &edited).await;
    let lines = lines(&pool).await;
    assert_eq!(lines.len(), 9);
    assert!(
        !lines
            .iter()
            .any(|(_, name)| name == "Fisher" || name == "Raccoon")
    );
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_line_needs_a_readable_text_and_a_photo(pool: PgPool) {
    let mut answer = empty();
    let line = "0.1,0.2|0.3,0.4";
    for (id, tags) in [
        // Two ways to write the same name.
        (
            1,
            [
                ("wikimedia_commons", "File:a_b.jpg"),
                ("wikimedia_commons:path", line),
            ],
        ),
        (
            2,
            [
                ("wikimedia_commons", "File:A b.jpg"),
                ("wikimedia_commons:path", line),
            ],
        ),
        (
            3,
            [
                ("wikimedia_commons", "File:C.jpg"),
                ("wikimedia_commons:path", "x"),
            ],
        ),
        (
            4,
            [
                ("wikimedia_commons", "Category:C"),
                ("wikimedia_commons:path", line),
            ],
        ),
        (
            5,
            [
                ("wikimedia_commons", "File:C.jpg"),
                ("wikimedia_commons:2:path", line),
            ],
        ),
    ] {
        add_climb(&mut answer, (Node, id), &tags);
    }
    let report = imported(&pool, &answer).await;
    assert_eq!(report.photos, 1);
    assert_eq!(files(&pool, &REGIONS[0]).await.unwrap(), ["A b.jpg"]);
    assert_eq!(count(&pool, "photo_link").await, 2);

    let text = imported(&pool, &at(11, file())).await.to_string();
    assert!(!text.contains("import:commons"), "{text}");
    assert_eq!(count(&pool, "photo_link").await, 0);
}

// ---------- Storing ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn photos_are_stored_with_their_sizes_and_fields(pool: PgPool) {
    imported_in(&pool, LANA, &climbs()).await;
    let report = photos_imported(&pool, 0, answer()).await;
    assert_eq!((report.read, report.new, report.back), (6, 6, 0));
    assert!(report.gone.is_empty() && report.forbidden.is_empty());
    let rows: Vec<(String, String, i32, i32, String)> = sqlx::query_as(
        "SELECT file, uploaded_at::text, width, height,
                (SELECT string_agg(width || 'x' || height, ' ' ORDER BY width)
                 FROM jsonb_to_recordset(images) AS i (width integer, height integer))
         FROM commons_photo ORDER BY file",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let real = [
        (BASE, "16:59:03", 4554, 1618, "960x341 1920x682 3840x1364"),
        (
            OTTER,
            "16:40:36",
            3024,
            4032,
            "960x1280 1920x2560 3024x4032",
        ),
        (
            SQUIRREL,
            "15:14:25",
            3072,
            4080,
            "960x1275 1920x2550 3072x4080",
        ),
        // The original is not wider than 1920, so there are only two images.
        (BOX, "17:08:23", 1647, 2980, "960x1737 1647x2980"),
    ];
    for (file, time, width, height, sizes) in real {
        let row = rows.iter().find(|row| row.0 == file).unwrap();
        assert!(row.1.contains(time), "{}", row.1);
        assert_eq!((row.2, row.3, row.4.as_str()), (width, height, sizes));
    }
    // Unchanged, with the HTML.
    let artist: String =
        sqlx::query_scalar("SELECT metadata->>'Artist' FROM commons_photo WHERE file = $1")
            .bind(BASE)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(artist.starts_with("<a href="), "{artist}");

    // The renamed file has the name that OSM uses.
    assert_eq!(is_missing(&pool, "Old Name.jpg").await, Some(false));
    assert_eq!(is_missing(&pool, "New Name.jpg").await, None);
    let runs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM import_run WHERE source = 'commons' AND region = 'falls-of-lana'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(runs, 1);

    let again = photos_imported(&pool, 0, answer()).await;
    assert_eq!((again.read, again.new, again.replaced), (6, 0, 0));
}

#[test]
fn each_address_is_stored_once() {
    let answer = answer();
    assert_eq!(answer.photos.len(), 6);
    for photo in &answer.photos {
        let mut urls: Vec<&String> = photo.images.iter().map(|image| &image.url).collect();
        urls.sort();
        urls.dedup();
        assert_eq!(urls.len(), photo.images.len(), "{}", photo.file);
        let widths = photo.images.iter().map(|image| image.width);
        assert!(widths.is_sorted(), "{}", photo.file);
    }
    assert_eq!(
        photo(&answer, "Old Name.jpg").photo.title,
        "File:New Name.jpg"
    );
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_photo_can_be_gone_and_return(pool: PgPool) {
    imported_in(&pool, LANA, &climbs()).await;
    photos_imported(&pool, 0, answer()).await;
    let report = photos_imported(&pool, 1, without(BOX)).await;
    assert_eq!(report.gone, [BOX]);
    // Commons never had this one, so it has no row.
    assert_eq!(report.unknown, ["Unknown.jpg"]);
    let text = report.to_string();
    for line in [
        "  gone from Commons: 1\n    The Box at Lana.jpg\n",
        "  unknown to Commons: 1\n    Unknown.jpg\n",
    ] {
        assert!(text.contains(line), "{text}");
    }
    assert_eq!(is_missing(&pool, BOX).await, Some(true));
    assert_eq!(is_missing(&pool, "Unknown.jpg").await, None);
    assert_eq!(count(&pool, "commons_photo").await, 6);

    // The time is that of the first import without the photo.
    let since = async || -> String {
        let since = sqlx::query_scalar("SELECT max(missing_since)::text FROM commons_photo");
        since.fetch_one(&pool).await.unwrap()
    };
    let first = since().await;
    photos_imported(&pool, 2, without(BOX)).await;
    assert_eq!(since().await, first);

    let report = photos_imported(&pool, 3, answer()).await;
    assert_eq!((report.back, report.new), (1, 0));
    assert_eq!(is_missing(&pool, BOX).await, Some(false));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_new_version_replaces_the_old_one(pool: PgPool) {
    photos_imported(&pool, 0, answer()).await;
    let mut newer = answer();
    for photo in newer.photos.iter_mut().filter(|photo| photo.file == BOX) {
        photo.photo.timestamp = "2026-12-26T00:00:00Z".to_string();
    }
    let report = photos_imported(&pool, 1, newer).await;
    assert_eq!((report.replaced, report.new), (1, 0));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_photo_without_a_credit_is_stored_and_reported(pool: PgPool) {
    let report = photos_imported(&pool, 0, answer()).await;
    let expected = [("No Fields.jpg".to_string(), PhotoError::MissingAuthor)];
    assert_eq!(report.without_credit, expected);
    assert_eq!(is_missing(&pool, "No Fields.jpg").await, Some(false));
    let text = report.to_string();
    assert!(text.contains("    No Fields.jpg: no author\n"), "{text}");
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_name_with_a_forbidden_character_is_only_reported(pool: PgPool) {
    let mut climbs = climbs();
    let odd = [
        ("wikimedia_commons", "File:A|B\u{1b}[2J.jpg"),
        ("wikimedia_commons:path", "0.1,0.2"),
    ];
    add_climb(&mut climbs, (Node, 1), &odd);
    climbs.elements.get_mut(&(Node, 1)).unwrap().latitude = 43.9;
    climbs.elements.get_mut(&(Node, 1)).unwrap().longitude = -73.06;
    imported_in(&pool, LANA, &climbs).await;
    let report = photos_imported(&pool, 0, answer()).await;
    assert_eq!(report.forbidden, ["A|B\u{1b}[2J.jpg"]);
    assert!(is_forbidden(&report.forbidden[0]) && !is_forbidden(BASE));
    let text = report.to_string();
    assert!(text.contains(r"    A|B\u{1b}[2J.jpg"), "{text}");
    assert_eq!(is_missing(&pool, &report.forbidden[0]).await, None);
}

// ---------- Stopping ----------

/// No database: such an answer never reaches it, because `import` needs a
/// [`CommonsAnswer`], and `read` gives none.
#[test]
fn an_answer_that_is_not_as_expected_is_not_read() {
    let error = |file: &str| read(file).unwrap_err().to_string();
    let title = format!("File:{BASE}");
    let other_host = edited(|_, answer| {
        let info = &mut page(answer, &title)["imageinfo"][0];
        info["thumburl"] = json!("https://example.org/a.jpg\u{1b}[2J");
    });
    let message = error(&other_host);
    assert!(message.contains("not at Wikimedia"), "{message}");
    assert!(!message.contains('\u{1b}'));

    let with_error = edited(|_, answer| {
        *answer = json!({ "error": { "code": "maxlag", "info": "Waiting" } });
    });
    assert!(error(&with_error).contains("Waiting"));
    let more = edited(|_, answer| answer["continue"] = json!({ "continue": "||" }));
    assert!(error(&more).contains("not complete"));
    let not_mentioned = edited(|_, answer| {
        let pages = answer["query"]["pages"].as_array_mut().unwrap();
        pages.retain(|page| page["title"] != title);
    });
    let message = error(&not_mentioned);
    assert!(
        message.contains("does not mention") && message.contains(BASE),
        "{message}"
    );
    let no_values = edited(|_, answer| {
        page(answer, &title)
            .as_object_mut()
            .unwrap()
            .remove("imageinfo");
    });
    assert!(error(&no_values).contains("no values"));

    // Two of the three requests are from before the change.
    let replaced = edited(|width, answer| {
        if width == 3840 {
            page(answer, &title)["imageinfo"][0]["timestamp"] = json!("2026-12-27T00:00:00Z");
        }
    });
    assert!(error(&replaced).contains("changed on Commons"));
    let deleted = edited(|width, answer| {
        if width == 3840 {
            *page(answer, &title) = json!({ "title": title, "missing": true });
        }
    });
    assert!(error(&deleted).contains("changed on Commons"));
    assert!(error("{}").contains("not a saved answer"));
}

#[test]
fn an_invalid_name_counts_as_missing() {
    let invalid = edited(|_, answer| {
        *page(answer, "File:Unknown.jpg") =
            json!({ "title": "File:Unknown.jpg", "invalidreason": "x", "invalid": true });
    });
    assert_eq!(read(&invalid).unwrap().missing, ["Unknown.jpg"]);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn older_answers_stop(pool: PgPool) {
    photos_imported(&pool, 1, answer()).await;
    let before = dump(&pool).await;
    let error = import(&pool, LANA, &without(BOX)).await.unwrap_err();
    assert!(error.to_string().contains("the last import"), "{error}");
    assert_eq!(dump(&pool).await, before);
}

// ---------- The command ----------

fn command(database: Option<&str>, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_beta-ingest"));
    command.args(arguments);
    match database {
        Some(address) => command.env("DATABASE_URL", address),
        None => command.env_remove("DATABASE_URL"),
    };
    command.output().unwrap()
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_region_without_lines_needs_no_request(pool: PgPool) {
    imported(&pool, &file()).await;
    let before = dump(&pool).await;
    let database = env::var("DATABASE_URL").unwrap();
    let (server, _) = database.rsplit_once('/').unwrap();
    let name: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let database = format!("{server}/{name}");
    let output = command(Some(&database), &["commons", "red-river-gorge"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{text}");
    assert!(
        text.starts_with("No climb in this region has a line on a photo."),
        "{text}"
    );
    assert!(!text.contains("Asking"), "{text}");
    assert_eq!(dump(&pool).await, before);
}

#[test]
fn accept_missing_is_refused() {
    let output = command(None, &["commons", "falls-of-lana", "--accept-missing"]);
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("commons has no --accept-missing"), "{text}");
}
