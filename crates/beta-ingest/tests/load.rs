//! Tests of `beta-db`, with a database. They are here because they need an import.
//! Run them with `npm run test:db`.
//!
//! The answers are `import.json` and `openbeta.json`.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::AreaRecord;
use beta_core::openbeta::{read_area, read_climb};
use beta_core::osm::{self, OsmRecord};
use beta_core::osm_join::{OsmId, What, join, objects};
use beta_core::route::RouteRecord;
use beta_core::source::OsmKind::{Node, Relation, Way};
use beta_core::source::{OpenBetaKind, Source};
use beta_core::source_match::match_sources;
use beta_db::load::{Loaded, areas, resolve, routes};
use beta_db::photo::{climbs_on, photos};
use beta_db::tree::{Above, Step, above, children, climb_counts, start};
use beta_ingest::commons::{self, CommonsAnswer};
use beta_ingest::commons_store;
use beta_ingest::openbeta::OpenBetaAnswer;
use beta_ingest::overpass::{self, Answer};
use beta_ingest::region::REGIONS;
use common::{
    OPENBETA_FILE, add, at, climb, crag, file, imported, imported_in, links, main_id,
    openbeta_area, openbeta_at, openbeta_imported, region_path, time,
};
use sqlx::PgPool;
use sqlx::types::Uuid;

/// "Long" is a relation. Its pitches are the ways 12 and 11, in this order.
const LONG: &str = "osm/relation/101";

// ---------- Helpers ----------

fn openbeta(day: u32) -> OpenBetaAnswer {
    openbeta_at(day, OPENBETA_FILE)
}

fn openbeta_climb(number: u32) -> Source {
    Source::OpenBeta(OpenBetaKind::Climb, climb(number))
}

fn openbeta_without(day: u32, number: u32) -> OpenBetaAnswer {
    let mut answer = openbeta(day);
    answer.climbs.retain(|object| object.uuid != climb(number));
    answer
}

fn without(mut answer: Answer, ids: &[OsmId]) -> Answer {
    for id in ids {
        answer.elements.remove(id).unwrap();
        answer.details.remove(id).unwrap();
    }
    answer
}

async fn both(pool: &PgPool) {
    imported(pool, &at(1, file())).await;
    openbeta_imported(pool, &openbeta(1)).await;
}

/// The ID with this main object.
async fn id_of(pool: &PgPool, source: &str) -> Uuid {
    main_id(&links(pool).await, source).parse().unwrap()
}

async fn load_routes(pool: &PgPool, ids: &[Uuid]) -> Vec<Loaded<beta_core::route::Route>> {
    routes(&mut pool.acquire().await.unwrap(), ids)
        .await
        .unwrap()
}

/// The climb with this main object, also if it is another name.
async fn route(pool: &PgPool, source: &str) -> Loaded<beta_core::route::Route> {
    let id = id_of(pool, source).await;
    let mut routes = load_routes(pool, &[id]).await;
    assert_eq!(routes.len(), 1, "{source}");
    routes.remove(0)
}

async fn resolved(pool: &PgPool, id: Uuid, what: What) -> Option<Uuid> {
    let mut db = pool.acquire().await.unwrap();
    resolve(&mut db, id, what).await.unwrap()
}

async fn load_above(pool: &PgPool, id: Uuid) -> Above {
    above(&mut pool.acquire().await.unwrap(), id).await.unwrap()
}

fn sources(route: &beta_core::route::Route) -> Vec<String> {
    let records = route.records().iter();
    records.map(|r| r.info.source.to_string()).collect()
}

