//! Answers questions about areas and climbs, as JSON over HTTP.
//!
//! The design is in `docs/designs/phase-1c-read-api.md`, and that of the photos in
//! `docs/designs/phase-1f-topo-viewer.md`.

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
use beta_db::photo::{LoadedPhoto, climbs_on, photos};
use beta_db::tree::{self, Child, above, children, climb_counts, start};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

mod credit;
mod error;
mod json;

use error::Error;
use json::{Answer, AreaEntry, AreaJson, Content, PhotoJson, RouteEntry, RouteJson};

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

/// Fails if the database does not answer, or if a table does not exist. Returns false if
/// there is no tree.
pub async fn check(pool: &PgPool) -> Result<bool, beta_db::Error> {
    let has_tree = sqlx::query_scalar("SELECT EXISTS (SELECT FROM tree_link)");
    let has_tree = has_tree.fetch_one(pool).await?;
    // The newest tables. A database that has them also has all others.
    sqlx::query("SELECT FROM photo_link CROSS JOIN commons_photo LIMIT 0")
        .execute(pool)
        .await?;
    Ok(has_tree)
}

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/v1/areas", get(top_areas))
        .route("/v1/areas/{id}", get(area))
        .route("/v1/routes/{id}", get(route))
        .route("/v1/photos/{file}", get(photo))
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

/// The last part of an address: an ID, or the name of a file.
type Part = Result<Path<String>, PathRejection>;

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

async fn area(State(pool): State<PgPool>, id: Part) -> Result<Response, Error> {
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
    // In the order of the list, which has the climbs directly in the area.
    let listed = sorted_routes(&children, &routes).into_iter();
    let photos = Photos::load(&mut tx, files(listed.map(|(_, route)| route))).await?;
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
        photos: photos.json(),
    };
    Ok(answer(Content::Area { area }))
}

async fn route(State(pool): State<PgPool>, id: Part) -> Result<Response, Error> {
    let id = read_id(id)?;
    let mut tx = begin(&pool).await?;
    let id = resolve(&mut tx, id, What::Route).await?;
    let id = id.ok_or(Error::NotFound)?;
    let above = above(&mut tx, id).await?;
    let steps = above.paths.iter().flatten().map(|step| step.id);
    let areas = load_areas(&mut tx, steps).await?;
    let routes = load::routes(&mut tx, &[id]).await?;
    let photos = Photos::load(&mut tx, files(routes.iter())).await?;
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
        photos: photos.json(),
    };
    Ok(answer(Content::Route { route }))
}

/// A photo that no climb has a line on is unknown.
async fn photo(State(pool): State<PgPool>, file: Part) -> Result<Response, Error> {
    let Path(file) = file.map_err(|_| Error::NotFound)?;
    // PostgreSQL can't read such a text.
    if file.contains('\0') {
        return Err(Error::NotFound);
    }
    let mut tx = begin(&pool).await?;
    let photos = Photos::load(&mut tx, vec![file]).await?;
    tx.commit().await?;
    let mut photos = photos.json().into_iter();
    let photo = photos.find(|photo| !photo.lines.is_empty());
    let photo = photo.ok_or(Error::NotFound)?;
    Ok(answer(Content::Photo { photo }))
}

/// The files on which these climbs have a line, each once. A climb whose objects are all
/// gone has none.
fn files<'a>(routes: impl Iterator<Item = &'a Loaded<Route>>) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    let routes = routes.filter(|route| route.missing_since.is_empty());
    for file in routes.flat_map(|route| route.item.photos()) {
        if !files.iter().any(|other| other == file) {
            files.push(file.to_string());
        }
    }
    files
}

/// Photos with all climbs on them.
struct Photos {
    /// The order of the answer.
    files: Vec<String>,
    photos: BTreeMap<String, LoadedPhoto>,
    climbs_on: BTreeMap<String, Vec<Uuid>>,
    climbs: BTreeMap<String, Loaded<Route>>,
}

impl Photos {
    /// Uses the same number of queries for any number of files.
    async fn load(db: &mut PgConnection, files: Vec<String>) -> Result<Photos, Error> {
        let photos = photos(db, &files).await?;
        let climbs_on = climbs_on(db, &files).await?;
        let ids: BTreeSet<Uuid> = climbs_on.values().flatten().copied().collect();
        let ids: Vec<Uuid> = ids.into_iter().collect();
        let climbs = load::routes(db, &ids).await?.into_iter();
        Ok(Photos {
            files,
            photos,
            climbs_on,
            climbs: climbs
                .filter(|climb| climb.missing_since.is_empty())
                .map(|climb| (climb.item.id().to_string(), climb))
                .collect(),
        })
    }

    /// Photos that can't be shown are left out.
    fn json(&self) -> Vec<PhotoJson<'_>> {
        let photos = self.files.iter().filter_map(|file| {
            let climbs = self.climbs_on.get(file).into_iter().flatten();
            let climbs = climbs.filter_map(|id| self.climbs.get(&id.to_string()));
            Some(json::photo(file, self.photos.get(file)?, climbs))
        });
        photos.collect()
    }
}

/// All queries of the transaction see the same state, also while an import runs.
async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, Error> {
    let begin = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";
    Ok(pool.begin_with(begin).await?)
}

/// Any text that is not a UUID is an ID that does not exist.
fn read_id(id: Part) -> Result<Uuid, Error> {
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
    let found = sorted_routes(children, routes).into_iter();
    found
        .map(|(child, route)| json::route_entry(child, &route.item))
        .collect()
}

fn sorted_routes<'a, 'c>(
    children: &'c [Child],
    routes: &'a [Loaded<Route>],
) -> Vec<(&'c Child, &'a Loaded<Route>)> {
    let by_id: BTreeMap<String, &Child> = children
        .iter()
        .map(|child| (child.id.to_string(), child))
        .collect();
    let mut found: Vec<(&Child, &Loaded<Route>)> = routes
        .iter()
        .filter_map(|route| Some((*by_id.get(route.item.id())?, route)))
        .collect();
    found.sort_by_cached_key(|(child, route)| {
        let route = &route.item;
        list_key(child.is_placed, child.wall_order, route.name(), route.id())
    });
    found
}

/// The names of the first climbs in the list of an area. Climbs without a name are
/// skipped.
fn first_names<'a>(children: &[Child], routes: &'a [Loaded<Route>]) -> Vec<&'a str> {
    let entries = route_entries(children, routes).into_iter();
    let names = entries.filter_map(|entry| entry.climb.name);
    names.take(FIRST_CLIMBS).collect()
}

fn answer(content: Content) -> Response {
    Json(Answer::new(content)).into_response()
}
