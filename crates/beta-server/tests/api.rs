//! Tests of the requests, with a database but without a network port. Run them
//! with `npm run test:db`.
//!
//! The answers are `import.json` and `openbeta.json` of `beta-ingest`.

#[path = "../../beta-ingest/tests/common/mod.rs"]
mod common;

use std::collections::BTreeSet;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use beta_core::osm_join::OsmId;
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_ingest::overpass::Answer;
use beta_server::{check, router};
use common::{
    OPENBETA_FILE, add, at, climb, crag, file, imported, links, main_id, openbeta_at,
    openbeta_imported,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const LEFT: &str = "osm/way/13";
const MADE_UP_WALL: &str = "osm/relation/102";

// ---------- Requests ----------

/// With the settings of the real server.
fn server_pool(pool: &PgPool) -> PgPool {
    beta_server::pool(pool.connect_options().as_ref().clone())
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    text: String,
}

async fn request(server: &PgPool, method: Method, address: &str) -> Reply {
    let request = Request::builder().method(method).uri(address);
    let request = request.body(Body::empty()).unwrap();
    let response = router(server.clone()).oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    Reply {
        status: parts.status,
        headers: parts.headers,
        text: String::from_utf8(body.to_vec()).unwrap(),
    }
}

/// A successful answer. Checks what every one of them must have.
async fn get(server: &PgPool, address: &str) -> Value {
    let reply = request(server, Method::GET, address).await;
    assert_eq!(reply.status, StatusCode::OK, "{address}: {}", reply.text);
    assert_eq!(reply.headers["content-type"], "application/json");
    assert_eq!(reply.headers["access-control-allow-origin"], "*");
    // The license comes first.
    assert!(reply.text.starts_with(r#"{"license":{"name":"ODbL-1.0","#));
    let answer: Value = serde_json::from_str(&reply.text).unwrap();
    assert_eq!(answer["license"], license());
    assert_eq!(answer["attribution"], attribution());
    for item in ["area", "route"] {
        let records = answer[item]["records"].as_array();
        for record in records.into_iter().flatten() {
            check_provenance(record);
        }
        assert!(records.is_none_or(|records| !records.is_empty()));
    }
    answer
}

fn license() -> Value {
    json!({ "name": "ODbL-1.0", "url": "https://opendatacommons.org/licenses/odbl/1-0/" })
}

fn attribution() -> Value {
    json!([
        {
            "text": "© OpenStreetMap contributors",
            "url": "https://www.openstreetmap.org/copyright"
        },
        { "text": "OpenBeta", "url": "https://openbeta.io/" }
    ])
}

fn check_provenance(record: &Value) {
    let text = |key: &str| record[key].as_str().unwrap();
    let source = text("source");
    let (url, license) = match source.split_once('/').unwrap() {
        ("osm", rest) => (format!("https://www.openstreetmap.org/{rest}"), "ODbL-1.0"),
        ("openbeta", rest) => (format!("https://openbeta.io/{rest}"), "CC0-1.0"),
        _ => panic!("unknown source: {source}"),
    };
    assert_eq!((text("source_url"), text("license")), (&*url, license));
    let time = text("synced_at");
    assert!(
        time.starts_with("2026-01-") && time.ends_with('Z'),
        "{time}"
    );
}

async fn check_error(server: &PgPool, method: Method, address: &str, status: u16, text: &str) {
    let reply = request(server, method, address).await;
    assert_eq!(reply.status.as_u16(), status, "{address}");
    assert_eq!(reply.headers["content-type"], "application/json");
    assert_eq!(reply.headers["access-control-allow-origin"], "*");
    assert_eq!(reply.text, format!(r#"{{"error":"{text}"}}"#), "{address}");
}

// ---------- Data ----------

/// `import.json`, and a crag without a link that has one climb.
fn osm(day: u32) -> Answer {
    let mut answer = at(day, file());
    add(&mut answer, (Node, 200), "route_bottom", &[]);
    add(&mut answer, (Relation, 201), "crag", &[]);
    name(&mut answer, (Relation, 201), "Far Wall");
    let crag = answer.elements.get_mut(&(Relation, 201)).unwrap();
    crag.members = vec![(Node, 200)];
    let details = answer.details.get_mut(&(Relation, 201)).unwrap();
    details.roles = vec![String::new()];
    answer
}

fn name(answer: &mut Answer, id: OsmId, name: &str) {
    tag(answer, id, "name", name);
}

fn tag(answer: &mut Answer, id: OsmId, key: &str, value: &str) {
    let element = answer.elements.get_mut(&id).unwrap();
    element.tags.insert(key.to_string(), value.to_string());
}

async fn both(pool: &PgPool) -> PgPool {
    imported(pool, &osm(1)).await;
    openbeta_imported(pool, &openbeta_at(1, OPENBETA_FILE)).await;
    server_pool(pool)
}

async fn id_of(pool: &PgPool, source: &str) -> String {
    main_id(&links(pool).await, source)
}

/// The texts of one field in a list.
fn all(list: &Value, key: &str) -> Vec<String> {
    let list = list.as_array().unwrap().iter();
    list.map(|entry| entry[key].as_str().unwrap_or("null").to_string())
        .collect()
}

// ---------- Walking down ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn every_climb_is_reached_from_the_top(pool: PgPool) {
    let server = both(&pool).await;
    let top = get(&server, "/v1/areas").await;
    assert_eq!(all(&top["areas"], "name"), ["USA"]);
    let mut next = all(&top["areas"], "id");
    let mut areas = BTreeSet::new();
    let mut climbs = BTreeSet::new();
    while let Some(id) = next.pop() {
        let answer = get(&server, &format!("/v1/areas/{id}")).await;
        assert_eq!(answer["area"]["id"], *id);
        next.extend(all(&answer["area"]["areas"], "id"));
        for climb in all(&answer["area"]["routes"], "id") {
            let route = get(&server, &format!("/v1/routes/{climb}")).await;
            assert_eq!(route["route"]["id"], *climb);
            // The last area in the path is the one that lists it.
            let path = &route["route"]["paths"][0];
            assert_eq!(all(path, "id").last(), Some(&id));
            assert!(climbs.insert(climb), "a climb is listed twice");
        }
        assert!(areas.insert(id), "an area is listed twice");
    }
    // USA, Kentucky, the region, two crags of OpenBeta and two of OSM. The climbs are
    // 4 of `import.json`, the one of "Far Wall", and one that only OpenBeta has.
    assert_eq!((areas.len(), climbs.len()), (7, 6));
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn lists_have_a_fixed_order(pool: PgPool) {
    let server = both(&pool).await;
    let region = beta_ingest::region::REGIONS[0].openbeta_path[2];
    let region = id_of(&pool, &format!("openbeta/area/{region}")).await;
    let region = get(&server, &format!("/v1/areas/{region}")).await;
    // By name, and what is not placed comes last.
    let areas = &region["area"]["areas"];
    assert_eq!(all(areas, "name"), ["Long Wall", "Other Wall", "Far Wall"]);
    assert_eq!(areas[1]["is_placed"], true);
    let far_wall = json!({
        "id": id_of(&pool, "osm/relation/201").await,
        "name": "Far Wall",
        "other_names": [],
        "kind": "crag",
        "place": { "latitude": 37.6, "longitude": -83.6, "what": "centre" },
        "is_placed": false,
        "climb_count": 1,
        // Its climb has no name.
        "first_climbs": [],
        "has_hazards": false
    });
    assert_eq!(areas[2], far_wall);

    // By the order along the wall. "Long" has none.
    let wall = id_of(&pool, MADE_UP_WALL).await;
    let wall = get(&server, &format!("/v1/areas/{wall}")).await;
    let names = all(&wall["area"]["routes"], "name");
    assert_eq!(names, ["Left", "Right", "With a Point", "Long"]);
}

// ---------- Whole answers ----------

/// The app uses the same files in its tests.
const API_FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/api/");

/// Made-up data for `fixtures/api/`, with each part of the screens that Red River
/// Gorge does not have.
fn example() -> (Answer, String) {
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
    let wall = answer.elements.get_mut(&made_up_wall).unwrap();
    wall.members.push((Node, 202));
    let details = answer.details.get_mut(&made_up_wall).unwrap();
    details.roles.push(String::new());
    name(&mut answer, (Node, 200), "Far Climb");
    add(&mut answer, (Relation, 203), "crag", &[]);
    name(&mut answer, (Relation, 203), "Empty Wall");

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
    (answer, openbeta.to_string())
}

/// Puts a number in place of each of our IDs, in the order of the main objects. So
/// the links between the files stay.
async fn with_numbers(pool: &PgPool, answer: &Value) -> Value {
    let mut text = answer.to_string();
    let links = links(pool).await.into_iter();
    let mains = links.filter(|(_, is_main)| *is_main);
    for (number, ((_, id), _)) in (1..).zip(mains) {
        text = text.replace(&id, &format!("00000000-0000-0000-0000-{number:012}"));
    }
    serde_json::from_str(&text).unwrap()
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn whole_answers_are_those_of_the_files(pool: PgPool) {
    let (osm, openbeta) = example();
    imported(&pool, &osm).await;
    openbeta_imported(&pool, &openbeta_at(1, &openbeta)).await;
    let server = server_pool(&pool);
    let region = beta_ingest::region::REGIONS[0].openbeta_path[2];
    for (file, address, source) in [
        ("areas.json", "/v1/areas", None),
        (
            "region.json",
            "/v1/areas/",
            Some(format!("openbeta/area/{region}")),
        ),
        (
            "long-wall.json",
            "/v1/areas/",
            Some(format!("openbeta/area/{}", crag(1))),
        ),
        ("crag.json", "/v1/areas/", Some(MADE_UP_WALL.to_string())),
        (
            "climb.json",
            "/v1/routes/",
            Some("osm/relation/101".to_string()),
        ),
    ] {
        let id = match source {
            Some(source) => id_of(&pool, &source).await,
            None => String::new(),
        };
        let answer = get(&server, &format!("{address}{id}")).await;
        let answer = with_numbers(&pool, &answer).await;
        let path = format!("{API_FILES}{file}");
        if std::env::var_os("BETA_WRITE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&answer).unwrap();
            std::fs::write(&path, text + "\n").unwrap();
        } else {
            let expected = std::fs::read_to_string(&path).unwrap();
            let expected: Value = serde_json::from_str(&expected).unwrap();
            assert_eq!(answer, expected, "{file}. See fixtures/README.md.");
        }
    }
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn an_area_that_is_not_placed_has_its_first_climbs(pool: PgPool) {
    let mut answer = osm(1);
    let names = ["delta", "Bravo", "Charlie", "Alpha"];
    // "Far Wall" already has one climb, which has no name.
    for (id, climb) in (210..).zip(names) {
        add(&mut answer, (Node, id), "route_bottom", &[]);
        name(&mut answer, (Node, id), climb);
        let wall = answer.elements.get_mut(&(Relation, 201)).unwrap();
        wall.members.push((Node, id));
        let details = answer.details.get_mut(&(Relation, 201)).unwrap();
        details.roles.push(String::new());
    }
    imported(&pool, &answer).await;
    openbeta_imported(&pool, &openbeta_at(1, OPENBETA_FILE)).await;
    let server = server_pool(&pool);

    let region = beta_ingest::region::REGIONS[0].openbeta_path[2];
    let region = id_of(&pool, &format!("openbeta/area/{region}")).await;
    let region = get(&server, &format!("/v1/areas/{region}")).await;
    let far_wall = &region["area"]["areas"][2];
    assert_eq!(far_wall["name"], "Far Wall");
    assert_eq!(far_wall["climb_count"], 5);
    let first = json!(["Alpha", "Bravo", "Charlie"]);
    assert_eq!(far_wall["first_climbs"], first);
    // Only for areas that are not placed.
    assert_eq!(region["area"]["areas"][0]["first_climbs"], json!([]));

    let id = id_of(&pool, "osm/relation/201").await;
    let own_page = get(&server, &format!("/v1/areas/{id}")).await;
    let expected = ["Alpha", "Bravo", "Charlie", "delta", "null"];
    assert_eq!(all(&own_page["area"]["routes"], "name"), expected);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn unreadable_values_and_strange_names_are_sent_as_they_are(pool: PgPool) {
    let mut answer = osm(1);
    name(&mut answer, (Way, 13), "<script>alert(1)</script>");
    tag(&mut answer, (Way, 13), "climbing:length", "0");
    imported(&pool, &answer).await;
    openbeta_imported(&pool, &openbeta_at(1, OPENBETA_FILE)).await;
    let server = server_pool(&pool);

    // `get` checks the content type.
    let id = id_of(&pool, LEFT).await;
    let route = get(&server, &format!("/v1/routes/{id}")).await;
    assert_eq!(route["route"]["name"], "<script>alert(1)</script>");
    let length = &route["route"]["records"][0]["length"];
    assert_eq!(
        (&length["text"], &length["metres"]),
        (&json!("0"), &json!(null))
    );

    let id = id_of(&pool, &format!("openbeta/climb/{}", climb(5))).await;
    let route = get(&server, &format!("/v1/routes/{id}")).await;
    let grade = json!({
        "system": "yds", "text": "not a grade", "is_readable": false, "uncertain": false
    });
    assert_eq!(route["route"]["records"][0]["grades"], json!([grade]));
}

// ---------- Places and other names ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_climb_in_an_area_that_is_not_placed(pool: PgPool) {
    let server = both(&pool).await;
    let id = id_of(&pool, "osm/node/200").await;
    let answer = get(&server, &format!("/v1/routes/{id}")).await;
    let route = &answer["route"];
    assert_eq!(
        (&route["is_placed"], &route["name"]),
        (&json!(true), &json!(null))
    );
    let path = route["paths"][0].as_array().unwrap();
    let steps: Vec<_> = path.iter().map(|s| (&s["name"], &s["is_placed"])).collect();
    let (yes, no) = (json!(true), json!(false));
    let names = ["USA", "Kentucky", "Red River Gorge", "Far Wall"].map(|name| json!(name));
    let expected = [
        (&names[0], &yes),
        (&names[1], &yes),
        (&names[2], &yes),
        (&names[3], &no),
    ];
    assert_eq!(steps, expected);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn another_name_gives_the_id_that_counts(pool: PgPool) {
    let server = both(&pool).await;
    let id = id_of(&pool, LEFT).await;
    let other = id_of(&pool, &format!("openbeta/climb/{}", climb(1))).await;
    assert_ne!(id, other);
    let answer = get(&server, &format!("/v1/routes/{other}")).await;
    assert_eq!(answer["route"]["id"], *id);
    assert_eq!(answer, get(&server, &format!("/v1/routes/{id}")).await);
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_climb_that_is_gone_has_an_answer(pool: PgPool) {
    both(&pool).await;
    let mut answer = osm(2);
    answer.elements.remove(&(Node, 200)).unwrap();
    answer.details.remove(&(Node, 200)).unwrap();
    imported(&pool, &answer).await;
    let server = server_pool(&pool);
    let id = id_of(&pool, "osm/node/200").await;
    let answer = get(&server, &format!("/v1/routes/{id}")).await;
    let route = &answer["route"];
    assert_eq!(
        (&route["is_placed"], &route["paths"]),
        (&json!(null), &json!([]))
    );
    let record = &route["records"][0];
    assert_eq!(record["missing_since"], "2026-01-02T00:00:00Z");
    assert_eq!(record["synced_at"], "2026-01-01T00:00:00Z");
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_pitch_that_was_gone_first_has_its_own_times(pool: PgPool) {
    both(&pool).await;
    // First one pitch is gone, and then the climb with the other one.
    let mut answer = osm(2);
    for (day, gone) in [(2, &[(Way, 11)][..]), (3, &[(Relation, 101), (Way, 12)])] {
        for id in gone {
            answer.elements.remove(id).unwrap();
            answer.details.remove(id).unwrap();
        }
        answer = at(day, answer);
        imported(&pool, &answer).await;
    }
    let server = server_pool(&pool);
    let id = id_of(&pool, "osm/relation/101").await;
    let answer = get(&server, &format!("/v1/routes/{id}")).await;
    let record = &answer["route"]["records"][0];
    let time = |day: u32| json!(common::time(day));
    let times = |value: &Value| (value["synced_at"].clone(), value["missing_since"].clone());
    assert_eq!(times(record), (time(2), time(3)));
    let pitches = &record["pitches"];
    assert_eq!(all(pitches, "source"), ["osm/way/12", "osm/way/11"]);
    assert_eq!(times(&pitches[0]), (time(2), time(3)));
    assert_eq!(times(&pitches[1]), (time(1), time(2)));
}

// ---------- Errors ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn unknown_addresses_and_methods(pool: PgPool) {
    let server = both(&pool).await;
    let area = id_of(&pool, MADE_UP_WALL).await;
    let route = id_of(&pool, LEFT).await;
    // An ID that lost its object.
    let without_objects = "00000000-0000-4000-8000-000000000001";
    sqlx::query("INSERT INTO climbing_id (id, what) VALUES ($1::text::uuid, 'route')")
        .bind(without_objects)
        .execute(&pool)
        .await
        .unwrap();
    for address in [
        "/",
        "/v1",
        "/v2/areas",
        "/v1/areas/",
        "/v1/routes",
        "/v1/areas/x",
        "/v1/routes/x",
        // Not UTF-8.
        "/v1/areas/%FF",
        "/v1/areas/00000000-0000-4000-8000-000000000002",
        "/v1/routes/00000000-0000-4000-8000-000000000002",
        &format!("/v1/routes/{without_objects}"),
        &format!("/v1/routes/{area}"),
        &format!("/v1/areas/{route}"),
        &format!("/v1/areas/{area}/x"),
    ] {
        check_error(&server, Method::GET, address, 404, "not found").await;
    }
    check_error(&server, Method::POST, "/v1/other", 404, "not found").await;

    for address in ["/v1/areas", &format!("/v1/areas/{area}"), "/v1/routes/x"] {
        for method in [Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS] {
            check_error(&server, method, address, 405, "method not allowed").await;
        }
        let reply = request(&server, Method::POST, address).await;
        assert_eq!(reply.headers["allow"], "GET,HEAD");
    }
    let reply = request(&server, Method::HEAD, "/v1/areas").await;
    assert_eq!((reply.status, reply.text.as_str()), (StatusCode::OK, ""));
}

const UNAVAILABLE: &str = "the database is not available";

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_database_that_does_not_answer(pool: PgPool) {
    let server = both(&pool).await;
    // Another transaction holds the table for longer than a query may take.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE tree_link")
        .execute(&mut *tx)
        .await
        .unwrap();
    check_error(&server, Method::GET, "/v1/areas", 503, UNAVAILABLE).await;
    tx.rollback().await.unwrap();
    get(&server, "/v1/areas").await;

    // A lost connection.
    sqlx::query(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
         WHERE datname = current_database() AND pid <> pg_backend_pid()",
    )
    .execute(&pool)
    .await
    .unwrap();
    // The pool notices it, and connects again.
    get(&server, "/v1/areas").await;

    server.close().await;
    check_error(&server, Method::GET, "/v1/areas", 503, UNAVAILABLE).await;
}

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn a_fault_in_the_database(pool: PgPool) {
    let server = both(&pool).await;
    sqlx::query("DROP TABLE tree_link")
        .execute(&pool)
        .await
        .unwrap();
    let id = id_of(&pool, LEFT).await;
    for address in ["/v1/areas", &format!("/v1/routes/{id}")] {
        check_error(&server, Method::GET, address, 500, "internal error").await;
    }
}

// ---------- The connections ----------

#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]
#[ignore = "needs a database"]
async fn the_server_can_only_read(pool: PgPool) {
    let server = both(&pool).await;
    for write in [
        "DELETE FROM tree_link",
        "INSERT INTO climbing_id (what) VALUES ('route')",
        "CREATE TABLE new (id bigint)",
    ] {
        let error = sqlx::query(write).execute(&server).await.unwrap_err();
        let code = error.as_database_error().unwrap().code();
        // read_only_sql_transaction
        assert_eq!(code.as_deref(), Some("25006"), "{write}: {error}");
    }
    let limit: String = sqlx::query_scalar("SHOW statement_timeout")
        .fetch_one(&server)
        .await
        .unwrap();
    assert_eq!(limit, "5s");
}

#[sqlx::test(migrations = false)]
#[ignore = "needs a database"]
async fn the_start_checks_the_tree(pool: PgPool) {
    let server = server_pool(&pool);
    let error = check(&server).await.unwrap_err();
    assert!(error.to_string().contains("tree_link"), "{error}");

    beta_ingest::MIGRATOR.run(&pool).await.unwrap();
    assert!(!check(&server).await.unwrap());
    // OSM alone gives no tree.
    imported(&pool, &osm(1)).await;
    assert!(!check(&server).await.unwrap());
    assert_eq!(get(&server, "/v1/areas").await["areas"], json!([]));

    openbeta_imported(&pool, &openbeta_at(1, OPENBETA_FILE)).await;
    assert!(check(&server).await.unwrap());
}
