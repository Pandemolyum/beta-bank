//! Answers questions about areas and climbs, as JSON over HTTP.
//!
//! The design is in `docs/designs/phase-1c-read-api.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::HeaderValue;
use axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN;
use axum::middleware::map_response;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use beta_core::area::Area;
use beta_core::osm_join::What;
use beta_core::route::Route;
use beta_core::tree::list_key;
use beta_db::load::{self, Loaded, resolve};
use beta_db::tree::{self, Child, above, children, climb_counts, start};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

mod credit;
mod error;
mod json;

use error::Error;
use json::{Answer, AreaEntry, AreaJson, Content, RouteEntry, RouteJson};

const MAX_CONNECTIONS: u32 = 5;
/// How long a request waits for a connection.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long one query may take.
const STATEMENT_TIMEOUT: &str = "5s";
/// How many climbs an area that is not placed is listed with.
const FIRST_CLIMBS: usize = 3;

/// Connections that can only read. Connects with the first request.
pub fn pool(options: PgConnectOptions) -> PgPool {
    let options = options.options([
        ("default_transaction_read_only", "on"),
        ("statement_timeout", STATEMENT_TIMEOUT),
    ]);
    PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect_lazy_with(options)
}

/// Fails if the database does not answer or has no table `tree_link`. Returns false
/// if the table is empty.
pub async fn check(pool: &PgPool) -> Result<bool, beta_db::Error> {
    let has_tree = sqlx::query_scalar("SELECT EXISTS (SELECT FROM tree_link)");
    Ok(has_tree.fetch_one(pool).await?)
}

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/v1/areas", get(top_areas))
        .route("/v1/areas/{id}", get(area))
        .route("/v1/routes/{id}", get(route))
        .fallback(async || Error::NotFound)
        .method_not_allowed_fallback(async || Error::MethodNotAllowed)
        // After the fallbacks, so that errors have the header too.
        .layer(map_response(allow_every_origin))
        .with_state(pool)
}

/// Every web page may read the answers. That is right only as long as no answer
/// depends on a login.
async fn allow_every_origin(mut response: Response) -> Response {
    let every_origin = HeaderValue::from_static("*");
    let headers = response.headers_mut();
    headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, every_origin);
    response
}

type Id = Result<Path<String>, PathRejection>;

/// The areas with nothing above them.
async fn top_areas(State(pool): State<PgPool>) -> Result<Response, Error> {
    let mut tx = begin(&pool).await?;
    let children = children(&mut tx, None).await?;
    let areas = load_areas(&mut tx, child_ids(&children, What::Area)).await?;
    let counts = climb_counts(&mut tx, None).await?;
    let start = start(&mut tx).await?;
    tx.commit().await?;
    Ok(answer(Content::Areas {
        start: start.map(|id| id.to_string()),
        areas: area_entries(&children, &areas, &counts, &BTreeMap::new()),
    }))
}

async fn area(State(pool): State<PgPool>, id: Id) -> Result<Response, Error> {
    let id = read_id(id)?;
    let mut tx = begin(&pool).await?;
    let id = resolve(&mut tx, id, What::Area).await?;
    let id = id.ok_or(Error::NotFound)?;
    let above = above(&mut tx, id).await?;
    let children = children(&mut tx, Some(id)).await?;
    // The area itself, those above it and those in it, with one call.
    let steps = above.paths.iter().flatten().map(|step| step.id);
    let ids = [id].into_iter().chain(steps);
    let ids = ids.chain(child_ids(&children, What::Area));
    let areas = load_areas(&mut tx, ids).await?;
    let counts = climb_counts(&mut tx, Some(id)).await?;
    // What the areas that are not placed contain, because their names repeat. An area
    // without climbs is not in `counts`.
    let mut in_areas = BTreeMap::new();
    for child in &children {
        if child.what == What::Area && !child.is_placed && counts.contains_key(&child.id) {
            in_areas.insert(child.id, tree::children(&mut tx, Some(child.id)).await?);
        }
    }
    // The climbs of all these lists, with one call.
    let lists = [&children].into_iter().chain(in_areas.values());
    let route_ids: BTreeSet<Uuid> = lists.flat_map(|l| child_ids(l, What::Route)).collect();
    let route_ids: Vec<Uuid> = route_ids.into_iter().collect();
    let routes = load::routes(&mut tx, &route_ids).await?;
    tx.commit().await?;
    let first_climbs = in_areas
        .iter()
        .map(|(id, children)| (*id, first_names(children, &routes)))
        .collect();

    let loaded = areas.get(&id).ok_or(Error::NotFound)?;
    let area = AreaJson {
        id: loaded.item.id(),
        name: loaded.item.name(),
        other_names: loaded.item.other_names(),
        is_placed: above.is_placed,
        paths: json::paths(&above, &areas),
        records: json::area_records(loaded),
        areas: area_entries(&children, &areas, &counts, &first_climbs),
        routes: route_entries(&children, &routes),
    };
    Ok(answer(Content::Area { area }))
}

