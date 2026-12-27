//! Tests of the import from OpenBeta. Run them with `npm run test:db`.
//!
//! `openbeta.json` is made up. [`common`] says what is in it.

mod common;

use std::collections::BTreeSet;

use beta_core::openbeta::OpenBetaObject;
use beta_ingest::openbeta::{OpenBetaAnswer, OtherTotal, read, wrap};
use beta_ingest::openbeta_store::{import, write};
use beta_ingest::region::REGIONS;
use beta_ingest::report::{Changes, OpenBetaReport, Unreadable};
use beta_ingest::store::Outcome;
use common::{
    OPENBETA_FILE, climb, count, crag, dump, file, imported, openbeta_at, openbeta_file,
    openbeta_imported, seconds, time,
};
use sqlx::PgPool;

// ---------- Helpers ----------

fn at(day: u32) -> OpenBetaAnswer {
    openbeta_at(day, OPENBETA_FILE)
}

/// The answer without some climbs. The region then also says that it has fewer.
fn without(day: u32, climbs: &[u32]) -> OpenBetaAnswer {
    let mut answer = at(day);
    let gone: Vec<String> = climbs.iter().map(|number| climb(*number)).collect();
    answer.climbs.retain(|climb| !gone.contains(&climb.uuid));
    answer
}

/// An answer with `count` climbs in crag 1, with the numbers from `first` on.
/// The region says that it has `stated`.
fn many(day: u32, first: u64, count: u64, stated: u64) -> OpenBetaAnswer {
    let mut answer = at(day);
    let model = answer.climbs[0].clone();
    let climbs = (first..first + count).map(|number| OpenBetaObject {
        uuid: format!("00000000-0000-4000-9000-{number:012}"),
        ..model.clone()
    });
    answer.climbs = climbs.collect();
    answer.total_climbs = stated;
    answer
}

