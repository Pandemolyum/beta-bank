//! Tests of the map and its files. Run them with `npm run test:db`.

mod shared;

use std::fs;

use axum::http::{Method, StatusCode};
use beta_ingest::region::REGIONS;
use serde_json::{Value, json};
use shared::common::{MAP_FILE, folder};
use shared::{
    Folders, MADE_UP_WALL, Reply, both, id_of, map_stored, region_id, request, request_with,
    server_pool,
};
use sqlx::PgPool;

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn the_map_has_all_crags_and_files(pool: PgPool) {
    let empty = request(&server_pool(&pool), Method::GET, "/v1/map").await;
    let empty: Value = serde_json::from_str(&empty.text).unwrap();
    assert_eq!((&empty["crags"], &empty["maps"]), (&json!([]), &json!([])));

    let server = both(&pool).await;
    let name = map_stored(&pool, &REGIONS[0], &folder("the_map_has_all_crags")).await;
    let reply = request(&server, Method::GET, "/v1/map").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.headers["content-type"], "application/json");
    assert_eq!(reply.headers["vary"], "accept-encoding");
    let map: Value = serde_json::from_str(&reply.text).unwrap();
    assert_eq!(map["license"]["name"], "ODbL-1.0");
    assert_eq!(map["attribution"].as_array().unwrap().len(), 2);
    let expected = json!([{
        "name": name, "bytes": 66_515, "south": 37.6903, "west": -83.7103, "north": 37.7103,
        "east": -83.6903, "data_time": "2027-01-01T04:00:00Z"
    }]);
    assert_eq!(map["maps"], expected);

    let crags = map["crags"].as_array().unwrap();
    let ids: Vec<&str> = crags.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert!(ids.is_sorted());
    // Only contains areas, and climbs that are not sorted.
    let region = region_id(&pool, 0).await;
    assert!(!ids.contains(&region.as_str()));
    let wall = id_of(&pool, MADE_UP_WALL).await;
    let wall = crags.iter().find(|crag| crag["id"] == wall).unwrap();
    let above = wall["above"].as_array().unwrap();
    assert!(above.contains(&json!(region)));
    assert!(wall["place"]["latitude"].is_f64());
    assert!(wall["climb_count"].as_i64().unwrap() > 0);

    let gzip = &[("accept-encoding", "gzip")];
    let small = request_with(&server, Folders::none(), Method::GET, "/v1/map", gzip).await;
    assert_eq!(small.headers["content-encoding"], "gzip");
    assert!(small.bytes.len() < reply.bytes.len());
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_map_file_is_sent_whole_or_in_parts(pool: PgPool) {
    let maps = folder("a_map_file_is_sent_whole_or_in_parts");
    let name = map_stored(&pool, &REGIONS[0], &maps).await;
    let content = fs::read(MAP_FILE).unwrap();
    let server = server_pool(&pool);
    let get = async |name: &str, headers: &[(&str, &str)]| -> Reply {
        let address = format!("/v1/maps/{name}");
        let folders = Folders {
            maps: &maps,
            ..Folders::none()
        };
        request_with(&server, folders, Method::GET, &address, headers).await
    };

    let whole = get(&name, &[("accept-encoding", "gzip")]).await;
    assert_eq!(whole.status, StatusCode::OK);
    assert!(whole.bytes == content);
    assert_eq!(whole.headers["content-type"], "application/vnd.pmtiles");
    assert_eq!(whole.headers["content-length"], "66515");
    let forever = "public, max-age=31536000, immutable";
    assert_eq!(whole.headers["cache-control"], forever);
    assert_eq!(whole.headers["access-control-allow-origin"], "*");
    assert!(!whole.headers.contains_key("content-encoding"));

    let part = get(&name, &[("range", "bytes=0-126")]).await;
    assert_eq!(part.status, StatusCode::PARTIAL_CONTENT);
    assert!(part.bytes == content[..127]);
    assert_eq!(part.headers["content-range"], "bytes 0-126/66515");
    assert_eq!(part.headers["content-type"], "application/vnd.pmtiles");
    assert_eq!(part.headers["cache-control"], forever);
    let middle = get(&name, &[("range", "bytes=1000-1009")]).await;
    assert!(middle.bytes == content[1000..1010]);
    let after = get(&name, &[("range", "bytes=66515-66600")]).await;
    assert_eq!(after.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert!(!after.headers.contains_key("cache-control"));
    assert_eq!(after.headers["access-control-allow-origin"], "*");

    // A file that is there, but whose name is not that of a map.
    fs::write(maps.join("x.pmtiles"), b"x").unwrap();
    let missing = name.replace("red-river-gorge", "elsewhere");
    for name in [
        "x.pmtiles",
        "..%2Fx.pmtiles",
        "%00",
        &name.to_uppercase(),
        &missing,
    ] {
        let reply = get(name, &[]).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{name}");
        assert_eq!(reply.text, r#"{"error":"not found"}"#, "{name}");
        assert_eq!(reply.headers["content-type"], "application/json");
        assert!(!reply.headers.contains_key("cache-control"));
    }
}
