//! Sends map files, or parts of them.

use std::io::ErrorKind;
use std::path::PathBuf;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use beta_db::map::is_map_name;
use tower_http::services::ServeFile;

use crate::error::Error;
use crate::{Part, read_text};

const PMTILES: &str = "application/vnd.pmtiles";
/// A file never changes, because its content is in its name.
const FOREVER: &str = "public, max-age=31536000, immutable";

/// The folder with the map files.
#[derive(Clone, Debug)]
pub struct MapFolder(pub PathBuf);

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
