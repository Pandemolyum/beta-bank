//! Tests of the copies of photos. Run them with `npm run test:db`.
//!
//! The photos of Falls of Lana are real, but no test loads an image: a stand-in gives a few
//! bytes. The errors of a real download are in the tests of `http.rs`.

mod common;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use beta_ingest::commons::{CommonsAnswer, read};
use beta_ingest::copies::{Saved, SavedCopy, Wanted, save, save_all, store, wanted};
use beta_ingest::http::FetchedImage;
use beta_ingest::region::{REGIONS, Region};
use beta_ingest::{Error, commons_store, overpass};
use common::{count, imported_in};
use sqlx::PgPool;

const OSM: &str = include_str!("../../../fixtures/osm/falls-of-lana.json");
const COMMONS: &str = include_str!("../../../fixtures/commons/falls-of-lana.json");
const LANA: &Region = &REGIONS[1];

const BASE: &str = "North Overhangs base.jpg";
const BOX: &str = "The Box at Lana.jpg";

// ---------- Helpers ----------

/// An empty folder that does not exist yet.
fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    folder
}

/// The names of the files, sorted.
fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn jpeg(bytes: &[u8]) -> Result<FetchedImage, Error> {
    Ok(FetchedImage {
        content_type: "image/jpeg".to_string(),
        bytes: bytes.to_vec(),
    })
}

/// The climbs, and then the photos `minutes` later than in the file, after `edit`.
async fn photos_imported(pool: &PgPool, minutes: u64, edit: impl Fn(&mut CommonsAnswer)) {
    let mut answer = read(COMMONS).unwrap();
    answer.fetched_at += minutes * 60;
    edit(&mut answer);
    commons_store::import(pool, LANA, &answer).await.unwrap();
}

async fn lana(pool: &PgPool) {
    imported_in(pool, LANA, &overpass::read(OSM).unwrap()).await;
    photos_imported(pool, 0, |_| {}).await;
}

fn replace(answer: &mut CommonsAnswer, file: &str) {
    let mut photos = answer.photos.iter_mut();
    let photo = photos.find(|photo| photo.file == file).unwrap();
    photo.photo.timestamp = "2026-12-28T00:00:00Z".to_string();
}

/// Loads what is missing, as the command does. The content of an image is its address.
/// Returns the result, and the photos that were asked for.
async fn copy(pool: &PgPool, folder: &Path) -> (Saved, Vec<String>) {
    copy_with(pool, folder, |url| jpeg(url.as_bytes())).await
}

async fn copy_with(
    pool: &PgPool,
    folder: &Path,
    fetch: impl Fn(&str) -> Result<FetchedImage, Error>,
) -> (Saved, Vec<String>) {
    let wanted = wanted(pool, LANA, folder).await.unwrap();
    let asked = RefCell::new(Vec::new());
    let saved = save_all(&wanted, folder, |url| {
        asked.borrow_mut().push(url.to_string());
        fetch(url)
    });
    let saved = saved.unwrap();
    store(pool, &saved.copies).await.unwrap();
    assert_eq!(asked.into_inner().len(), wanted.len());
    (saved, wanted.into_iter().map(|photo| photo.file).collect())
}

/// File, upload time and name.
async fn rows(pool: &PgPool) -> Vec<(String, String, String)> {
    sqlx::query_as("SELECT file, uploaded_at::text, name FROM photo_copy ORDER BY file")
        .fetch_all(pool)
        .await
        .unwrap()
}

