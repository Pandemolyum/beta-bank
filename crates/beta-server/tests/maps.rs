//! Tests of the map and its files. Run them with `npm run test:db`.

mod shared;

use std::fs;
use std::path::Path;

use axum::http::{Method, StatusCode};
use shared::common::{MAP_FILE, folder, map_info};
use shared::{Folders, Reply, request_with, server_pool};
use sqlx::PgPool;

use beta_ingest::map::store;
use beta_ingest::region::REGIONS;

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_map_file_is_sent_whole_or_in_parts(pool: PgPool) {
    let maps = folder("a_map_file_is_sent_whole_or_in_parts");
    let (file, info) = (Path::new(MAP_FILE), map_info());
    let stored = store(&pool, &REGIONS[0], file, &info, &maps).await;
    let name = stored.unwrap().name;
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
