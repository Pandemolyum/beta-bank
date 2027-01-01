//! Tests of the packs and images, with a database but without a network port. Run them with
//! `npm run test:db`.
//!
//! "Same" means that the reader and the server give the same text for everything inside.

mod shared;

use std::fs;
use std::path::Path;

use axum::http::{Method, StatusCode};
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_ingest::overpass;
use beta_ingest::region::REGIONS;
use beta_pack::format::{Pack, WhatText};
use beta_pack::reader::Reader;
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use shared::common::{
    LANA_CLIMBS, OPENBETA_FILE, add, add_member, climb, crag, folder, import_lana_photos, imported,
    imported_in, openbeta_area, openbeta_at, openbeta_imported, openbeta_imported_in, region_path,
    replace_photo, second_openbeta,
};
use shared::{
    Folders, MADE_UP_WALL, Reply, both, copied, example, id_of, import_example, lana, map_stored,
    name, osm, region_id, request, request_with, server_pool, tag,
};
use sqlx::PgPool;

/// Put before the name of each image.
const IMAGES: &str = "file:///photos/";

const FAR_WALL: &str = "osm/relation/201";
const NORTH_OVERHANGS: &str = "The North Overhangs";

// ---------- Comparing ----------

async fn get(server: &PgPool, address: &str) -> Reply {
    request(server, Method::GET, address).await
}

/// Empties each list of images. Only these may differ.
fn without_images(text: &str) -> String {
    const START: &str = r#""images":["#;
    let mut parts = text.split(START);
    let mut result = parts.next().unwrap().to_string();
    for part in parts {
        // No address has this character.
        let (_, rest) = part.split_once(']').unwrap();
        result.push_str(START);
        result.push(']');
        result.push_str(rest);
    }
    result
}

fn address(what: WhatText, id: impl std::fmt::Display) -> String {
    match what {
        WhatText::Area => format!("/v1/areas/{id}"),
        WhatText::Route => format!("/v1/routes/{id}"),
        WhatText::Unknown => panic!("an unknown kind"),
    }
}

fn photo_address(file: &str) -> String {
    let file: String = file.bytes().map(|byte| format!("%{byte:02X}")).collect();
    format!("/v1/photos/{file}")
}

fn answer(reader: &Reader, what: WhatText, id: impl std::fmt::Display) -> Option<String> {
    match what {
        WhatText::Area => reader.area(&id.to_string()),
        WhatText::Route => reader.route(&id.to_string()),
        WhatText::Unknown => None,
    }
}

async fn load(server: &PgPool, area: &str) -> (Pack, Reader) {
    let reply = get(server, &format!("/v1/packs/{area}")).await;
    assert_eq!(reply.status, StatusCode::OK, "{area}: {}", reply.text);
    let pack = serde_json::from_str(&reply.text).unwrap();
    (pack, Reader::new(&reply.text, IMAGES).unwrap())
}

/// Loads the pack of an area, and compares every answer with that of the server, and also the
/// points on the map.
async fn same(server: &PgPool, area: &str) -> (Pack, Reader) {
    let (pack, reader) = same_answers(server, area).await;
    same_crags(server, &pack, &reader).await;
    (pack, reader)
}

async fn same_answers(server: &PgPool, area: &str) -> (Pack, Reader) {
    let (pack, reader) = load(server, area).await;
    check_sources(&pack);
    let compare = async |path: String, answer: Option<String>| {
        let reply = get(server, &path).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}");
        let answer = answer.unwrap_or_else(|| panic!("{path}: no answer"));
        assert_eq!(
            without_images(&answer),
            without_images(&reply.text),
            "{path}"
        );
        answer
    };
    for (id, what) in &pack.inside {
        compare(address(*what, id), answer(&reader, *what, id)).await;
    }
    for (old, current) in &pack.old_ids {
        assert!(!pack.old_ids.iter().any(|(old, _)| old == current));
        let mut inside = pack.inside.iter();
        let (_, what) = inside.find(|(id, _)| id == current).unwrap();
        compare(address(*what, old), answer(&reader, *what, old)).await;
    }
    for photo in &pack.photos {
        let text = compare(photo_address(&photo.file), reader.photo(&photo.file)).await;
        let answer: Value = serde_json::from_str(&text).unwrap();
        let images = photo.copy.iter().map(|copy| {
            let url = format!("{IMAGES}{}", copy.name);
            json!({ "width": copy.width, "height": copy.height, "url": url })
        });
        assert_eq!(answer["photo"]["images"], Value::from_iter(images));
        assert!(!answer["photo"]["author"].as_str().unwrap().is_empty());
    }
    for (id, what) in &pack.around {
        assert_eq!(answer(&reader, *what, id), None);
    }
    (pack, reader)
}