async fn route(State(pool): State<PgPool>, id: Id) -> Result<Response, Error> {
    let id = read_id(id)?;
    let mut tx = begin(&pool).await?;
    let id = resolve(&mut tx, id, What::Route).await?;
    let id = id.ok_or(Error::NotFound)?;
    let above = above(&mut tx, id).await?;
    let steps = above.paths.iter().flatten().map(|step| step.id);
    let areas = load_areas(&mut tx, steps).await?;
    let routes = load::routes(&mut tx, &[id]).await?;
    tx.commit().await?;

    let loaded = routes.first().ok_or(Error::NotFound)?;
    let route = RouteJson {
        id: loaded.item.id(),
        name: loaded.item.name(),
        other_names: loaded.item.other_names(),
        is_placed: above.is_placed,
        paths: json::paths(&above, &areas),
        grades: json::grades(&loaded.item),
        grades_conflict: loaded.item.grades_conflict(),
        may_be_closed: loaded.item.may_be_closed(),
        records: json::route_records(loaded),
    };
    Ok(answer(Content::Route { route }))
}

/// All queries of the transaction see the same state, also while an import runs.
async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, Error> {
    let begin = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";
    Ok(pool.begin_with(begin).await?)
}

/// Any text that is not a UUID is an ID that does not exist.
fn read_id(id: Id) -> Result<Uuid, Error> {
    let Path(id) = id.map_err(|_| Error::NotFound)?;
    Uuid::parse_str(&id).map_err(|_| Error::NotFound)
}

fn child_ids(children: &[Child], what: What) -> impl Iterator<Item = Uuid> {
    let children = children.iter().filter(move |child| child.what == what);
    children.map(|child| child.id)
}

async fn load_areas(
    db: &mut PgConnection,
    ids: impl Iterator<Item = Uuid>,
) -> Result<BTreeMap<Uuid, Loaded<Area>>, Error> {
    let mut ids: Vec<Uuid> = ids.collect();
    ids.sort();
    ids.dedup();
    let areas = load::areas(db, &ids).await?;
    let mut by_id = BTreeMap::new();
    for area in areas {
        let id = Uuid::parse_str(area.item.id())
            .map_err(|error| beta_db::Error::Data(error.to_string()))?;
        by_id.insert(id, area);
    }
    Ok(by_id)
}

/// The areas among `children`, in the order of a list.
fn area_entries<'a>(
    children: &[Child],
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
    counts: &BTreeMap<Uuid, i64>,
    first_climbs: &BTreeMap<Uuid, Vec<&'a str>>,
) -> Vec<AreaEntry<'a>> {
    let children = children.iter().filter(|child| child.what == What::Area);
    let mut found: Vec<(&Child, &Area)> = children
        .filter_map(|child| Some((child, &areas.get(&child.id)?.item)))
        .collect();
    found.sort_by_cached_key(|(child, area)| {
        list_key(child.is_placed, child.wall_order, area.name(), area.id())
    });
    let found = found.into_iter();
    found
        .map(|(child, area)| {
            let count = counts.get(&child.id).copied().unwrap_or_default();
            let first_climbs = first_climbs.get(&child.id).cloned().unwrap_or_default();
            json::area_entry(child, area, count, first_climbs)
        })
        .collect()
}

/// The climbs among `children`, in the order of a list.
fn route_entries<'a>(children: &[Child], routes: &'a [Loaded<Route>]) -> Vec<RouteEntry<'a>> {
    let by_id: BTreeMap<String, &Child> = children
        .iter()
        .map(|child| (child.id.to_string(), child))
        .collect();
    let mut found: Vec<(&Child, &Route)> = routes
        .iter()
        .filter_map(|route| Some((*by_id.get(route.item.id())?, &route.item)))
        .collect();
    found.sort_by_cached_key(|(child, route)| {
        list_key(child.is_placed, child.wall_order, route.name(), route.id())
    });
    let found = found.into_iter();
    found
        .map(|(child, route)| json::route_entry(child, route))
        .collect()
}

/// The names of the first climbs in the list of an area. Climbs without a name are
/// skipped.
fn first_names<'a>(children: &[Child], routes: &'a [Loaded<Route>]) -> Vec<&'a str> {
    let entries = route_entries(children, routes).into_iter();
    let names = entries.filter_map(|entry| entry.name);
    names.take(FIRST_CLIMBS).collect()
}

fn answer(content: Content) -> Response {
    Json(Answer::new(content)).into_response()
}
