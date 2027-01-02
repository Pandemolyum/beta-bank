//! Answers questions about areas and climbs, as JSON over HTTP.
//!
//! The design is in `docs/designs/phase-1c-read-api.md`, that of the photos in
//! `docs/designs/phase-1f-topo-viewer.md`, that of the packs in
//! `docs/designs/phase-2a-region-packs.md`, that of the map in
//! `docs/designs/phase-2c-map-view.md`, and that of the search in
//! `docs/designs/phase-2d-search-and-filters.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use axum::extract::rejection::PathRejection;
use axum::extract::{FromRef, Path, State};
use axum::http::HeaderValue;
use axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN;
use axum::middleware::map_response;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use beta_core::area::Area;
use beta_core::osm_join::What;
use beta_db::load::{self, Loaded, resolve};
use beta_db::photo::{climbs_on, photos};
use beta_db::tree::{above, children, climb_counts, start};
use beta_pack::answer::{self, AreaParts, Photos, areas_with_first_climbs, files, sorted_routes};
use beta_pack::tree::child_ids;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

mod error;
mod maps;
mod packs;
mod search;

use error::Error;
pub use maps::MapFolder;
pub use packs::PhotoFolder;
use search::SharedIndex;

const MAX_CONNECTIONS: u32 = 5;
/// How long a request waits for a connection.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long one query may take.
const STATEMENT_TIMEOUT: &str = "5s";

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
    sqlx::query(
        "SELECT FROM photo_link CROSS JOIN commons_photo CROSS JOIN photo_copy
         CROSS JOIN map_file LIMIT 0",
    )
    .execute(pool)
    .await?;
    Ok(has_tree)
}

/// Each request takes the part that it needs.
#[derive(Clone)]
struct AppState {
    pool: PgPool,
    photos: PhotoFolder,
    maps: MapFolder,
    index: SharedIndex,
}

impl FromRef<AppState> for PgPool {
    fn from_ref(state: &AppState) -> PgPool {
        state.pool.clone()
    }
}

impl FromRef<AppState> for PhotoFolder {
    fn from_ref(state: &AppState) -> PhotoFolder {
        state.photos.clone()
    }
}

impl FromRef<AppState> for MapFolder {
    fn from_ref(state: &AppState) -> MapFolder {
        state.maps.clone()
    }
}

impl FromRef<AppState> for SharedIndex {
    fn from_ref(state: &AppState) -> SharedIndex {
        state.index.clone()
    }
}

pub fn router(pool: PgPool, photos: PhotoFolder, maps: MapFolder) -> Router {
    let state = AppState {
        pool,
        photos,
        maps,
        // The first search makes it.
        index: SharedIndex::default(),
    };
    Router::new()
        .route("/v1/areas", get(top_areas))
        .route("/v1/areas/{id}", get(area))
        .route("/v1/routes/{id}", get(route))
        .route("/v1/photos/{file}", get(photo))
        .route("/v1/packs/{area}", get(packs::pack))
        .route("/v1/images/{name}", get(packs::image))
        .route("/v1/map", get(maps::map))
        .route("/v1/maps/{name}", get(maps::file))
        .route("/v1/search", get(search::search))
        .fallback(async || Error::NotFound)
        .method_not_allowed_fallback(async || Error::MethodNotAllowed)
        // After the fallbacks, so that errors have the header too.
        .layer(map_response(allow_every_origin))
        .with_state(state)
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
    let answer = answer::areas(start, &children, &areas, &counts);
    Ok(Json(answer).into_response())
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
    let mut in_areas = BTreeMap::new();
    for area in areas_with_first_climbs(&children, &counts) {
        in_areas.insert(area, beta_db::tree::children(&mut tx, Some(area)).await?);
    }
    // The climbs of all these lists, with one call.
    let lists = [&children].into_iter().chain(in_areas.values());
    let route_ids: BTreeSet<Uuid> = lists.flat_map(|l| child_ids(l, What::Route)).collect();
    let route_ids: Vec<Uuid> = route_ids.into_iter().collect();
    let routes = load::routes(&mut tx, &route_ids).await?;
    // In the order of the list, which has the climbs directly in the area.
    let listed = sorted_routes(&children, &routes).into_iter();
    let photos = load_photos(&mut tx, files(listed.map(|(_, route)| route))).await?;
    tx.commit().await?;
    let parts = AreaParts {
        id,
        above,
        children,
        areas,
        climb_counts: counts,
        in_areas,
        routes,
        photos,
    };
    let answer = answer::area(&parts).ok_or(Error::NotFound)?;
    Ok(Json(answer).into_response())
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
    let photos = load_photos(&mut tx, files(routes.iter())).await?;
    tx.commit().await?;
    let route = routes.first().ok_or(Error::NotFound)?;
    let answer = answer::route(route, &above, &areas, &photos);
    Ok(Json(answer).into_response())
}

/// A photo that no climb has a line on is unknown.
async fn photo(State(pool): State<PgPool>, file: Part) -> Result<Response, Error> {
    let file = read_text(file)?;
    let mut tx = begin(&pool).await?;
    let photos = load_photos(&mut tx, vec![file]).await?;
    tx.commit().await?;
    let answer = answer::photo(&photos).ok_or(Error::NotFound)?;
    Ok(Json(answer).into_response())
}

/// Uses the same number of queries for any number of files.
async fn load_photos(db: &mut PgConnection, files: Vec<String>) -> Result<Photos, Error> {
    let photos = photos(db, &files).await?;
    let climbs_on = climbs_on(db, &files).await?;
    let ids: BTreeSet<Uuid> = climbs_on.values().flatten().copied().collect();
    let ids: Vec<Uuid> = ids.into_iter().collect();
    let climbs = load::routes(db, &ids).await?;
    Ok(Photos::new(files, photos, climbs_on, climbs))
}

/// All queries of the transaction see the same state, also while an import runs.
async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, Error> {
    let begin = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";
    Ok(pool.begin_with(begin).await?)
}

/// PostgreSQL can't read a text with the character U+0000, so there is nothing with it.
fn read_text(part: Part) -> Result<String, Error> {
    let Path(text) = part.map_err(|_| Error::NotFound)?;
    if text.contains('\0') {
        return Err(Error::NotFound);
    }
    Ok(text)
}

/// Any text that is not a UUID is an ID that does not exist.
fn read_id(id: Part) -> Result<Uuid, Error> {
    let Path(id) = id.map_err(|_| Error::NotFound)?;
    Uuid::parse_str(&id).map_err(|_| Error::NotFound)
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
