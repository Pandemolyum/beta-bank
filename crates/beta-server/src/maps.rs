//! Sends the crags for the map, and map files or parts of them.

use std::io::ErrorKind;
use std::path::PathBuf;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use beta_db::map::{is_map_name, map_files};
use beta_db::tree::whole_tree;
use beta_pack::answer;
use beta_pack::map::{crags, with_sorted_climbs};
use sqlx::PgPool;
use tower_http::services::ServeFile;

use crate::error::Error;
use crate::packs::compressed;
use crate::{Part, begin, load_areas, read_text};

const PMTILES: &str = "application/vnd.pmtiles";
/// A file never changes, because its content is in its name.
const FOREVER: &str = "public, max-age=31536000, immutable";

/// The folder with the map files.
#[derive(Clone, Debug)]
pub struct MapFolder(pub PathBuf);

/// All crags, and the current map file of each region.
pub async fn map(State(pool): State<PgPool>, headers: HeaderMap) -> Result<Response, Error> {
    let mut tx = begin(&pool).await?;
    let (children, parents) = whole_tree(&mut tx).await?;
    let areas = load_areas(&mut tx, with_sorted_climbs(&children).into_iter()).await?;
    let maps = map_files(&mut tx, None).await?;
    tx.commit().await?;
    let answer = answer::map(crags(&children, &parents, &areas), &maps);
    let text =
        serde_json::to_string(&answer).map_err(|error| Error::Internal(error.to_string()))?;
    compressed(&headers, text)
}

/// A map file, or the part that the header `Range` asks for. It has no credit of its own that
/// could end, so the database is not asked.
pub async fn file(
    State(MapFolder(folder)): State<MapFolder>,
    name: Part,
    request: Request,
) -> Result<Response, Error> {
    let name = read_text(name)?;
    // Any other name never reaches the file system.
    if !is_map_name(&name) {
        return Err(Error::NotFound);
    }
    let file = folder.join(&name);
    let response = ServeFile::new(&file).try_call(request).await;
    let response = response.map_err(|error| match error.kind() {
        // So that it has the JSON of all errors.
        ErrorKind::NotFound => Error::NotFound,
        _ => Error::Internal(format!("{}: {error}", file.display())),
    })?;
    let mut response = response.map(Body::new);
    if response.status() != StatusCode::RANGE_NOT_SATISFIABLE {
        let headers = response.headers_mut();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static(PMTILES));
        headers.insert(CACHE_CONTROL, HeaderValue::from_static(FOREVER));
    }
    Ok(response)
}
