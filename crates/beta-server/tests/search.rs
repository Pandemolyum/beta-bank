//! Tests of the search, and that packs give the same results as the server. Run them with
//! `npm run test:db`.

mod shared;

use axum::Router;
use axum::http::{Method, StatusCode};
use beta_core::source::OsmKind::{Node, Relation};
use beta_ingest::region::REGIONS;
use beta_pack::reader::Reader;
use beta_pack::search::{Question, SearchIndex};
use serde_json::{Value, json};
use shared::common::{
    OPENBETA_FILE, add, add_member, at, imported, openbeta_area, openbeta_at, openbeta_imported,
    openbeta_imported_in, region_path, second_openbeta,
};
use shared::{
    Folders, MADE_UP_WALL, Reply, both, example, id_of, import_example, lana, name, osm, region_id,
    request_to, router, server_pool, tag,
};
use sqlx::PgPool;

async fn ask(router: &Router, question: &str) -> Reply {
    let address = format!("/v1/search?{question}");
    request_to(router, Method::GET, &address, &[]).await
}

async fn found(router: &Router, question: &str) -> Value {
    let reply = ask(router, question).await;
    assert_eq!(reply.status, StatusCode::OK, "{question}: {}", reply.text);
    let answer: Value = serde_json::from_str(&reply.text).unwrap();
    answer["search"].clone()
}

