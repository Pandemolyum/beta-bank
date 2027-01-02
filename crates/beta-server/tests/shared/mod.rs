//! What the tests of the requests share: requests without a network port, and the data.

// Each test file uses only a part of this module.
#![allow(dead_code)]

#[path = "../../../beta-ingest/tests/common/mod.rs"]
pub mod common;

use std::path::Path;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use beta_core::osm_join::OsmId;
use beta_core::photo::CommonsFile;
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_ingest::commons::{CommonsAnswer, Image, StoredPhoto};
use beta_ingest::commons_store;
use beta_ingest::copies;
use beta_ingest::http::FetchedImage;
use beta_ingest::map;
use beta_ingest::overpass::{self, Answer};
use beta_ingest::region::{REGIONS, Region};
use beta_server::{MapFolder, PhotoFolder};
use common::{
    LANA_CLIMBS, MAP_FILE, OPENBETA_FILE, add, add_member, at, climb, file, import_lana_photos,
    imported, imported_in, links, main_id, map_info, openbeta_area, openbeta_at, openbeta_imported,
    seconds,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub const MADE_UP_WALL: &str = "osm/relation/102";

// ---------- Requests ----------

/// With the settings of the real server.
pub fn server_pool(pool: &PgPool) -> PgPool {
    beta_server::pool(pool.connect_options().as_ref().clone())
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// Empty for an image.
    pub text: String,
    pub bytes: Vec<u8>,
}

pub async fn request(server: &PgPool, method: Method, address: &str) -> Reply {
    request_with(server, Folders::none(), method, address, &[]).await
}

/// Where the server finds its files.
#[derive(Clone, Copy)]
pub struct Folders<'a> {
    pub photos: &'a Path,
    pub maps: &'a Path,
}

impl Folders<'_> {
    pub fn none() -> Folders<'static> {
        let none = Path::new("no folder");
        Folders {
            photos: none,
            maps: none,
        }
    }
}

pub async fn request_with(
    server: &PgPool,
    folders: Folders<'_>,
    method: Method,
    address: &str,
    headers: &[(&str, &str)],
) -> Reply {
    request_to(&router(server, folders), method, address, headers).await
}

/// A new server, which has no index of the search yet.
pub fn router(server: &PgPool, folders: Folders<'_>) -> Router {
    let photos = PhotoFolder(folders.photos.to_path_buf());
    let maps = MapFolder(folders.maps.to_path_buf());
    beta_server::router(server.clone(), photos, maps)
}

/// Several requests to the same server share its index of the search.
pub async fn request_to(
    router: &Router,
    method: Method,
    address: &str,
    headers: &[(&str, &str)],
) -> Reply {
    let mut request = Request::builder().method(method).uri(address);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap().to_vec();
    Reply {
        status: parts.status,
        headers: parts.headers,
        text: String::from_utf8(bytes.clone()).unwrap_or_default(),
        bytes,
    }
}

// ---------- Data ----------

/// `import.json`, and a crag without a link that has one climb.
pub fn osm(day: u32) -> Answer {
    let mut answer = at(day, file());
    add(&mut answer, (Node, 200), "route_bottom", &[]);
    add(&mut answer, (Relation, 201), "crag", &[]);
    name(&mut answer, (Relation, 201), "Far Wall");
    add_member(&mut answer, (Relation, 201), (Node, 200));
    answer
}

pub fn name(answer: &mut Answer, id: OsmId, name: &str) {
    tag(answer, id, "name", name);
}

pub fn tag(answer: &mut Answer, id: OsmId, key: &str, value: &str) {
    let element = answer.elements.get_mut(&id).unwrap();
    element.tags.insert(key.to_string(), value.to_string());
}

pub async fn both(pool: &PgPool) -> PgPool {
    imported(pool, &osm(1)).await;
    openbeta_imported(pool, &openbeta_at(1, OPENBETA_FILE)).await;
    server_pool(pool)
}

pub async fn id_of(pool: &PgPool, source: &str) -> String {
    main_id(&links(pool).await, source)
}

/// The ID of the area of a region.
pub async fn region_id(pool: &PgPool, region: usize) -> String {
    let path = REGIONS[region].openbeta_path;
    id_of(pool, &openbeta_area(path.last().unwrap())).await
}

/// The app uses the same files in its tests.
pub const API_FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/api/");