/// The points on the map, and the map files, are those of the server for what is inside.
async fn same_crags(server: &PgPool, pack: &Pack, reader: &Reader) {
    let map: Value = serde_json::from_str(&get(server, "/v1/map").await.text).unwrap();
    let contents: Value = serde_json::from_str(&reader.contents().unwrap()).unwrap();
    let is_inside = |crag: &&Value| {
        let mut inside = pack.inside.iter();
        inside.any(|(id, _)| crag["id"] == id.to_string())
    };
    let crags = map["crags"].as_array().unwrap().iter();
    let crags: Vec<&Value> = crags.filter(is_inside).collect();
    let found: Vec<&Value> = contents["crags"].as_array().unwrap().iter().collect();
    assert_eq!(found, crags);
    for file in contents["maps"].as_array().unwrap() {
        assert!(map["maps"].as_array().unwrap().contains(file));
    }
}

/// Every object has its source, its license and the time of its synchronization.
fn check_sources(pack: &Pack) {
    let is_time = |text: &str| text.starts_with("202") && text.ends_with('Z');
    for object in &pack.osm {
        assert!(object.id > 0 && object.kind.read().is_some());
        assert_eq!(object.license, "ODbL-1.0");
        assert!(is_time(&object.synced_at) && is_time(&object.edited_at));
    }
    for object in &pack.openbeta {
        assert!(!object.uuid.is_empty() && object.kind.read().is_some());
        assert_eq!(object.license, "CC0-1.0");
        assert!(is_time(&object.synced_at));
    }
    for photo in &pack.photos {
        assert!(!photo.file.is_empty());
        assert!(!photo.metadata["LicenseShortName"].is_empty());
        assert!(is_time(&photo.synced_at) && is_time(&photo.uploaded_at));
    }
}

/// Areas, climbs and photos inside.
fn counts(pack: &Pack) -> (usize, usize, usize) {
    let count = |wanted: WhatText| {
        let inside = pack.inside.iter();
        inside.filter(|(_, what)| *what == wanted).count()
    };
    (
        count(WhatText::Area),
        count(WhatText::Route),
        pack.photos.len(),
    )
}

/// The pack of an area, and of each area in it.
async fn same_for_each_area(server: &PgPool, area: &str) -> Pack {
    let (pack, _) = same(server, area).await;
    for (id, what) in &pack.inside {
        if *what == WhatText::Area && *id != pack.area {
            let (part, _) = same(server, &id.to_string()).await;
            assert_eq!(part.area, *id);
            assert!(part.inside.len() < pack.inside.len());
        }
    }
    pack
}

// ---------- Data ----------

/// The made-up region of `fixtures/api/`, with copies of its photos.
async fn made_up(pool: &PgPool, folder: &Path) -> PgPool {
    let server = import_example(pool, &example()).await;
    copied(pool, &REGIONS[0], folder).await;
    server
}

/// The real climbs and photos of Falls of Lana. OpenBeta is made up, because without it there
/// is no tree.
async fn lana_with_tree(pool: &PgPool, folder: &Path) -> PgPool {
    let server = lana(pool).await;
    openbeta_imported_in(pool, &REGIONS[1], &second_openbeta(1)).await;
    copied(pool, &REGIONS[1], folder).await;
    server
}

async fn execute(pool: &PgPool, query: &'static str, ids: &[&str]) {
    let query = ids
        .iter()
        .fold(sqlx::query(query), |query, id| query.bind(*id));
    query.execute(pool).await.unwrap();
}