// ---------- Which images are loaded ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn every_photo_gets_one_copy(pool: PgPool) {
    lana(&pool).await;
    let folder = folder("every_photo_gets_one_copy");
    let (saved, asked) = copy(&pool, &folder).await;
    assert_eq!((saved.copies.len(), asked.len()), (4, 4));
    assert!(saved.failed.is_empty());
    let rows = rows(&pool).await;
    assert_eq!(rows.len(), 4);
    let mut expected: Vec<String> = rows.into_iter().map(|(_, _, name)| name).collect();
    expected.sort();
    assert_eq!(names(&folder), expected);

    // The widest image up to 1920. This original has 1647 pixels.
    let find = |file: &str| saved.copies.iter().find(|copy| copy.file == file).unwrap();
    assert_eq!((find(BASE).width, find(BASE).height), (1920, 682));
    assert_eq!((find(BOX).width, find(BOX).height), (1647, 2980));

    let (again, asked) = copy(&pool, &folder).await;
    assert_eq!((again, asked.len()), (Saved::default(), 0));

    // Only the file that is not there.
    let name = &find(BASE).name;
    fs::remove_file(folder.join(name)).unwrap();
    let (again, asked) = copy(&pool, &folder).await;
    assert_eq!((again.copies.len(), asked), (1, vec![BASE.to_string()]));
    assert_eq!(names(&folder), expected);

    // The same if it is there, but cut off.
    let content = fs::read(folder.join(name)).unwrap();
    for part in [&content[..5], b""] {
        fs::write(folder.join(name), part).unwrap();
        let (_, asked) = copy(&pool, &folder).await;
        assert_eq!(asked, [BASE]);
        assert_eq!(fs::read(folder.join(name)).unwrap(), content);
    }
    assert_eq!(names(&folder), expected);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_new_version_gets_a_new_copy(pool: PgPool) {
    lana(&pool).await;
    let folder = folder("a_new_version_gets_a_new_copy");
    copy(&pool, &folder).await;
    let before = rows(&pool).await;

    photos_imported(&pool, 1, |answer| replace(answer, BASE)).await;
    let failing = |_: &str| -> Result<FetchedImage, Error> { Err("no network\u{1b}".into()) };
    let (saved, asked) = copy_with(&pool, &folder, failing).await;
    assert_eq!(asked, [BASE]);
    let reason = "no network\u{1b}".to_string();
    assert_eq!(saved.failed, [(BASE.to_string(), reason)]);
    // The row of the old version stays, and is not used.
    assert_eq!(rows(&pool).await, before);

    let (_, asked) = copy_with(&pool, &folder, |_| jpeg(b"new")).await;
    assert_eq!(asked, [BASE]);
    let after = rows(&pool).await;
    let changed: Vec<_> = after.iter().filter(|row| !before.contains(row)).collect();
    assert_eq!(changed.len(), 1);
    assert!(changed[0].0 == BASE && changed[0].1.starts_with("2026-12-28"));
    // With the old file.
    assert_eq!((after.len(), names(&folder).len()), (4, 5));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn photos_that_cannot_be_shown_get_no_copy(pool: PgPool) {
    imported_in(&pool, LANA, &overpass::read(OSM).unwrap()).await;
    photos_imported(&pool, 0, |answer| {
        for photo in &mut answer.photos {
            if photo.file == BASE {
                photo.photo.metadata.remove("Artist").unwrap();
            }
        }
    })
    .await;
    photos_imported(&pool, 1, |answer| {
        answer.photos.retain(|photo| photo.file != BASE);
        answer.photos.retain(|photo| photo.file != BOX);
        answer.missing.push(BOX.to_string());
    })
    .await;
    let folder = folder("photos_that_cannot_be_shown_get_no_copy");
    let (_, asked) = copy(&pool, &folder).await;
    assert_eq!(asked.len(), 2);
    assert!(!asked.contains(&BASE.to_string()) && !asked.contains(&BOX.to_string()));
    // Both have a row in `commons_photo`. Two others are on no climb.
    assert_eq!(count(&pool, "commons_photo").await, 6);
    assert_eq!(count(&pool, "photo_copy").await, 2);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_saved_answer_loads_no_image(pool: PgPool) {
    imported_in(&pool, LANA, &overpass::read(OSM).unwrap()).await;
    let folder = folder("a_saved_answer_loads_no_image");
    let name: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let database = std::env::var("DATABASE_URL").unwrap();
    let (server, _) = database.rsplit_once('/').unwrap();
    let answer = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/commons/falls-of-lana.json"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_beta-ingest"))
        .args(["commons", "falls-of-lana", "--file", answer])
        .env("DATABASE_URL", format!("{server}/{name}"))
        .env("BETA_PHOTOS", &folder)
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{text}");
    assert!(text.contains("No image was loaded"), "{text}");
    assert!(!folder.exists());
    assert_eq!(count(&pool, "commons_photo").await, 6);
    assert_eq!(count(&pool, "photo_copy").await, 0);
}