async fn missing_since(pool: &PgPool, uuid: &str) -> Option<String> {
    sqlx::query_scalar(
        "SELECT to_char(missing_since AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM openbeta_object WHERE uuid = $1::text::uuid",
    )
    .bind(uuid)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Edits one object of the answer.
fn edited(day: u32, uuid: &str, edit: impl Fn(&mut OpenBetaObject)) -> OpenBetaAnswer {
    let mut answer = at(day);
    let mut objects = answer.areas.iter_mut().chain(&mut answer.climbs);
    edit(objects.find(|object| object.uuid == uuid).unwrap());
    answer
}

// ---------- The migration ----------

#[sqlx::test(migrations = false)]
#[ignore = "needs a database"]
async fn earlier_imports_were_from_osm(pool: PgPool) {
    let migrator = sqlx::migrate!();
    migrator.run_to(2, &pool).await.unwrap();
    sqlx::query("INSERT INTO import_run (region, data_time) VALUES ('red-river-gorge', now())")
        .execute(&pool)
        .await
        .unwrap();
    migrator.run(&pool).await.unwrap();
    let source: String = sqlx::query_scalar("SELECT source FROM import_run")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(source, "osm");

    for (table, texts) in [
        ("openbeta_object", &["OpenBeta", "CC0 1.0"][..]),
        (
            "source_link",
            &["OpenBeta", "© OpenStreetMap contributors", "ODbL 1.0"],
        ),
    ] {
        let comment: Option<String> =
            sqlx::query_scalar("SELECT obj_description($1::text::regclass, 'pg_class')")
                .bind(table)
                .fetch_one(&pool)
                .await
                .unwrap();
        let comment = comment.unwrap_or_default();
        for text in texts {
            assert!(comment.contains(text), "{table}: {comment}");
        }
    }
}

// ---------- Storing ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_second_import_changes_nothing(pool: PgPool) {
    let first = openbeta_imported(&pool, &openbeta_file()).await;
    let new = |count| Changes {
        read: count,
        new: count,
        ..Changes::default()
    };
    // The two areas above the region are stored, but not counted.
    assert_eq!((&first.areas, &first.climbs), (&new(3), &new(5)));
    assert_eq!(count(&pool, "openbeta_object").await, 10);
    assert_eq!(first.data_time, time(10));
    let unreadable = Unreadable {
        grades: 1,
        ..Unreadable::default()
    };
    assert_eq!(first.unreadable, unreadable);
    assert!(first.without_position.is_empty() && first.other_totals.is_empty());

    let second = openbeta_imported(&pool, &openbeta_file()).await;
    let same = |count| Changes {
        read: count,
        known: count,
        ..Changes::default()
    };
    assert_eq!((&second.areas, &second.climbs), (&same(3), &same(5)));
    assert_eq!(count(&pool, "openbeta_object").await, 10);
    assert_eq!(count(&pool, "import_run").await, 2);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn objects_are_stored_as_openbeta_has_them(pool: PgPool) {
    type Row = (String, String, f64, f64, String, String, i64);
    openbeta_imported(&pool, &openbeta_file()).await;
    let row: Row = sqlx::query_as(
        "SELECT parent::text, region, ST_X(place), ST_Y(place), fields->>'name',
                fields->>'grades.yds', (SELECT count(*) FROM jsonb_object_keys(fields))
         FROM openbeta_object WHERE uuid = $1::text::uuid",
    )
    .bind(climb(2))
    .fetch_one(&pool)
    .await
    .unwrap();
    // 6 values, 1 grade, 10 types, 3 values of the metadata and 3 texts.
    let expected = (
        crag(1),
        "red-river-gorge".to_string(),
        -83.7004,
        37.7004,
        "Right".to_string(),
        "5.10a".to_string(),
        23,
    );
    assert_eq!(row, expected);

    let above: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT fields->>'areaName', region, parent::text FROM openbeta_object
         WHERE region IS NULL ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let usa = REGIONS[0].openbeta_path[0].to_string();
    let expected = [
        ("Kentucky".to_string(), None, Some(usa)),
        ("USA".to_string(), None, None),
    ];
    assert_eq!(above, expected);

    // The checks use these. They are not stored.
    let other: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM openbeta_object
         WHERE fields ?| ARRAY['ancestors', 'children', 'climbs', 'totalClimbs']",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(other, 0);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_character_that_postgresql_cannot_store_is_removed(pool: PgPool) {
    let name = r#""name": "Right""#;
    assert!(OPENBETA_FILE.contains(name));
    let text = OPENBETA_FILE.replacen(name, r#""name": "Ri\u0000ght""#, 1);
    openbeta_imported(&pool, &openbeta_at(1, &text)).await;
    let stored: String = sqlx::query_scalar(
        "SELECT fields->>'name' FROM openbeta_object WHERE uuid = $1::text::uuid",
    )
    .bind(climb(2))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, "Right");
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn edits_are_counted(pool: PgPool) {
    openbeta_imported(&pool, &at(1)).await;
    let grade = |object: &mut OpenBetaObject| {
        let key = "grades.yds".to_string();
        object.fields.insert(key, "5.13a".to_string());
    };
    let report = openbeta_imported(&pool, &edited(2, &climb(1), grade)).await;
    assert_eq!((report.climbs.changed, report.climbs.new), (1, 0));
    assert_eq!(report.areas.changed, 0);

    // The grade is as before, and the parent is another one.
    let parent = |object: &mut OpenBetaObject| object.parent = Some(crag(2));
    let report = openbeta_imported(&pool, &edited(3, &climb(2), parent)).await;
    assert_eq!(report.climbs.changed, 2);

    let position = |object: &mut OpenBetaObject| object.latitude = None;
    let report = openbeta_imported(&pool, &edited(4, &crag(2), position)).await;
    assert_eq!((report.areas.changed, report.climbs.changed), (1, 1));
    let without_position = format!("openbeta/area/{}", crag(2));
    assert_eq!(report.without_position, [without_position]);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_missing_object_is_marked_and_can_return(pool: PgPool) {
    openbeta_imported(&pool, &at(1)).await;
    let report = openbeta_imported(&pool, &without(2, &[5])).await;
    assert_eq!((report.climbs.newly_gone, report.climbs.known), (1, 5));
    assert_eq!(report.areas.newly_gone, 0);
    assert_eq!(missing_since(&pool, &climb(5)).await, Some(time(2)));

    let report = openbeta_imported(&pool, &without(3, &[5])).await;
    assert_eq!((report.climbs.newly_gone, report.climbs.known), (0, 4));
    assert_eq!(missing_since(&pool, &climb(5)).await, Some(time(2)));

    let report = openbeta_imported(&pool, &at(4)).await;
    assert_eq!((report.climbs.back, report.climbs.new), (1, 0));
    assert_eq!(missing_since(&pool, &climb(5)).await, None);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_report_escapes_control_characters(pool: PgPool) {
    let mut answer = openbeta_file();
    answer.other_totals = vec![OtherTotal {
        area: "é\u{1b}[2J".to_string(),
        stated: 1,
        counted: 2,
    }];
    let text = openbeta_imported(&pool, &answer).await.to_string();
    assert!(text.contains(r"é\u{1b}[2J says 1, and has 2"), "{text}");
    let controls: BTreeSet<char> = text.chars().filter(|c| c.is_control()).collect();
    assert_eq!(controls, BTreeSet::from(['\n']));
}

// ---------- Stopping ----------

/// No database: such an answer never reaches it, because `import` needs an
/// [`OpenBetaAnswer`], and `read` gives none.
#[test]
fn a_bad_answer_is_not_read() {
    let error = |answer: &str| {
        let error = read(&wrap(seconds(1), answer), &REGIONS[0]).unwrap_err();
        error.to_string()
    };
    let replaced = |from: &str, to: &str| {
        assert!(OPENBETA_FILE.contains(from), "{from} is not in the file");
        error(&OPENBETA_FILE.replacen(from, to, 1))
    };

    let errors = r#"{"errors": [{"message": "first \u001b[2J"}, {"message": "second"}],"#;
    let message = replaced("{", errors);
    assert!(message.contains(r"2 errors. The first one: first \u{1b}[2J"));
    assert!(replaced("bulkAreas", "other").contains("no bulkAreas"));
    assert!(error(r#"{"data": null}"#).contains("no data"));
    assert!(error(&OPENBETA_FILE[..OPENBETA_FILE.len() / 2]).contains("JSON"));
    assert!(error("<html>").contains("JSON"));
    let not_saved = read(OPENBETA_FILE, &REGIONS[0]).unwrap_err().to_string();
    assert!(not_saved.contains("not a saved answer"), "{not_saved}");

    // The region is not in the answer, or has another path.
    let [usa, kentucky, gorge] = REGIONS[0].openbeta_path else {
        panic!("another path");
    };
    let region = format!(r#"{{"uuid": "{gorge}""#);
    let other = format!(r#"{{"uuid": "{}""#, climb(9));
    assert!(replaced(&region, &other).contains("the region is not in the answer"));
    let path = format!(r#""ancestors": ["{usa}", "{kentucky}", "{gorge}"]"#);
    let moved = format!(r#""ancestors": ["{usa}", "{gorge}"]"#);
    assert!(replaced(&path, &moved).contains("has moved"));
    assert!(replaced("above1", "other").contains("above the region is not"));
    let path = format!(r#""ancestors": ["{usa}", "{kentucky}"]"#);
    assert!(replaced(&path, r#""ancestors": []"#).contains("has moved"));

    // A child or a parent is not in the answer.
    let child = format!(r#"[{{"uuid": "{}"}}"#, crag(1));
    let message = replaced(&child, &format!(r#"{child}, {{"uuid": "{}"}}"#, crag(9)));
    assert!(message.contains("names a child"), "{message}");
    let parent = format!(r#""{gorge}", "{}"]"#, crag(1));
    let message = replaced(&parent, &format!(r#""{}", "{}"]"#, crag(9), crag(1)));
    assert!(message.contains("has a parent"), "{message}");

    // The same UUID twice.
    let second = format!(r#"{{"uuid": "{}""#, crag(2));
    let first = format!(r#"{{"uuid": "{}", "areaName""#, crag(1));
    let message = replaced(&format!(r#"{second}, "areaName""#), &first);
    assert!(message.contains("two areas have the UUID"), "{message}");
    let message = replaced(&climb(5), &climb(1));
    assert!(message.contains("two climbs have the UUID"), "{message}");

    let lines = OPENBETA_FILE.lines();
    let no_climbs: Vec<&str> = lines.filter(|line| !line.contains(r#""fa""#)).collect();
    assert!(error(&no_climbs.join("\n")).contains("no climbs"));
}

#[test]
fn other_totals_are_reported() {
    let text = OPENBETA_FILE.replacen(r#""totalClimbs": 4"#, r#""totalClimbs": 6"#, 1);
    let answer = openbeta_at(1, &text);
    let expected = OtherTotal {
        area: crag(1),
        stated: 6,
        counted: 4,
    };
    assert_eq!(answer.other_totals, [expected]);
    // The climbs of all areas inside.
    assert_eq!(answer.total_climbs, 5);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn older_data_stops(pool: PgPool) {
    // The times are compared for each source: the OSM data is from day 10.
    imported(&pool, &file()).await;
    openbeta_imported(&pool, &at(8)).await;
    imported(&pool, &file()).await;
    let before = dump(&pool).await;
    let error = import(&pool, &REGIONS[0], &at(7), true).await;
    assert!(error.unwrap_err().to_string().contains("the last import"));
    assert_eq!(dump(&pool).await, before);
    openbeta_imported(&pool, &at(8)).await;
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_import_without_a_commit_changes_nothing(pool: PgPool) {
    openbeta_imported(&pool, &at(1)).await;
    let before = dump(&pool).await;
    let mut tx = pool.begin().await.unwrap();
    let report = write(&mut tx, &REGIONS[0], &many(2, 1, 3, 3)).await;
    let climbs = report.unwrap().climbs;
    assert_eq!((climbs.new, climbs.newly_gone), (3, 5));
    drop(tx);
    assert_eq!(dump(&pool).await, before);
}

/// Imports the answer, and returns the report and if it passed. If it did not,
/// the database must be unchanged, and it must pass when it is accepted.
async fn passes(pool: &PgPool, answer: &OpenBetaAnswer) -> (OpenBetaReport, bool) {
    let before = dump(pool).await;
    let outcome = import(pool, &REGIONS[0], answer, false).await.unwrap();
    let (report, passed) = outcome.into_report();
    assert_eq!(dump(pool).await == before, !passed);
    if !passed {
        let accepted = import(pool, &REGIONS[0], answer, true).await.unwrap();
        assert!(matches!(accepted, Outcome::Imported(_)));
        assert_ne!(dump(pool).await, before);
    }
    (report, passed)
}

async fn clear(pool: &PgPool) {
    sqlx::query(
        "TRUNCATE import_run, openbeta_object, climbing_id, source_link, tree_link, photo_link",
    )
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn too_few_climbs_stop(pool: PgPool) {
    for (stated, missing, expected) in [
        (100, 20, true),
        (200, 21, false),
        (220, 22, true),
        (220, 23, false),
        // A total that can't be right.
        (u64::MAX, u64::MAX - 5, false),
    ] {
        // On a first import, no object is gone.
        clear(&pool).await;
        let answer = many(1, 1, stated - missing, stated);
        let (report, passed) = passes(&pool, &answer).await;
        assert_eq!(passed, expected, "{missing} of {stated}");
        assert_eq!(report.too_few_climbs, !expected);
        assert!(!report.too_many_gone);
    }
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn too_many_missing_objects_stop(pool: PgPool) {
    // With the 3 areas, the region has 200 or 220 objects.
    for (climbs, gone, expected) in [
        (197, 20, true),
        (197, 21, false),
        (217, 22, true),
        (217, 23, false),
    ] {
        clear(&pool).await;
        openbeta_imported(&pool, &many(1, 1, climbs, climbs)).await;
        let rest = climbs - gone;
        let (report, passed) = passes(&pool, &many(2, gone + 1, rest, rest)).await;
        assert_eq!(passed, expected, "{gone} of {climbs}");
        assert_eq!(report.climbs.newly_gone as u64, gone);
        assert_eq!(report.too_many_gone, !expected);
        assert!(!report.too_few_climbs);
        // Accepted once, the next import passes without the option.
        openbeta_imported(&pool, &many(3, gone + 1, rest, rest)).await;
    }
}