/// Made-up data for `fixtures/api/`, with each part of the screens that Red River
/// Gorge does not have.
pub fn example() -> (Answer, String, CommonsAnswer) {
    let mut answer = osm(1);
    let made_up_wall = (Relation, 102);
    tag(
        &mut answer,
        made_up_wall,
        "climbing:hazard:loose_rock",
        "yes",
    );
    for (key, value) in [
        ("climbing:grade:yds_class", "5.9"),
        ("climbing:bolts", "8"),
        ("climbing:anchor", "bolted"),
        ("climbing:hazard:unstable_anchor", "yes"),
        ("climbing:hazard:long_runout", "8"),
    ] {
        tag(&mut answer, (Relation, 101), key, value);
    }
    tag(
        &mut answer,
        (Way, 11),
        "climbing:hazard:missing_anchor",
        "yes",
    );
    add(&mut answer, (Node, 202), "route_bottom", &[]);
    name(&mut answer, (Node, 202), "Nobody Graded This");
    add_member(&mut answer, made_up_wall, (Node, 202));
    name(&mut answer, (Node, 200), "Far Climb");
    add(&mut answer, (Relation, 203), "crag", &[]);
    name(&mut answer, (Relation, 203), "Empty Wall");
    // The upper part of both lines is the same.
    for (id, key, value) in [
        (
            (Relation, 101),
            "wikimedia_commons",
            "File:Made-up_Wall.jpg",
        ),
        (
            (Relation, 101),
            "wikimedia_commons:path",
            "0.2,0.9|0.4,0.6B|0.5,0.4P:|0.5,0.2S|0.5,0.05A",
        ),
        (
            (Relation, 101),
            "wikimedia_commons:2",
            "File:Long, from below.jpg",
        ),
        (
            (Relation, 101),
            "wikimedia_commons:2:path",
            "0.3,0.95|0.6,0.1",
        ),
        ((Way, 14), "wikimedia_commons", "File:made-up Wall.jpg"),
        (
            (Way, 14),
            "wikimedia_commons:path",
            "0.8,0.9|0.7,0.75X|0.6,0.6U|0.5,0.4|0.5,0.2|0.5,0.05",
        ),
    ] {
        tag(&mut answer, id, key, value);
    }
    let photos = CommonsAnswer {
        fetched_at: seconds(1),
        photos: vec![
            photo("Made-up Wall.jpg", "2025-12-01T10:00:00Z", (4000, 3000)),
            // After the last edit of "Long".
            photo("Long, from below.jpg", "2026-01-03T10:00:00Z", (1500, 2000)),
        ],
        missing: Vec::new(),
    };

    let mut openbeta: Value = serde_json::from_str(OPENBETA_FILE).unwrap();
    let areas = openbeta["data"]["bulkAreas"].as_array_mut().unwrap();
    let mut climbs = areas
        .iter_mut()
        .flat_map(|area| area["climbs"].as_array_mut().unwrap());
    let long = climbs.find(|c| c["uuid"] == *climb(4)).unwrap();
    long["name"] = json!("The Long (closed)");
    long["safety"] = json!("R");
    long["fa"] = json!("Somebody, 1999");
    long["content"]["description"] = json!("Follow the crack.\nThen go left.");
    (answer, openbeta.to_string(), photos)
}

/// Imports what [`example`] returns, without copies of the photos.
pub async fn import_example(
    pool: &PgPool,
    (osm, openbeta, photos): &(Answer, String, CommonsAnswer),
) -> PgPool {
    imported(pool, osm).await;
    openbeta_imported(pool, &openbeta_at(1, openbeta)).await;
    commons_store::import(pool, &REGIONS[0], photos)
        .await
        .unwrap();
    server_pool(pool)
}

/// The addresses don't exist.
pub fn photo(file: &str, uploaded_at: &str, (width, height): (u32, u32)) -> StoredPhoto {
    let mut widths: Vec<u32> = [960, 1920, 3840].map(|w| width.min(w)).into();
    widths.dedup();
    let page = file.replace(' ', "_");
    let images = widths.into_iter().map(|image| Image {
        width: image,
        height: height * image / width,
        url: format!("https://thumb.wikimedia.org/made-up/{image}px-{page}"),
    });
    let metadata = [
        ("Artist", r#"<a href="//example.org">Nobody &amp; Sons</a>"#),
        ("LicenseShortName", "CC BY-SA 4.0"),
        (
            "LicenseUrl",
            "https://creativecommons.org/licenses/by-sa/4.0",
        ),
    ];
    StoredPhoto {
        file: file.to_string(),
        photo: CommonsFile {
            title: format!("File:{file}"),
            timestamp: uploaded_at.to_string(),
            width,
            height,
            metadata: metadata
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .into(),
        },
        images: images.collect(),
    }
}

/// Puts a number in place of each of our IDs, in the order of the main objects. So
/// the links between the files stay.
pub async fn with_numbers(pool: &PgPool, answer: &Value) -> Value {
    let mut text = answer.to_string();
    let links = links(pool).await.into_iter();
    let mains = links.filter(|(_, is_main)| *is_main);
    for (number, ((_, id), _)) in (1..).zip(mains) {
        text = text.replace(&id, &format!("00000000-0000-0000-0000-{number:012}"));
    }
    serde_json::from_str(&text).unwrap()
}

// ---------- Copies of the photos ----------

/// Made-up copies of all photos of a region. The content is the address of the image, and
/// not an image.
pub async fn copied(pool: &PgPool, region: &Region, folder: &Path) {
    let wanted = copies::wanted(pool, region, folder).await.unwrap();
    let saved = copies::save_all(&wanted, folder, |url| {
        Ok(FetchedImage {
            content_type: "image/jpeg".to_string(),
            bytes: url.as_bytes().to_vec(),
        })
    });
    copies::store(pool, &saved.unwrap().copies).await.unwrap();
}

// ---------- Map files ----------

/// The small map file as that of this region. Returns its name.
pub async fn map_stored(pool: &PgPool, region: &Region, folder: &Path) -> String {
    let file = Path::new(MAP_FILE);
    let stored = map::store(pool, region, file, &map_info(), folder).await;
    stored.unwrap().name
}

// ---------- Falls of Lana ----------

pub const THE_BOX: &str = "osm/way/1076870451";
pub const BASE: &str = "/v1/photos/North%20Overhangs%20base.jpg";

/// The real climbs and photos of Falls of Lana.
pub async fn lana(pool: &PgPool) -> PgPool {
    imported_in(pool, &REGIONS[1], &overpass::read(LANA_CLIMBS).unwrap()).await;
    import_lana_photos(pool, |_| {}).await;
    server_pool(pool)
}