fn names(search: &Value, list: &str) -> Vec<String> {
    let items = search[list]["items"].as_array().unwrap().iter();
    let names = items.map(|item| {
        let name = item["climb"]["name"].as_str();
        let name = name.or(item["area"]["name"].as_str());
        name.unwrap_or("null").to_string()
    });
    names.collect()
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn the_answer_has_the_form_of_all_others(pool: PgPool) {
    let server = both(&pool).await;
    let router = router(&server, Folders::none());
    let reply = ask(&router, "q=long").await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.headers["content-type"], "application/json");
    assert_eq!(reply.headers["access-control-allow-origin"], "*");
    assert_eq!(reply.headers["vary"], "accept-encoding");
    let start = r#"{"license":{"name":"ODbL-1.0","#;
    assert!(reply.text.starts_with(start), "{}", reply.text);
    let answer: Value = serde_json::from_str(&reply.text).unwrap();
    assert_eq!(answer["attribution"].as_array().unwrap().len(), 2);

    let gzip = &[("accept-encoding", "gzip")];
    let small = request_to(&router, Method::GET, "/v1/search?q=long", gzip).await;
    assert_eq!(small.headers["content-encoding"], "gzip");
    assert!(small.bytes.len() < reply.bytes.len());
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_question_that_cannot_be_read(pool: PgPool) {
    let router = router(&server_pool(&pool), Folders::none());
    let long = format!("q={}", "x".repeat(101));
    for question in [
        "routes=yds:5.99:",
        "routes=hueco:V3:",
        "in=x",
        "without=x",
        "types=sprot",
        "topo=1",
        &long,
    ] {
        let reply = ask(&router, question).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{question}");
        assert_eq!(reply.headers["content-type"], "application/json");
        assert_eq!(reply.text, r#"{"error":"bad request"}"#, "{question}");
    }
}

/// For each area, the pack and the server must give the same texts.
async fn compare(pool: &PgPool, server: &PgPool, areas: &[String]) {
    let router = router(server, Folders::none());
    let mut all = 0;
    for area in areas {
        let id = id_of(pool, area).await;
        let pack = request_to(&router, Method::GET, &format!("/v1/packs/{id}"), &[]).await;
        assert_eq!(pack.status, StatusCode::OK, "{area}");
        let mut index = SearchIndex::default();
        Reader::new(&pack.text, "").unwrap().add_to(&mut index);
        for question in [
            "q=long",
            "q=lnog",
            "q=the+box",
            "q=wall&types=trad",
            "q=o",
            "routes=yds:5.6:5.9",
            "routes=french:5a:&types=sport,trad,top_rope",
            "boulders=hueco:V0:",
            "types=sport",
            "topo=true",
            "",
        ] {
            let question = format!("{question}&in={id}");
            let expected = ask(&router, &question).await.text;
            let found = index.answer(&Question::read(&question).unwrap()).unwrap();
            assert_eq!(found, expected, "{area}: {question}");
            let found: Value = serde_json::from_str(&found).unwrap();
            assert_eq!(found["search"]["in_area"]["id"], id);
            for list in ["areas", "climbs", "similar", "unclear"] {
                all += found["search"][list]["count"].as_u64().unwrap();
            }
        }
    }
    assert!(all > 20, "{all}");
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_pack_gives_the_results_of_the_server(pool: PgPool) {
    let server = import_example(&pool, &example()).await;
    let [top, state, region] = region_path();
    let wall = MADE_UP_WALL.to_string();
    compare(&pool, &server, &[top, state, region, wall]).await;
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_pack_of_real_climbs_gives_the_results_of_the_server(pool: PgPool) {
    let server = lana(&pool).await;
    openbeta_imported_in(&pool, &REGIONS[1], &second_openbeta(1)).await;
    let path = REGIONS[1].openbeta_path.iter();
    let areas: Vec<String> = path.map(|area| openbeta_area(area)).collect();
    compare(&pool, &server, &areas).await;
    let found = found(&router(&server, Folders::none()), "topo=true").await;
    assert!(found["climbs"]["count"].as_u64().unwrap() > 0);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn what_is_downloaded_can_be_left_out(pool: PgPool) {
    let server = both(&pool).await;
    let router = router(&server, Folders::none());
    assert_eq!(names(&found(&router, "q=long").await, "climbs"), ["Long"]);
    let wall = id_of(&pool, MADE_UP_WALL).await;
    let rest = found(&router, &format!("q=long&without={wall}")).await;
    assert_eq!(rest["climbs"]["count"], 0);
    assert_eq!(names(&rest, "areas"), ["Long Wall"]);
    let region = region_id(&pool, 0).await;
    let rest = found(&router, &format!("q=long&without={wall},{region}")).await;
    assert_eq!(rest["areas"]["count"], 0);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn an_import_is_found_without_a_new_start(pool: PgPool) {
    let server = both(&pool).await;
    let router = router(&server, Folders::none());
    assert_eq!(found(&router, "q=brand+new").await["climbs"]["count"], 0);

    let mut answer = at(2, osm(2));
    add(&mut answer, (Node, 210), "route_bottom", &[]);
    name(&mut answer, (Node, 210), "Brand New");
    tag(&mut answer, (Node, 210), "climbing:sport", "yes");
    add_member(&mut answer, (Relation, 102), (Node, 210));
    imported(&pool, &answer).await;
    let after = found(&router, "q=brand+new&types=sport").await;
    assert_eq!(names(&after, "climbs"), ["Brand New"]);
    assert_eq!(
        after["climbs"]["items"][0]["path"][1]["name"],
        "Made-up Wall"
    );
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn two_searches_at_the_same_time(pool: PgPool) {
    let server = both(&pool).await;
    let router = router(&server, Folders::none());
    let (one, two) = tokio::join!(found(&router, "q=long"), found(&router, "q=left"));
    assert_eq!(names(&one, "climbs"), ["Long"]);
    assert_eq!(names(&two, "climbs"), ["Left"]);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_database_without_an_import(pool: PgPool) {
    let router = router(&server_pool(&pool), Folders::none());
    let nothing = json!({ "count": 0, "items": [] });
    let expected = json!({
        "in_area": null, "areas": nothing, "climbs": nothing, "similar": nothing,
        "unclear": nothing
    });
    assert_eq!(found(&router, "q=long").await, expected);
    // OSM alone gives no tree.
    imported(&pool, &osm(1)).await;
    assert_eq!(found(&router, "q=long").await, expected);
    openbeta_imported(&pool, &openbeta_at(1, OPENBETA_FILE)).await;
    assert_eq!(names(&found(&router, "q=long").await, "climbs"), ["Long"]);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_database_that_does_not_answer(pool: PgPool) {
    let server = both(&pool).await;
    let router = router(&server, Folders::none());
    // Another transaction holds the table for longer than a query may take.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE tree_link")
        .execute(&mut *tx)
        .await
        .unwrap();
    let reply = ask(&router, "q=long").await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    tx.rollback().await.unwrap();
    assert_eq!(names(&found(&router, "q=long").await, "climbs"), ["Long"]);
}