// ---------- The same answers ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn the_made_up_region(pool: PgPool) {
    let server = made_up(&pool, &folder("the_made_up_region")).await;
    let pack = same_for_each_area(&server, &region_id(&pool, 0).await).await;
    // The region, two crags of OpenBeta and three of OSM. The climbs are those of
    // `region.json`.
    assert_eq!(counts(&pack), (6, 7, 2));
    assert!(pack.photos.iter().all(|photo| photo.copy.is_some()));
    assert!(!pack.old_ids.is_empty());
    // Kentucky and USA.
    assert_eq!(pack.around.len(), 2);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn falls_of_lana(pool: PgPool) {
    let server = lana_with_tree(&pool, &folder("falls_of_lana")).await;
    let pack = same_for_each_area(&server, &region_id(&pool, 1).await).await;
    // The region with two crags and five climbs of the made-up OpenBeta data, and the real
    // crag with seven climbs.
    assert_eq!(counts(&pack), (4, 12, 4));
    assert!(pack.photos.iter().all(|photo| photo.copy.is_some()));
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn both_regions_from_the_top(pool: PgPool) {
    let copies = folder("both_regions_from_the_top");
    made_up(&pool, &copies).await;
    let server = lana_with_tree(&pool, &copies).await;
    let [usa, _, _] = region_path();
    let (pack, _) = same(&server, &id_of(&pool, &usa).await).await;
    // USA, Kentucky, Vermont and Central Vermont are above the two regions.
    assert_eq!(counts(&pack), (4 + 6 + 4, 7 + 12, 6));
    assert!(pack.around.is_empty());
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_pack_names_the_map_of_each_region(pool: PgPool) {
    let folder = folder("a_pack_names_the_map_of_each_region");
    made_up(&pool, &folder).await;
    let server = lana_with_tree(&pool, &folder).await;
    let [usa, _, _] = region_path();
    let usa = id_of(&pool, &usa).await;
    let gorge = region_id(&pool, 0).await;
    let lana = region_id(&pool, 1).await;
    let crag = id_of(&pool, FAR_WALL).await;
    let maps = async |area: &str| -> Vec<String> {
        let (pack, _) = same(&server, area).await;
        let maps = pack.maps.unwrap().into_iter();
        maps.map(|map| map.name.split('_').next().unwrap().to_string())
            .collect()
    };
    // No region has a map file yet.
    assert!(maps(&usa).await.is_empty());
    map_stored(&pool, &REGIONS[0], &folder).await;
    assert_eq!(maps(&usa).await, ["red-river-gorge"]);
    assert_eq!(maps(&gorge).await, ["red-river-gorge"]);
    assert_eq!(maps(&crag).await, ["red-river-gorge"]);
    assert!(maps(&lana).await.is_empty());
    map_stored(&pool, &REGIONS[1], &folder).await;
    assert_eq!(maps(&usa).await, ["falls-of-lana", "red-river-gorge"]);
    assert_eq!(maps(&lana).await, ["falls-of-lana"]);
    assert_eq!(maps(&crag).await, ["red-river-gorge"]);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_crag_in_two_areas(pool: PgPool) {
    let mut climbs = osm(1);
    for (id, title) in [(301, "North"), (302, "South")] {
        add(&mut climbs, (Relation, id), "area", &[]);
        name(&mut climbs, (Relation, id), title);
        add_member(&mut climbs, (Relation, id), (Relation, 201));
    }
    tag(
        &mut climbs,
        (Relation, 302),
        "climbing:hazard:loose_rock",
        "yes",
    );
    imported(&pool, &climbs).await;
    openbeta_imported(&pool, &openbeta_at(1, OPENBETA_FILE)).await;
    let server = server_pool(&pool);
    let [north, south] = [301, 302].map(|id| format!("osm/relation/{id}"));
    let [north, south] = [id_of(&pool, &north).await, id_of(&pool, &south).await];
    let (pack, reader) = same(&server, &north).await;
    assert_eq!(counts(&pack), (2, 1, 0));
    // The other area is only around, with its hazard.
    let around = |id: &str| pack.around.iter().any(|(other, _)| other.to_string() == id);
    assert!(around(&south) && !around(&north));
    for (source, what, item) in [
        (FAR_WALL, WhatText::Area, "area"),
        ("osm/node/200", WhatText::Route, "route"),
    ] {
        let text = answer(&reader, what, id_of(&pool, source).await);
        let answer: Value = serde_json::from_str(&text.unwrap()).unwrap();
        let paths = answer[item]["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 2);
        // USA, Kentucky and the region are above both.
        let sides: Vec<_> = paths.iter().map(|path| &path[3]["name"]).collect();
        assert!(sides.contains(&&json!("North")) && sides.contains(&&json!("South")));
        assert!(paths.iter().any(|path| path[3]["has_hazards"] == true));
    }

    // From the region, the climb is there once.
    let region = region_id(&pool, 0).await;
    let (pack, _) = same(&server, &region).await;
    assert_eq!(counts(&pack), (7, 6, 0));
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_photo_with_a_climb_from_another_area(pool: PgPool) {
    let copies = folder("a_photo_with_a_climb_from_another_area");
    let mut data = example();
    for (key, value) in [
        ("wikimedia_commons", "File:Made-up Wall.jpg"),
        ("wikimedia_commons:path", "0.9,0.9|0.9,0.1"),
    ] {
        tag(&mut data.0, (Node, 200), key, value);
    }
    let server = import_example(&pool, &data).await;
    copied(&pool, &REGIONS[0], &copies).await;
    let (pack, reader) = same(&server, &id_of(&pool, FAR_WALL).await).await;
    assert_eq!(counts(&pack), (1, 1, 1));
    let photo: Value = serde_json::from_str(&reader.photo("Made-up Wall.jpg").unwrap()).unwrap();
    assert_eq!(photo["photo"]["lines"].as_array().unwrap().len(), 3);
    // `same` has checked that the reader does not answer for what is around.
    let long = id_of(&pool, "osm/relation/101").await;
    assert!(pack.around.iter().any(|(id, _)| id.to_string() == long));
    assert_eq!(reader.route(&long), None);
    // The other photo of "Long" is not needed.
    assert_eq!(reader.photo("Long, from below.jpg"), None);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn climbs_with_objects_that_are_gone(pool: PgPool) {
    both(&pool).await;
    let region = region_id(&pool, 0).await;
    let server = server_pool(&pool);
    let (before, _) = same(&server, &region).await;
    // A pitch, the point of the line "With a Point", and a climb with a single object.
    let gone = [(Way, 11), (Node, 1), (Node, 200)];
    let mut answer = osm(2);
    for id in &gone {
        answer.elements.remove(id).unwrap();
        answer.details.remove(id).unwrap();
    }
    imported(&pool, &answer).await;
    let (pack, reader) = same(&server, &region).await;
    let (areas, climbs, _) = counts(&before);
    assert_eq!(counts(&pack), (areas, climbs - 1, 0));
    for (kind, id) in gone {
        let mut objects = pack.osm.iter();
        assert!(!objects.any(|object| (object.kind.read(), object.id) == (Some(kind), id)));
    }
    let long = reader.route(&id_of(&pool, "osm/relation/101").await);
    assert!(long.unwrap().contains(r#""pitches_may_be_missing":true"#));

    // The climb that is gone still has an answer online, but it is in no pack.
    let id = id_of(&pool, "osm/node/200").await;
    let reply = get(&server, &format!("/v1/routes/{id}")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(!pack.inside.iter().any(|(other, _)| other.to_string() == id));
    assert_eq!(reader.route(&id), None);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn photos_without_a_current_copy(pool: PgPool) {
    let server = lana(&pool).await;
    openbeta_imported_in(&pool, &REGIONS[1], &second_openbeta(1)).await;
    let region = region_id(&pool, 1).await;
    // No copy at all.
    let (pack, _) = same(&server, &region).await;
    assert_eq!(counts(&pack), (4, 12, 4));
    assert!(pack.photos.iter().all(|photo| photo.copy.is_none()));

    // One copy is of an older version, as after a download that failed.
    copied(&pool, &REGIONS[1], &folder("photos_without_a_current_copy")).await;
    import_lana_photos(&pool, |answer| {
        answer.fetched_at += 60;
        replace_photo(answer, "North Overhangs base.jpg");
    })
    .await;
    let (pack, _) = same(&server, &region).await;
    let without: Vec<&str> = pack
        .photos
        .iter()
        .filter(|photo| photo.copy.is_none())
        .map(|photo| photo.file.as_str())
        .collect();
    assert_eq!(
        (without, pack.photos.len()),
        (vec!["North Overhangs base.jpg"], 4)
    );
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_climb_with_many_paths(pool: PgPool) {
    let server = both(&pool).await;
    let left = id_of(&pool, "osm/way/13").await;
    let far_wall = id_of(&pool, FAR_WALL).await;
    execute(
        &pool,
        "WITH new AS (
             INSERT INTO climbing_id (what) SELECT 'area' FROM generate_series(1, 12) RETURNING id
         ), top AS (
             INSERT INTO tree_link (child, parent, is_placed) SELECT id, $2::uuid, true FROM new
         )
         INSERT INTO tree_link (child, parent, is_placed) SELECT $1::uuid, id, true FROM new",
        &[&left, &far_wall],
    )
    .await;
    // An area without anything above it is the last parent.
    execute(
        &pool,
        "INSERT INTO tree_link (child, parent, is_placed) VALUES ($1::uuid, NULL, true)",
        &[&far_wall],
    )
    .await;
    // Without the crags: the new areas have no objects, so they are not in the pack, and the
    // climb in them does not count there. The imports never make such areas.
    let (_, reader) = same_answers(&server, &far_wall).await;
    let answer: Value = serde_json::from_str(&reader.route(&left).unwrap()).unwrap();
    assert_eq!(answer["route"]["paths"].as_array().unwrap().len(), 10);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn an_old_id_that_leads_to_another_old_id(pool: PgPool) {
    let server = both(&pool).await;
    let current = id_of(&pool, "osm/way/13").await;
    let old = id_of(&pool, &format!("openbeta/climb/{}", climb(1))).await;
    execute(
        &pool,
        "WITH new AS (INSERT INTO climbing_id (what) VALUES ('route') RETURNING id),
              main AS (INSERT INTO source_link (source, id, is_main)
                       SELECT 'osm/node/999', id, true FROM new)
         INSERT INTO source_link (source, id, is_main) VALUES ('osm/node/999', $1::uuid, false)",
        &[&old],
    )
    .await;
    let older = id_of(&pool, "osm/node/999").await;
    let (pack, reader) = same(&server, &region_id(&pool, 0).await).await;
    let leads = |id: &str| {
        let mut old_ids = pack.old_ids.iter();
        let found = old_ids.find(|(old, _)| old.to_string() == id);
        found.map(|(_, current)| current.to_string())
    };
    assert_eq!(leads(&old), Some(current.clone()));
    assert_eq!(leads(&older), Some(current.clone()));
    assert_eq!(leads(&current), None);
    assert_eq!(reader.route(&older), reader.route(&current));
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn an_old_id_of_a_climb_without_objects(pool: PgPool) {
    let server = both(&pool).await;
    let old = id_of(&pool, &format!("openbeta/climb/{}", climb(1))).await;
    let current = id_of(&pool, "osm/way/13").await;
    // With its top, node 9. The imports take such a climb out of the tree. Here, it stays there,
    // so the server still lists it, and the pack does not.
    execute(
        &pool,
        "UPDATE osm_object SET missing_since = now() WHERE osm_id IN (13, 9)",
        &[],
    )
    .await;
    execute(
        &pool,
        "UPDATE openbeta_object SET missing_since = now() WHERE uuid = $1::uuid",
        &[&climb(1)],
    )
    .await;
    let (pack, reader) = load(&server, &region_id(&pool, 0).await).await;
    assert!(!pack.inside.iter().any(|(id, _)| id.to_string() == current));
    assert!(!pack.old_ids.iter().any(|(id, _)| id.to_string() == old));
    assert_eq!((reader.route(&old), reader.route(&current)), (None, None));
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_loop_in_the_tree(pool: PgPool) {
    let server = both(&pool).await;
    let region = region_id(&pool, 0).await;
    let wall = id_of(&pool, MADE_UP_WALL).await;
    execute(
        &pool,
        "INSERT INTO tree_link (child, parent, is_placed) VALUES ($1::uuid, $2::uuid, true)",
        &[&region, &wall],
    )
    .await;
    let (whole, _) = same(&server, &region).await;
    // From inside the loop, the same is below it.
    let (part, _) = same(&server, &wall).await;
    assert_eq!(counts(&whole), (5, 6, 0));
    assert_eq!(counts(&part), counts(&whole));
}

// ---------- What the reader does not answer ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn only_what_is_inside_has_an_answer(pool: PgPool) {
    let server = both(&pool).await;
    let region = region_id(&pool, 0).await;
    let (_, reader) = load(&server, &region).await;
    let [usa, kentucky, _] = region_path();
    let climb = id_of(&pool, "osm/way/13").await;
    for id in [
        &id_of(&pool, &usa).await,
        &id_of(&pool, &kentucky).await,
        &climb,
        "x",
        "",
        "00000000-0000-4000-8000-000000000002",
    ] {
        assert_eq!(reader.area(id), None, "{id}");
    }
    assert_eq!(reader.route(&region), None);
    assert!(reader.route(&climb).is_some());
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn two_packs_of_the_same_data(pool: PgPool) {
    let server = made_up(&pool, &folder("two_packs_of_the_same_data")).await;
    let address = format!("/v1/packs/{}", region_id(&pool, 0).await);
    let first = get(&server, &address).await.text;
    assert!(first.starts_with(r#"{"format":1,"license":{"name":"ODbL-1.0","#));
    assert!(first.contains("© OpenStreetMap contributors") && first.contains(r#""OpenBeta""#));
    // The rows are in another place in the table.
    for query in [
        "UPDATE osm_object SET version = version WHERE osm_id % 2 = 0",
        "UPDATE tree_link SET is_placed = is_placed WHERE wall_order IS NULL",
        "UPDATE source_link SET is_main = is_main WHERE is_main",
        "UPDATE photo_link SET file = file WHERE file LIKE 'L%'",
    ] {
        execute(&pool, query, &[]).await;
    }
    assert_eq!(get(&server, &address).await.text, first);
}

// ---------- The requests ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn the_ids_of_packs(pool: PgPool) {
    let server = both(&pool).await;
    let route = id_of(&pool, "osm/way/13").await;
    for id in [
        "x",
        "%FF",
        "",
        "00000000-0000-4000-8000-000000000002",
        &route,
    ] {
        let reply = get(&server, &format!("/v1/packs/{id}")).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{id}");
        assert_eq!(reply.text, r#"{"error":"not found"}"#);
    }
    // OpenBeta's "Long Wall" is a part of nothing, but "Made-up Wall" can take it over.
    let wall = id_of(&pool, MADE_UP_WALL).await;
    let old = id_of(&pool, &openbeta_area(&crag(1))).await;
    execute(
        &pool,
        "INSERT INTO source_link (source, id, is_main)
         SELECT source, $2::uuid, false FROM source_link WHERE id = $1::uuid AND is_main",
        &[&old, &wall],
    )
    .await;
    let (pack, _) = load(&server, &old).await;
    assert_eq!(pack.area.to_string(), wall);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn an_area_that_is_too_large(pool: PgPool) {
    let server = both(&pool).await;
    let far_wall = id_of(&pool, FAR_WALL).await;
    // With the climb that it has, this is one too many.
    execute(
        &pool,
        "WITH new AS (
             INSERT INTO climbing_id (what) SELECT 'route' FROM generate_series(1, 10000)
             RETURNING id
         )
         INSERT INTO tree_link (child, parent, is_placed) SELECT id, $1::uuid, true FROM new",
        &[&far_wall],
    )
    .await;
    let address = format!("/v1/packs/{far_wall}");
    let reply = get(&server, &address).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.text, r#"{"error":"the area is too large"}"#);

    execute(
        &pool,
        "DELETE FROM tree_link WHERE child = (
             SELECT child FROM tree_link t WHERE parent = $1::uuid AND NOT EXISTS (
                 SELECT FROM source_link s WHERE s.id = t.child
             ) LIMIT 1
         )",
        &[&far_wall],
    )
    .await;
    assert_eq!(get(&server, &address).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_pack_is_compressed_if_the_client_accepts_it(pool: PgPool) {
    let server = both(&pool).await;
    let address = format!("/v1/packs/{}", region_id(&pool, 0).await);
    let pack = async |encoding: Option<&str>| {
        let headers: Vec<(&str, &str)> = encoding
            .map(|e| ("accept-encoding", e))
            .into_iter()
            .collect();
        let reply = request_with(&server, Folders::none(), Method::GET, &address, &headers).await;
        assert_eq!(reply.status, StatusCode::OK);
        assert_eq!(reply.headers["content-type"], "application/json");
        assert_eq!(reply.headers["vary"], "accept-encoding");
        assert_eq!(reply.headers["access-control-allow-origin"], "*");
        reply
    };
    let plain = pack(None).await;
    assert!(!plain.headers.contains_key("content-encoding"));
    let refused = pack(Some("gzip;q=0")).await;
    assert!(!refused.headers.contains_key("content-encoding"));
    assert_eq!(refused.text, plain.text);
    let compressed = pack(Some("br, gzip")).await;
    assert_eq!(compressed.headers["content-encoding"], "gzip");
    assert!(compressed.bytes.len() * 2 < plain.bytes.len());
    let text = std::io::read_to_string(GzDecoder::new(&*compressed.bytes)).unwrap();
    assert_eq!(text, plain.text);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn images_are_sent_while_their_photo_can_be_shown(pool: PgPool) {
    let copies = folder("images_are_sent_while_their_photo_can_be_shown");
    let server = lana_with_tree(&pool, &copies).await;
    let image = async |name: &str| {
        let address = format!("/v1/images/{name}");
        let folders = Folders {
            photos: &copies,
            ..Folders::none()
        };
        request_with(&server, folders, Method::GET, &address, &[]).await
    };
    let names: Vec<(String, String)> =
        sqlx::query_as("SELECT file, name FROM photo_copy ORDER BY file")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(names.len(), 4);
    for (_, name) in &names {
        let reply = image(name).await;
        assert_eq!(reply.status, StatusCode::OK);
        assert_eq!(reply.headers["content-type"], "image/jpeg");
        assert_eq!(reply.bytes, fs::read(copies.join(name)).unwrap());
    }
    // A file that is there, but that no photo has.
    fs::write(copies.join("secret.jpg"), b"x").unwrap();
    let up = format!("..%2F{}", copies.file_name().unwrap().display());
    for name in [
        "unknown.jpg",
        "secret.jpg",
        "%00",
        "%FF",
        "",
        "../Cargo.toml",
        "..%2FCargo.toml",
        &format!("{up}%2F{}", names[0].1),
    ] {
        let reply = image(name).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{name}");
    }

    // No climb has a line on this photo any more, and later one has again.
    let (_, squirrel) = names
        .iter()
        .find(|(file, _)| file.starts_with("Red Squirrel"))
        .unwrap();
    let mut answer = overpass::read(LANA_CLIMBS).unwrap();
    for element in answer.elements.values_mut() {
        let is_squirrel = element
            .tags
            .values()
            .any(|tag| tag.contains("Red_Squirrel") || tag.contains("Red Squirrel climbing"));
        if is_squirrel {
            element
                .tags
                .retain(|key, _| !key.starts_with("wikimedia_commons"));
        }
    }
    imported_in(&pool, &REGIONS[1], &answer).await;
    assert_eq!(image(squirrel).await.status, StatusCode::NOT_FOUND);
    imported_in(&pool, &REGIONS[1], &overpass::read(LANA_CLIMBS).unwrap()).await;
    assert_eq!(image(squirrel).await.status, StatusCode::OK);

    // One photo is gone, one has lost its author, and one was replaced.
    import_lana_photos(&pool, |answer| {
        answer.fetched_at += 60;
        answer
            .photos
            .retain(|photo| !photo.file.starts_with("The Box"));
        answer.missing.push("The Box at Lana.jpg".to_string());
        for photo in &mut answer.photos {
            if photo.file.starts_with("Otter") {
                photo.photo.metadata.remove("Artist").unwrap();
            }
        }
        replace_photo(answer, "North Overhangs base.jpg");
    })
    .await;
    for (file, name) in &names {
        let status = image(name).await.status;
        let expected = if file.starts_with("Red Squirrel") {
            StatusCode::OK
        } else {
            StatusCode::NOT_FOUND
        };
        assert_eq!(status, expected, "{file}");
    }

    // The row is there, but not its file.
    fs::remove_file(copies.join(squirrel)).unwrap();
    let reply = image(squirrel).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(reply.text, r#"{"error":"internal error"}"#);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn the_real_climbs_of_lana_are_in_a_crag(pool: PgPool) {
    let server = lana_with_tree(&pool, &folder("the_real_climbs_of_lana_are_in_a_crag")).await;
    let (_, reader) = load(&server, &region_id(&pool, 1).await).await;
    let answer: Value =
        serde_json::from_str(&reader.route(&id_of(&pool, shared::THE_BOX).await).unwrap()).unwrap();
    let path = answer["route"]["paths"][0].as_array().unwrap();
    assert_eq!(path.last().unwrap()["name"], NORTH_OVERHANGS);
    // USA, Vermont, Central Vermont and the region are above it.
    assert_eq!(path.len(), 5);
    assert_eq!(answer["route"]["photos"].as_array().unwrap().len(), 2);
}