// ---------- One image ----------

fn wanted_photo(file: &str) -> Wanted {
    Wanted {
        file: file.to_string(),
        uploaded_at: "2026-01-01T00:00:00Z".to_string(),
        image: beta_db::photo::Image {
            width: 960,
            height: 640,
            url: format!("https://upload.wikimedia.org/{file}"),
        },
    }
}

#[test]
fn a_file_is_named_after_its_content() {
    let folder = folder("a_file_is_named_after_its_content");
    // https://csrc.nist.gov/projects/cryptographic-standards-and-guidelines/example-values
    let digits = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    for (content_type, ending) in [
        ("image/jpeg", "jpg"),
        ("image/png", "png"),
        ("image/webp", "webp"),
    ] {
        let fetch = |_: &str| -> Result<FetchedImage, Error> {
            Ok(FetchedImage {
                content_type: content_type.to_string(),
                bytes: b"abc".to_vec(),
            })
        };
        let copy = save(&wanted_photo("A.jpg"), &folder, fetch).unwrap();
        let expected = SavedCopy {
            file: "A.jpg".to_string(),
            uploaded_at: "2026-01-01T00:00:00Z".to_string(),
            name: format!("{digits}.{ending}"),
            width: 960,
            height: 640,
            bytes: 3,
        };
        assert_eq!(copy, expected);
        assert_eq!(fs::read(folder.join(copy.name)).unwrap(), b"abc");
    }
    assert_eq!(names(&folder).len(), 3);
}

#[test]
fn an_image_that_is_not_right_does_not_stop_the_others() {
    let folder = folder("an_image_that_is_not_right_does_not_stop_the_others");
    let photos = ["html", "empty", "error", "good"].map(wanted_photo);
    let saved = save_all(&photos, &folder, |url| match url.rsplit('/').next() {
        Some("html") => Ok(FetchedImage {
            content_type: "text/html".to_string(),
            bytes: b"<p>".to_vec(),
        }),
        Some("empty") => jpeg(b""),
        Some("error") => Err("Commons answered with HTTP 404: ".into()),
        _ => jpeg(b"good"),
    });
    let saved = saved.unwrap();
    assert_eq!(saved.copies.len(), 1);
    assert_eq!(names(&folder), [saved.copies[0].name.as_str()]);
    let failed: Vec<&str> = saved.failed.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(failed, ["html", "empty", "error"]);
    assert!(saved.failed[0].1.contains("text/html"));

    let report = beta_ingest::report::PhotoReport {
        copies: Some(saved),
        ..Default::default()
    };
    let text = report.to_string();
    for line in [
        "\nCopies\n  new 1, with 4 bytes\n",
        "    error: Commons answered with HTTP 404: \n",
    ] {
        assert!(text.contains(line), "{text}");
    }
}

#[test]
fn a_folder_that_cannot_be_written_stops_the_import() {
    let folder = folder("a_folder_that_cannot_be_written_stops_the_import");
    // A file is in the place of the folder.
    fs::write(&folder, b"").unwrap();
    let error = save_all(&[wanted_photo("A.jpg")], &folder, |_| jpeg(b"abc")).unwrap_err();
    assert!(error.to_string().contains("can't write"), "{error}");
    fs::remove_file(&folder).unwrap();
}
