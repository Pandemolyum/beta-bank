//! Tests of storing map files, and of the command. Run them with `npm run test:db`.
//!
//! No test uses Docker or a network. What the tool prints is in the tests of `map.rs`.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use beta_ingest::map::{MapInfo, Stored, check_size, store};
use beta_ingest::region::{REGIONS, Region};
use common::{MAP_FILE, count, folder, map_info};
use sqlx::PgPool;

/// The SHA-256 value of `fixtures/map/made-up-wall.pmtiles`.
const DIGITS: &str = "a597d58379afe5f8ac7cd92e6809552840abeacea0a8ecb33673ec58682ee522";

fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Each row as text.
async fn rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT m::text FROM map_file m ORDER BY region")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn stored(pool: &PgPool, region: &Region, file: &Path, info: &MapInfo, to: &Path) -> Stored {
    store(pool, region, file, info, to).await.unwrap()
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_region_has_one_current_map(pool: PgPool) {
    let maps = folder("a_region_has_one_current_map");
    let region = &REGIONS[0];
    let file = Path::new(MAP_FILE);
    let content = fs::read(file).unwrap();
    let name = format!("red-river-gorge_20270101040000_{DIGITS}.pmtiles");
    let first = stored(&pool, region, file, &map_info(), &maps).await;
    let expected = Stored {
        name: name.clone(),
        bytes: 66_515,
        is_new: true,
    };
    assert_eq!(first, expected);
    assert_eq!(names(&maps), [name.as_str()]);
    assert_eq!(fs::read(maps.join(&name)).unwrap(), content);
    // It is only copied.
    assert_eq!(fs::read(file).unwrap(), content);
    let before = rows(&pool).await;
    assert_eq!(before.len(), 1);
    let row: (String, i32, f64, f64, f64, f64, String, String) = sqlx::query_as(
        "SELECT name, bytes, south, west, north, east, data_time::text, build FROM map_file",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let info = map_info();
    assert_eq!((row.0, row.1), (name.clone(), 66_515));
    assert_eq!(
        (row.2, row.3, row.4, row.5),
        (info.south, info.west, info.north, info.east)
    );
    assert_eq!(row.6, "2027-01-01 04:00:00+00");
    assert_eq!(row.7, "20270101.pmtiles");

    // The same again changes nothing.
    let again = stored(&pool, region, file, &map_info(), &maps).await;
    assert!(!again.is_new);
    assert_eq!(rows(&pool).await, before);
    // Only the row is there, or the file is cut off.
    fs::remove_file(maps.join(&name)).unwrap();
    stored(&pool, region, file, &map_info(), &maps).await;
    assert_eq!(fs::read(maps.join(&name)).unwrap(), content);
    fs::write(maps.join(&name), &content[..9]).unwrap();
    stored(&pool, region, file, &map_info(), &maps).await;
    assert_eq!(fs::read(maps.join(&name)).unwrap(), content);

    // A newer map replaces the row, and the old file stays.
    let newer = maps.with_extension("newer");
    fs::write(&newer, b"newer").unwrap();
    let info = MapInfo {
        data_time: "2027-01-02T04:00:00Z".to_string(),
        ..map_info()
    };
    let second = stored(&pool, region, &newer, &info, &maps).await;
    assert!(second.is_new);
    assert!(second.name.starts_with("red-river-gorge_20270102040000_"));
    assert_eq!(names(&maps), [name, second.name.clone()]);
    assert_eq!(count(&pool, "map_file").await, 1);

    // Another region has its own.
    stored(&pool, &REGIONS[1], &newer, &info, &maps).await;
    assert_eq!(count(&pool, "map_file").await, 2);
    let mut db = pool.acquire().await.unwrap();
    let all = beta_db::map::map_files(&mut db, None).await.unwrap();
    let found: Vec<&str> = all.iter().map(|map| map.name.as_str()).collect();
    assert_eq!(found.len(), 2);
    assert!(found[0].starts_with("falls-of-lana_"), "{found:?}");
    assert_eq!(found[1], second.name);
    assert_eq!(all[1].data_time, "2027-01-02T04:00:00Z");
    let one = ["falls-of-lana".to_string(), "elsewhere".to_string()];
    let one = beta_db::map::map_files(&mut db, Some(&one)).await.unwrap();
    assert_eq!(one, all[..1]);
    let none = beta_db::map::map_files(&mut db, Some(&[])).await.unwrap();
    assert!(none.is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_file_that_can_not_be_read_changes_nothing(pool: PgPool) {
    let maps = folder("a_file_that_can_not_be_read_changes_nothing");
    let missing = maps.join("x");
    let error = store(&pool, &REGIONS[0], &missing, &map_info(), &maps).await;
    assert!(error.unwrap_err().to_string().contains("can't read"));
    assert_eq!(count(&pool, "map_file").await, 0);
}

#[test]
fn a_map_must_fit_on_a_phone() {
    let folder = folder("a_map_must_fit_on_a_phone");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("x.part");
    let file = fs::File::create(&path).unwrap();
    file.set_len(25_000_000).unwrap();
    check_size(&path).unwrap();
    file.set_len(25_000_001).unwrap();
    let error = check_size(&path).unwrap_err().to_string();
    assert!(error.contains("25000001 bytes"), "{error}");
    assert!(error.contains("at most 25000000"), "{error}");
    fs::remove_file(&path).unwrap();
}

// ---------- The command ----------

fn command(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_beta-ingest"))
        .args(arguments)
        .env_remove("DATABASE_URL")
        .output()
        .unwrap()
}

#[test]
fn options_of_other_imports_are_refused() {
    for (arguments, problem) in [
        (&["--file", "x"][..], "map has no --file"),
        (&["--accept-missing"][..], "map has no --accept-missing"),
    ] {
        let output = command(&[&["map", "red-river-gorge"], arguments].concat());
        assert_eq!(output.status.code(), Some(2));
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.contains(problem), "{text}");
        assert!(text.contains("beta-ingest map <region>"), "{text}");
    }
}