async fn execute(pool: &PgPool, sql: &'static str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

/// Areas with the numbers 1 to 98, and a climb with the number 99.
async fn made_up_ids(pool: &PgPool) {
    execute(
        pool,
        "INSERT INTO climbing_id (id, what)
         SELECT lpad(to_hex(n), 32, '0')::uuid, CASE n WHEN 99 THEN 'route' ELSE 'area' END
         FROM generate_series(1, 99) n",
    )
    .await;
}

/// Child and parent, with the numbers of [`made_up_ids`].
async fn made_up_link(pool: &PgPool, child: u128, parent: Option<u128>) {
    sqlx::query("INSERT INTO tree_link (child, parent, is_placed) VALUES ($1, $2, true)")
        .bind(Uuid::from_u128(child))
        .bind(parent.map(Uuid::from_u128))
        .execute(pool)
        .await
        .unwrap();
}

// ---------- The same as in the import ----------

/// The records that the whole region gives, by the main object of their ID.
struct Expected {
    routes: BTreeMap<Source, Vec<RouteRecord>>,
    areas: BTreeMap<Source, Vec<AreaRecord>>,
}

/// Without the parents, which the tree replaces.
fn expected(osm: &Answer, openbeta: &OpenBetaAnswer, day: u32) -> Expected {
    let mut found = Expected {
        routes: BTreeMap::new(),
        areas: BTreeMap::new(),
    };
    let groups = join(&osm.elements).groups;
    for group in &groups {
        let main = Source::Osm(group.main.0, group.main.1);
        for object in objects(group, &osm.elements) {
            match osm::read(&object, &osm.data_time) {
                Some(OsmRecord::Route(record)) => {
                    found.routes.entry(main.clone()).or_default().push(record);
                }
                Some(OsmRecord::Area(record)) => {
                    found.areas.entry(main.clone()).or_default().push(record);
                }
                None => panic!("{main} has an object without a record"),
            }
        }
    }
    let matches = match_sources(&groups, &osm.elements, &openbeta.areas, &openbeta.climbs);
    let main = |pairs: &[(OsmId, String)], kind: OpenBetaKind, uuid: &str| {
        let osm = pairs.iter().find(|(_, other)| other == uuid);
        osm.map_or(
            Source::OpenBeta(kind, uuid.to_string()),
            |((kind, id), _)| Source::Osm(*kind, *id),
        )
    };
    for object in &openbeta.climbs {
        let main = main(&matches.climbs, OpenBetaKind::Climb, &object.uuid);
        let record = read_climb(object, &time(day));
        found.routes.entry(main).or_default().push(record);
    }
    for object in openbeta.above.iter().chain(&openbeta.areas) {
        let main = main(&matches.areas, OpenBetaKind::Area, &object.uuid);
        let record = read_area(object, &time(day));
        found.areas.entry(main).or_default().push(record);
    }
    for record in found.routes.values_mut().flatten() {
        record.parents.clear();
    }
    for record in found.areas.values_mut().flatten() {
        record.parents.clear();
    }
    found
}

/// Loads all climbs and all areas, each kind in one call.
async fn check_all(pool: &PgPool, expected: &Expected) {
    let links = links(pool).await;
    let id = |source: &Source| -> Uuid { main_id(&links, &source.to_string()).parse().unwrap() };
    let mut db = pool.acquire().await.unwrap();

    let ids: Vec<Uuid> = expected.routes.keys().map(id).collect();
    let loaded = routes(&mut db, &ids).await.unwrap();
    assert_eq!(loaded.len(), ids.len());
    for ((loaded, id), (main, records)) in loaded.iter().zip(&ids).zip(&expected.routes) {
        assert_eq!(loaded.item.id(), id.to_string());
        assert!(loaded.missing_since.is_empty());
        let mut found = loaded.item.records().to_vec();
        found.iter_mut().for_each(|record| record.parents.clear());
        assert_eq!(&found, records, "{main}");
    }

    let ids: Vec<Uuid> = expected.areas.keys().map(id).collect();
    let loaded = areas(&mut db, &ids).await.unwrap();
    assert_eq!(loaded.len(), ids.len());
    for (loaded, (main, records)) in loaded.iter().zip(&expected.areas) {
        let mut found = loaded.item.records().to_vec();
        found.iter_mut().for_each(|record| record.parents.clear());
        assert_eq!(&found, records, "{main}");
    }
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn records_are_those_of_the_import(pool: PgPool) {
    both(&pool).await;
    let expected = expected(&at(1, file()), &openbeta(1), 1);
    assert_eq!((expected.routes.len(), expected.areas.len()), (5, 6));
    let long = &expected.routes[&Source::Osm(Relation, 101)];
    assert_eq!((long.len(), long[0].pitches.len()), (2, 2));
    check_all(&pool, &expected).await;
}

/// Relations with pitches in many forms.
#[sqlx::test]
#[ignore = "needs a database"]
async fn pitches_are_those_of_the_import(pool: PgPool) {
    let mut answer = at(1, file());
    let mut relation = |id: u64, name: &str, members: &[OsmId]| {
        add(&mut answer, (Relation, id), "route", &[]);
        let element = answer.elements.get_mut(&(Relation, id)).unwrap();
        element.tags.insert("name".into(), name.into());
        element.members = members.to_vec();
        let details = answer.details.get_mut(&(Relation, id)).unwrap();
        details.roles = vec![String::new(); members.len()];
    };
    // Shares a pitch with "Long", and has it twice.
    relation(110, "Shared", &[(Way, 12), (Way, 60), (Way, 12)]);
    // One line is not in the answer.
    relation(111, "Unread", &[(Way, 61), (Way, 999)]);
    // One member is a crag, one is a point, and one is a relation with pitches.
    relation(
        112,
        "Mixed",
        &[(Way, 62), (Node, 70), (Way, 63), (Relation, 110)],
    );
    relation(113, "Empty", &[]);
    for (id, climbing, nodes) in [
        (60, "route", [80, 81]),
        (61, "route", [82, 83]),
        (62, "crag", [84, 85]),
        (63, "route", [86, 87]),
    ] {
        add(&mut answer, (Way, id), climbing, &nodes);
    }
    // A bottom point of a pitch, and a point that is only a member.
    add(&mut answer, (Node, 86), "route_bottom", &[]);
    add(&mut answer, (Node, 70), "route_bottom", &[]);
    imported(&pool, &answer).await;
    openbeta_imported(&pool, &openbeta(1)).await;

    let expected = expected(&answer, &openbeta(1), 1);
    let record = |id: u64| &expected.routes[&Source::Osm(Relation, id)][0];
    let pitches = |id: u64| -> Vec<String> {
        let pitches = record(id).pitches.iter();
        pitches
            .map(|pitch| pitch.info.as_ref().unwrap().source.to_string())
            .collect()
    };
    assert_eq!(pitches(110), ["osm/way/12", "osm/way/60"]);
    assert!(record(111).pitches_may_be_missing);
    assert_eq!(pitches(112), ["osm/way/63"]);
    assert!(!record(112).pitches_may_be_missing);
    assert!(pitches(113).is_empty());
    check_all(&pool, &expected).await;

    // Another import that changes nothing keeps it that way.
    imported(&pool, &answer).await;
    check_all(&pool, &expected).await;
}

// ---------- Following IDs ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_id_is_followed_to_the_end(pool: PgPool) {
    both(&pool).await;
    let left = id_of(&pool, "osm/way/13").await;
    let other_name = id_of(&pool, &openbeta_climb(1).to_string()).await;
    assert_ne!(left, other_name);
    assert_eq!(resolved(&pool, other_name, What::Route).await, Some(left));
    assert_eq!(resolved(&pool, left, What::Route).await, Some(left));

    // Two steps.
    let right = id_of(&pool, "osm/way/14").await;
    execute(
        &pool,
        "INSERT INTO source_link (source, id, is_main)
         SELECT 'osm/way/13', id, false FROM source_link
         WHERE source = 'osm/way/14' AND is_main",
    )
    .await;
    assert_eq!(resolved(&pool, other_name, What::Route).await, Some(right));

    // Two IDs that lead to each other.
    execute(
        &pool,
        "INSERT INTO source_link (source, id, is_main)
         SELECT 'osm/way/14', id, false FROM source_link
         WHERE source = 'osm/way/13' AND is_main",
    )
    .await;
    for start in [left, right, other_name] {
        let end = resolved(&pool, start, What::Route).await.unwrap();
        assert!([left, right].contains(&end));
    }
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_id_that_does_not_fit_leads_nowhere(pool: PgPool) {
    both(&pool).await;
    let area = id_of(&pool, "osm/relation/102").await;
    let route = id_of(&pool, LONG).await;
    assert_eq!(resolved(&pool, area, What::Area).await, Some(area));
    assert_eq!(resolved(&pool, area, What::Route).await, None);
    assert_eq!(resolved(&pool, route, What::Area).await, None);
    let unknown = Uuid::from_u128(1);
    assert_eq!(resolved(&pool, unknown, What::Route).await, None);
    assert!(load_routes(&pool, &[unknown, area]).await.is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn climbs_have_the_order_of_the_call(pool: PgPool) {
    both(&pool).await;
    let (left, right) = (
        id_of(&pool, "osm/way/13").await,
        id_of(&pool, "osm/way/14").await,
    );
    let names = async |ids: &[Uuid]| -> Vec<String> {
        let routes = load_routes(&pool, ids).await.into_iter();
        routes.map(|r| r.item.name().unwrap().to_string()).collect()
    };
    assert_eq!(names(&[left, right]).await, ["Left", "Right"]);
    assert_eq!(names(&[right, left]).await, ["Right", "Left"]);
    let unknown = Uuid::from_u128(1);
    assert_eq!(names(&[right, unknown, left]).await, ["Right", "Left"]);
    assert!(names(&[]).await.is_empty());
}

// ---------- Objects that are gone ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_pitch_that_is_gone_may_be_missing(pool: PgPool) {
    both(&pool).await;
    let before = route(&pool, LONG).await.item;
    assert_eq!(before.records()[0].pitches.len(), 2);
    assert!(!before.records()[0].pitches_may_be_missing);

    // The line has lost its climbing tag, and is still a member of the relation. The
    // other pitch gets a length, so that only the missing one is unknown.
    let mut answer = without(at(2, file()), &[(Way, 11)]);
    let pitch = answer.elements.get_mut(&(Way, 12)).unwrap();
    pitch.tags.insert("climbing:length".into(), "20".into());
    imported(&pool, &answer).await;
    let after = route(&pool, LONG).await;
    assert!(after.missing_since.is_empty());
    let record = &after.item.records()[0];
    let pitches: Vec<String> = record
        .pitches
        .iter()
        .map(|pitch| pitch.info.as_ref().unwrap().source.to_string())
        .collect();
    assert_eq!(pitches, ["osm/way/12"]);
    assert!(record.pitches_may_be_missing);
    assert_eq!(record.longest_pitch(), None);
    check_all(&pool, &expected(&answer, &openbeta(1), 1)).await;

    // It has its tag again.
    let mut answer = at(3, file());
    let pitch = answer.elements.get_mut(&(Way, 12)).unwrap();
    pitch.tags.insert("climbing:length".into(), "20".into());
    imported(&pool, &answer).await;
    let long = route(&pool, LONG).await.item;
    assert_eq!(long.records()[0].longest_pitch(), Some(30.0));
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn values_of_objects_that_are_gone_are_left_out(pool: PgPool) {
    both(&pool).await;
    let before = route(&pool, "osm/way/13").await.item;
    assert_eq!(before.other_names(), ["Left (closed)"]);
    assert_eq!(before.distinct_grades().len(), 1);

    openbeta_imported(&pool, &openbeta_without(2, 1)).await;
    // The link stays.
    let links = links(&pool).await;
    let id = main_id(&links, "osm/way/13");
    assert!(links.contains_key(&(openbeta_climb(1).to_string(), id)));

    let after = route(&pool, "osm/way/13").await;
    assert!(after.missing_since.is_empty());
    assert_eq!(sources(&after.item), ["osm/way/13", "osm/node/9"]);
    assert_eq!(after.item.name(), Some("Left"));
    assert!(after.item.other_names().is_empty());
    assert!(after.item.distinct_grades().is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_that_is_gone_keeps_everything(pool: PgPool) {
    both(&pool).await;
    // OpenBeta loses it first, and then OSM, with its pitches.
    openbeta_imported(&pool, &openbeta_without(2, 4)).await;
    let gone = [(Relation, 101), (Way, 11), (Way, 12)];
    imported(&pool, &without(at(3, file()), &gone)).await;

    let long = route(&pool, LONG).await;
    let other = openbeta_climb(4);
    assert_eq!(sources(&long.item), [LONG.to_string(), other.to_string()]);
    let record = &long.item.records()[0];
    assert_eq!(record.names.main.as_deref(), Some("Long"));
    assert_eq!(record.pitches.len(), 2);
    assert!(!record.pitches_may_be_missing);
    let mut expected: BTreeMap<Source, String> = gone
        .map(|(kind, id)| (Source::Osm(kind, id), time(3)))
        .into();
    expected.insert(other, time(2));
    assert_eq!(long.missing_since, expected);
    let id = id_of(&pool, LONG).await;
    let nothing = Above {
        is_placed: None,
        paths: vec![],
    };
    assert_eq!(load_above(&pool, id).await, nothing);

    // A current object is enough to leave out all others.
    openbeta_imported(&pool, &openbeta(4)).await;
    let own = route(&pool, &openbeta_climb(4).to_string()).await;
    assert_eq!(sources(&own.item), [openbeta_climb(4).to_string()]);
    assert!(own.missing_since.is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_pitch_has_its_own_sync_time(pool: PgPool) {
    imported(&pool, &at(1, file())).await;
    let times = async || -> (String, Vec<String>) {
        let long = route(&pool, LONG).await.item;
        let record = &long.records()[0];
        let pitches = record.pitches.iter();
        let pitches = pitches.map(|pitch| pitch.info.as_ref().unwrap().synced_at.clone());
        (record.info.synced_at.clone(), pitches.collect())
    };
    assert_eq!(times().await, (time(1), vec![time(1), time(1)]));

    // Without a position, a pitch is neither stored again nor gone.
    let mut answer = without(at(2, file()), &[(Way, 11)]);
    answer.without_position.push((Way, 11));
    imported(&pool, &answer).await;
    assert_eq!(times().await, (time(2), vec![time(2), time(1)]));

    // One pitch is gone before the climb.
    imported(&pool, &at(3, file())).await;
    imported(&pool, &without(at(4, file()), &[(Way, 11)])).await;
    let gone = [(Relation, 101), (Way, 11), (Way, 12)];
    imported(&pool, &without(at(5, file()), &gone)).await;
    assert_eq!(times().await, (time(4), vec![time(4), time(3)]));
    let missing = route(&pool, LONG).await.missing_since;
    let since = |id: OsmId| missing[&Source::Osm(id.0, id.1)].clone();
    assert_eq!(gone.map(since), [time(5), time(4), time(5)]);
}

/// Two climbs share a pitch that is gone. Only one of them is gone too.
#[sqlx::test]
#[ignore = "needs a database"]
async fn a_shared_pitch_is_only_in_the_climb_that_is_gone(pool: PgPool) {
    let mut answer = at(1, file());
    add(&mut answer, (Relation, 110), "route", &[]);
    let other = answer.elements.get_mut(&(Relation, 110)).unwrap();
    other.members = vec![(Way, 12)];
    let details = answer.details.get_mut(&(Relation, 110)).unwrap();
    details.roles = vec![String::new()];
    imported(&pool, &answer).await;
    answer = without(at(2, answer), &[(Relation, 110), (Way, 12)]);
    imported(&pool, &answer).await;

    let ids = [
        id_of(&pool, "osm/relation/110").await,
        id_of(&pool, LONG).await,
    ];
    // In one call, so that one climb could disturb the other.
    let routes = load_routes(&pool, &ids).await;
    let pitches: Vec<usize> = routes
        .iter()
        .map(|route| route.item.records()[0].pitches.len())
        .collect();
    assert_eq!(pitches, [1, 1]);
    let missing: Vec<usize> = routes.iter().map(|r| r.missing_since.len()).collect();
    assert_eq!(missing, [2, 0]);
    let may_be_missing: Vec<bool> = routes
        .iter()
        .map(|route| route.item.records()[0].pitches_may_be_missing)
        .collect();
    assert_eq!(may_be_missing, [false, true]);
    let left = &routes[1].item.records()[0].pitches[0];
    let left = left.info.as_ref().unwrap();
    assert_eq!(left.source, Source::Osm(Way, 11));
}

/// A mapper deletes a pitch, which also takes it out of the relation, and later the
/// whole climb.
#[sqlx::test]
#[ignore = "needs a database"]
async fn a_former_pitch_is_not_a_record_of_the_climb(pool: PgPool) {
    imported(&pool, &at(1, file())).await;
    let mut answer = without(at(2, file()), &[(Way, 11)]);
    let long = answer.elements.get_mut(&(Relation, 101)).unwrap();
    let index = long.members.iter().position(|id| *id == (Way, 11)).unwrap();
    long.members.remove(index);
    let details = answer.details.get_mut(&(Relation, 101)).unwrap();
    details.roles.remove(index);
    imported(&pool, &answer).await;
    let gone = [(Relation, 101), (Way, 12)];
    imported(&pool, &without(at(3, answer), &gone)).await;

    let long = route(&pool, LONG).await;
    assert!(!long.missing_since.is_empty());
    assert_eq!(sources(&long.item), [LONG]);
    let record = &long.item.records()[0];
    assert_eq!(record.pitches.len(), 1);
    assert!(!record.pitches_may_be_missing);
}

/// The pitch of a climb that is gone is still a pitch of another climb.
#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_that_is_gone_can_miss_a_current_pitch(pool: PgPool) {
    let mut answer = at(1, file());
    add(&mut answer, (Relation, 110), "route", &[]);
    let other = answer.elements.get_mut(&(Relation, 110)).unwrap();
    other.members = vec![(Way, 12)];
    let details = answer.details.get_mut(&(Relation, 110)).unwrap();
    details.roles = vec![String::new()];
    imported(&pool, &answer).await;
    imported(&pool, &without(at(2, answer), &[(Relation, 110)])).await;

    let other = route(&pool, "osm/relation/110").await;
    assert_eq!(other.missing_since.len(), 1);
    let record = &other.item.records()[0];
    assert!(record.pitches.is_empty());
    assert!(record.pitches_may_be_missing);
    let long = route(&pool, LONG).await.item;
    assert_eq!(long.records()[0].pitches.len(), 2);
    assert!(!long.records()[0].pitches_may_be_missing);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn an_object_that_is_not_joined_has_no_path(pool: PgPool) {
    let mut answer = at(1, file());
    add(&mut answer, (Node, 200), "route_bottom", &[]);
    add(&mut answer, (Node, 201), "route_bottom", &[]);
    imported(&pool, &answer).await;
    openbeta_imported(&pool, &openbeta(1)).await;
    let ids = [
        id_of(&pool, "osm/node/200").await,
        id_of(&pool, "osm/node/201").await,
    ];
    assert_eq!(load_above(&pool, ids[0]).await.is_placed, Some(false));

    // A top on no line, and an object without a position.
    let mut answer = without(at(2, answer), &[(Node, 201)]);
    answer.without_position.push((Node, 201));
    let top = answer.elements.get_mut(&(Node, 200)).unwrap();
    top.tags.insert("climbing".into(), "route_top".into());
    imported(&pool, &answer).await;
    for id in ids {
        assert_eq!(resolved(&pool, id, What::Route).await, Some(id));
        let routes = load_routes(&pool, &[id]).await;
        assert_eq!(routes[0].item.records().len(), 1);
        assert!(routes[0].missing_since.is_empty());
        let above = load_above(&pool, id).await;
        assert_eq!((above.is_placed, above.paths.len()), (None, 0));
    }
}

/// States that the imports never create.
#[sqlx::test]
#[ignore = "needs a database"]
async fn strange_links_do_not_break_a_climb(pool: PgPool) {
    imported(&pool, &at(1, file())).await;
    // The line of "With a Point" is gone, and its point is not.
    execute(
        &pool,
        "UPDATE osm_object SET missing_since = now() WHERE kind = 'way' AND osm_id = 15",
    )
    .await;
    let climb = route(&pool, "osm/way/15").await;
    assert_eq!(sources(&climb.item), ["osm/node/1"]);

    // An area in the ID of a climb.
    execute(
        &pool,
        "INSERT INTO source_link (source, id, is_main)
         SELECT 'osm/relation/102', id, false FROM source_link
         WHERE source = 'osm/way/14' AND is_main",
    )
    .await;
    let climb = route(&pool, "osm/way/14").await;
    assert_eq!(sources(&climb.item), ["osm/way/14", "osm/node/9"]);

    // Only the imports write this text.
    execute(
        &pool,
        "INSERT INTO source_link (source, id, is_main)
         SELECT 'other/1', id, false FROM source_link
         WHERE source = 'osm/way/14' AND is_main",
    )
    .await;
    let id = id_of(&pool, "osm/way/14").await;
    let mut db = pool.acquire().await.unwrap();
    let error = routes(&mut db, &[id]).await.unwrap_err();
    assert_eq!(error.to_string(), "unknown source: other/1");
}

// ---------- The tree ----------

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_path_goes_from_the_top_to_the_parent(pool: PgPool) {
    both(&pool).await;
    let long_wall = Source::OpenBeta(OpenBetaKind::Area, crag(1)).to_string();
    let path = beta_ingest::region::REGIONS[0].openbeta_path;
    let mut ids = Vec::new();
    for uuid in path {
        ids.push(id_of(&pool, &format!("openbeta/area/{uuid}")).await);
    }
    ids.push(id_of(&pool, &long_wall).await);
    ids.push(id_of(&pool, "osm/relation/102").await);
    let left = id_of(&pool, "osm/way/13").await;
    let steps: Vec<Step> = ids
        .iter()
        .map(|id| Step {
            id: *id,
            is_placed: true,
        })
        .collect();
    let expected = Above {
        is_placed: Some(true),
        paths: vec![steps],
    };
    assert_eq!(load_above(&pool, left).await, expected);
    let usa = Above {
        is_placed: Some(true),
        paths: vec![],
    };
    assert_eq!(load_above(&pool, ids[0]).await, usa);

    let mut db = pool.acquire().await.unwrap();
    let top = children(&mut db, None).await.unwrap();
    let top: Vec<_> = top.iter().map(|child| (child.id, child.what)).collect();
    assert_eq!(top, [(ids[0], What::Area)]);
    let climbs = children(&mut db, Some(ids[4])).await.unwrap();
    assert!(climbs.iter().all(|c| c.what == What::Route && c.is_placed));
    let orders: BTreeSet<Option<i64>> = climbs.iter().map(|child| child.wall_order).collect();
    assert_eq!(orders, [None, Some(0), Some(1), Some(2)].into());
    assert!(children(&mut db, Some(left)).await.unwrap().is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn at_most_ten_paths_are_given(pool: PgPool) {
    // A climb in 11 areas, all in one.
    let id = |number: u128| Uuid::from_u128(number);
    made_up_ids(&pool).await;
    execute(
        &pool,
        "INSERT INTO tree_link (child, parent, is_placed)
         SELECT lpad(to_hex(c), 32, '0')::uuid, lpad(to_hex(p), 32, '0')::uuid, c <> 12
         FROM (SELECT 99, n FROM generate_series(12, 2, -1) n
               UNION ALL SELECT n, 1 FROM generate_series(12, 2, -1) n
               UNION ALL SELECT 1, NULL) a (c, p)",
    )
    .await;
    let first = load_above(&pool, id(99)).await;
    let expected: Vec<Vec<Step>> = (2..12)
        .map(|area| {
            [1, area]
                .map(|number| Step {
                    id: id(number),
                    is_placed: true,
                })
                .to_vec()
        })
        .collect();
    assert_eq!(first.paths, expected);
    assert_eq!(load_above(&pool, id(99)).await, first);

    // Not placed is a property of the link to the area before it.
    execute(
        &pool,
        "DELETE FROM tree_link WHERE child = lpad(to_hex(99), 32, '0')::uuid
         AND parent <> lpad(to_hex(12), 32, '0')::uuid",
    )
    .await;
    let above = load_above(&pool, id(99)).await;
    assert_eq!(above.is_placed, Some(true));
    let are_placed: Vec<bool> = above.paths[0].iter().map(|step| step.is_placed).collect();
    assert_eq!(are_placed, [true, false]);

    // Two areas in a loop, one of which is also in the area at the top.
    execute(
        &pool,
        "INSERT INTO tree_link (child, parent, is_placed)
         SELECT lpad(to_hex(c), 32, '0')::uuid, lpad(to_hex(p), 32, '0')::uuid, true
         FROM (VALUES (12, 20), (20, 12)) a (c, p)",
    )
    .await;
    let above = load_above(&pool, id(99)).await;
    let paths: Vec<Vec<Uuid>> = above
        .paths
        .iter()
        .map(|path| path.iter().map(|step| step.id).collect())
        .collect();
    assert_eq!(paths, [[id(1), id(12)]]);
}

async fn counts(pool: &PgPool, parent: Option<Uuid>) -> BTreeMap<Uuid, i64> {
    let mut db = pool.acquire().await.unwrap();
    climb_counts(&mut db, parent).await.unwrap()
}

async fn load_start(pool: &PgPool) -> Option<Uuid> {
    start(&mut pool.acquire().await.unwrap()).await.unwrap()
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn climbs_are_counted_at_any_depth(pool: PgPool) {
    let mut answer = at(1, file());
    // A climb directly in the region, and an area without climbs.
    add(&mut answer, (Node, 200), "route_bottom", &[]);
    add(&mut answer, (Relation, 201), "crag", &[]);
    imported(&pool, &answer).await;
    openbeta_imported(&pool, &openbeta(1)).await;

    let [usa, kentucky, region] = region_path();
    let usa = id_of(&pool, &usa).await;
    let kentucky = id_of(&pool, &kentucky).await;
    let region = id_of(&pool, &region).await;
    let long_wall = id_of(&pool, &openbeta_area(&crag(1))).await;
    let other_wall = id_of(&pool, &openbeta_area(&crag(2))).await;
    let made_up_wall = id_of(&pool, "osm/relation/102").await;

    assert_eq!(counts(&pool, None).await, [(usa, 6)].into());
    assert_eq!(counts(&pool, Some(usa)).await, [(kentucky, 6)].into());
    let in_region = [(long_wall, 4), (other_wall, 1)].into();
    assert_eq!(counts(&pool, Some(region)).await, in_region);
    let in_long_wall = [(made_up_wall, 4)].into();
    assert_eq!(counts(&pool, Some(long_wall)).await, in_long_wall);
    assert!(counts(&pool, Some(made_up_wall)).await.is_empty());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn a_climb_is_counted_once_and_a_loop_ends(pool: PgPool) {
    made_up_ids(&pool).await;
    // The climb is in 3 and 4, which are both in 2. 5 is in 4, and 4 is in 5.
    for (child, parent) in [
        (1, None),
        (2, Some(1)),
        (3, Some(2)),
        (4, Some(2)),
        (5, Some(4)),
        (4, Some(5)),
        (99, Some(3)),
        (99, Some(4)),
    ] {
        made_up_link(&pool, child, parent).await;
    }
    let id = Uuid::from_u128;
    assert_eq!(counts(&pool, None).await, [(id(1), 1)].into());
    assert_eq!(counts(&pool, Some(id(1))).await, [(id(2), 1)].into());
    let both = [(id(3), 1), (id(4), 1)].into();
    assert_eq!(counts(&pool, Some(id(2))).await, both);
    assert_eq!(counts(&pool, Some(id(4))).await, [(id(5), 1)].into());
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_start_is_the_first_area_with_a_choice(pool: PgPool) {
    assert_eq!(load_start(&pool).await, None);
    both(&pool).await;
    let [_, kentucky, region] = region_path();
    let region = id_of(&pool, &region).await;
    assert_eq!(load_start(&pool).await, Some(region));

    // A second area in Kentucky.
    made_up_ids(&pool).await;
    let kentucky = id_of(&pool, &kentucky).await;
    made_up_link(&pool, 1, Some(kentucky.as_u128())).await;
    assert_eq!(load_start(&pool).await, Some(kentucky));

    // A second area at the top.
    made_up_link(&pool, 2, None).await;
    assert_eq!(load_start(&pool).await, None);
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn the_way_to_the_start_ends(pool: PgPool) {
    made_up_ids(&pool).await;
    let id = |number| Some(Uuid::from_u128(number));
    // A climb at the top is no start.
    made_up_link(&pool, 99, None).await;
    assert_eq!(load_start(&pool).await, None);
    execute(&pool, "DELETE FROM tree_link").await;

    // An area without anything, and then with one climb.
    made_up_link(&pool, 1, None).await;
    made_up_link(&pool, 2, Some(1)).await;
    assert_eq!(load_start(&pool).await, id(2));
    made_up_link(&pool, 99, Some(2)).await;
    assert_eq!(load_start(&pool).await, id(2));
    execute(&pool, "DELETE FROM tree_link WHERE parent IS NOT NULL").await;

    // A loop: 1, 2, 3, and 2 again.
    made_up_link(&pool, 2, Some(1)).await;
    made_up_link(&pool, 3, Some(2)).await;
    made_up_link(&pool, 2, Some(3)).await;
    assert_eq!(load_start(&pool).await, id(3));
}

// ---------- Photos ----------

const LANA: &str = include_str!("../../../fixtures/osm/falls-of-lana.json");
const LANA_PHOTOS: &str = include_str!("../../../fixtures/commons/falls-of-lana.json");

async fn import_photos(pool: &PgPool, answer: &CommonsAnswer) {
    commons_store::import(pool, &REGIONS[1], answer)
        .await
        .unwrap();
}

#[sqlx::test]
#[ignore = "needs a database"]
async fn photos_have_a_credit_and_their_climbs(pool: PgPool) {
    let climbs = overpass::read(LANA).unwrap();
    imported_in(&pool, &REGIONS[1], &climbs).await;
    let mut answer = commons::read(LANA_PHOTOS).unwrap();
    import_photos(&pool, &answer).await;
    let files = [
        "North Overhangs base.jpg",
        "The Box at Lana.jpg",
        "Old Name.jpg",
        "No Fields.jpg",
        "Unknown.jpg",
    ]
    .map(str::to_string);
    let mut db = pool.acquire().await.unwrap();
    let found = photos(&mut db, &files).await.unwrap();
    // One has no credit, and Commons never had the last one.
    let mut expected = files[..3].to_vec();
    expected.sort();
    assert_eq!(found.keys().cloned().collect::<Vec<_>>(), expected);
    let base = &found["North Overhangs base.jpg"];
    assert_eq!(base.photo.author, "Adamfranco");
    assert_eq!((base.photo.width, base.photo.height), (4554, 1618));
    let version = base.photo.info.version.as_deref();
    assert_eq!(version, Some("2025-07-07T16:59:03Z"));
    let sizes: Vec<(u32, u32)> = base.images.iter().map(|i| (i.width, i.height)).collect();
    assert_eq!(sizes, [(960, 341), (1920, 682), (3840, 1364)]);
    // The name that OSM uses.
    let source = &found["Old Name.jpg"].photo.info.source;
    assert_eq!(*source, Source::Commons("Old Name.jpg".to_string()));

    let on = climbs_on(&mut db, &files).await.unwrap();
    assert_eq!(on["North Overhangs base.jpg"].len(), 7);
    let the_box = id_of(&pool, "osm/way/1076870451").await;
    let left = id_of(&pool, "osm/way/1076927498").await;
    let both = BTreeSet::from([the_box, left]);
    let found: BTreeSet<Uuid> = on["The Box at Lana.jpg"].iter().copied().collect();
    assert_eq!(found, both);
    assert_eq!(on.len(), 2);

    // When the object with the line was last edited.
    let loaded = route(&pool, "osm/way/1076870451").await;
    let source = Source::Osm(Way, 1076870451);
    assert_eq!(loaded.edited_at[&source], "2026-11-12T16:15:58Z");
    assert_eq!(loaded.item.photos(), [&files[1], &files[0]]);

    answer.fetched_at += 1;
    answer.photos.retain(|photo| photo.file != files[1]);
    answer.missing.push(files[1].clone());
    import_photos(&pool, &answer).await;
    let found = photos(&mut db, &files[..2]).await.unwrap();
    assert_eq!(found.keys().collect::<Vec<_>>(), [&files[0]]);
}
