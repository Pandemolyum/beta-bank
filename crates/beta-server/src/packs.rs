//! Sends packs, and the images of their photos.

use std::io::Write;
use std::path::PathBuf;

use axum::extract::{Path, State};
use axum::http::header::{ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_TYPE, VARY};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use beta_db::pack;
use flate2::Compression;
use flate2::write::GzEncoder;
use sqlx::PgPool;

use crate::error::Error;
use crate::{Part, begin, read_id};

const GZIP: &str = "gzip";
/// Of 9. A higher one needs much more time for a few percent.
const LEVEL: u32 = 6;

/// The folder with the copies of the photos.
#[derive(Clone)]
pub struct PhotoFolder(pub PathBuf);

/// The source data of an area and of everything in it.
pub async fn pack(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    id: Part,
) -> Result<Response, Error> {
    let id = read_id(id)?;
    let mut tx = begin(&pool).await?;
    let pack = pack::load(&mut tx, id).await?;
    tx.commit().await?;
    let pack = pack.ok_or(Error::NotFound)?;
    let internal = |error: String| Error::Internal(beta_db::Error::Data(error));
    let text = pack
        .to_json()
        .map_err(|error| internal(error.to_string()))?;
    let is_compressed = accepts_gzip(&headers);
    let body = if is_compressed {
        compress(text.as_bytes()).map_err(|error| internal(error.to_string()))?
    } else {
        text.into_bytes()
    };
    let mut response = body.into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(VARY, HeaderValue::from_static("accept-encoding"));
    if is_compressed {
        headers.insert(CONTENT_ENCODING, HeaderValue::from_static(GZIP));
    }
    Ok(response)
}

fn compress(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::new(LEVEL));
    encoder.write_all(bytes)?;
    encoder.finish()
}

/// If the client names `gzip`, and not with `q=0`.
fn accepts_gzip(headers: &HeaderMap) -> bool {
    let values = headers.get_all(ACCEPT_ENCODING).iter();
    let mut encodings = values
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','));
    encodings.any(|encoding| {
        let mut parts = encoding.split(';').map(str::trim);
        let is_gzip = parts
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(GZIP));
        is_gzip
            && !parts.any(|part| {
                let (key, value) = part.split_once('=').unwrap_or_default();
                key.trim().eq_ignore_ascii_case("q") && value.trim().parse() == Ok(0.0)
            })
    })
}

/// One copy of a photo.
pub async fn image(
    State(pool): State<PgPool>,
    State(PhotoFolder(folder)): State<PhotoFolder>,
    name: Part,
) -> Result<Response, Error> {
    let Path(name) = name.map_err(|_| Error::NotFound)?;
    // PostgreSQL can't read such a text.
    if name.contains('\0') {
        return Err(Error::NotFound);
    }
    let mut tx = begin(&pool).await?;
    let is_shown = pack::is_copy_shown(&mut tx, &name).await?;
    tx.commit().await?;
    // Any other name never reaches the file system.
    if !is_shown {
        return Err(Error::NotFound);
    }
    // The endings that the import writes.
    let content_type = match name.rsplit_once('.') {
        Some((_, "jpg")) => "image/jpeg",
        Some((_, "png")) => "image/png",
        Some((_, "webp")) => "image/webp",
        _ => return Err(Error::MissingFile(format!("{name}: unknown type"))),
    };
    let file = folder.join(&name);
    let bytes = tokio::fs::read(&file)
        .await
        .map_err(|error| Error::MissingFile(format!("{}: {error}", file.display())))?;
    let headers = [(CONTENT_TYPE, HeaderValue::from_static(content_type))];
    Ok((headers, bytes).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gzip_must_be_named() {
        for (text, expected) in [
            ("gzip", true),
            ("br, GZIP;q=0.5", true),
            ("gzip; q=1.0, *;q=0", true),
            ("gzip;q=0", false),
            ("gzip; Q = 0.000", false),
            ("br", false),
            ("x-gzip", false),
            ("", false),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(ACCEPT_ENCODING, HeaderValue::from_static(text));
            assert_eq!(accepts_gzip(&headers), expected, "{text}");
        }
        assert!(!accepts_gzip(&HeaderMap::new()));
    }
}
