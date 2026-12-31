//! Loads photos, their copies, and which climbs have a line on them.

use std::collections::BTreeMap;

use beta_core::photo::{self, CommonsFile};
use beta_pack::format::CopyRow;
pub use beta_pack::photo::{Image, LoadedPhoto};
use sqlx::types::Json;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::Error;

/// The types of images that we keep, and the endings of their files.
pub const IMAGE_TYPES: [(&str, &str); 3] = [
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
];

/// By file. Leaves out photos that are gone or have no complete credit.
pub async fn photos(
    db: &mut PgConnection,
    files: &[String],
) -> Result<BTreeMap<String, LoadedPhoto>, Error> {
    // Each width is there once, so the three lists have the same order.
    let rows = sqlx::query(
        "SELECT file, width, height, metadata,
                to_char(uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS uploaded_at,
                to_char(synced_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS synced_at,
                image.widths, image.heights, image.urls
         FROM commons_photo CROSS JOIN LATERAL (
             SELECT array_agg(i.width ORDER BY i.width) AS widths,
                    array_agg(i.height ORDER BY i.width) AS heights,
                    array_agg(i.url ORDER BY i.width) AS urls
             FROM jsonb_to_recordset(images) AS i (width integer, height integer, url text)
         ) image
         WHERE file = ANY($1) AND missing_since IS NULL AND image.urls IS NOT NULL",
    )
    .bind(files)
    .fetch_all(db)
    .await?;
    let mut found = BTreeMap::new();
    for row in rows {
        let file: String = row.try_get("file")?;
        let Json(metadata) = row.try_get("metadata")?;
        let stored = CommonsFile {
            // The name that OSM uses, also if the file was renamed on Commons.
            title: format!("File:{file}"),
            timestamp: row.try_get("uploaded_at")?,
            width: size(row.try_get("width")?)?,
            height: size(row.try_get("height")?)?,
            metadata,
        };
        let Ok(photo) = photo::read(&stored, row.try_get("synced_at")?) else {
            continue;
        };
        let widths: Vec<i32> = row.try_get("widths")?;
        let heights: Vec<i32> = row.try_get("heights")?;
        let urls: Vec<String> = row.try_get("urls")?;
        let images = widths.into_iter().zip(heights).zip(urls);
        let images = images.map(|((width, height), url)| {
            Ok(Image {
                width: size(width)?,
                height: size(height)?,
                url,
            })
        });
        let images = images.collect::<Result<_, Error>>()?;
        found.insert(file, LoadedPhoto { photo, images });
    }
    Ok(found)
}

/// The climbs with a line on each file.
pub async fn climbs_on(
    db: &mut PgConnection,
    files: &[String],
) -> Result<BTreeMap<String, Vec<Uuid>>, Error> {
    let rows: Vec<(String, Uuid)> =
        sqlx::query_as("SELECT file, climb FROM photo_link WHERE file = ANY($1) ORDER BY climb")
            .bind(files)
            .fetch_all(db)
            .await?;
    let mut climbs: BTreeMap<String, Vec<Uuid>> = BTreeMap::new();
    for (file, climb) in rows {
        climbs.entry(file).or_default().push(climb);
    }
    Ok(climbs)
}

/// The copies by file. A copy is current only if it was made from the version of the photo
/// that we know. The others are left out.
pub async fn current_copies(
    db: &mut PgConnection,
    files: &[String],
) -> Result<BTreeMap<String, CopyRow>, Error> {
    let rows: Vec<(String, String, i32, i32, i32)> = sqlx::query_as(
        "SELECT file, c.name, c.width, c.height, c.bytes
         FROM photo_copy c JOIN commons_photo USING (file, uploaded_at) WHERE file = ANY($1)",
    )
    .bind(files)
    .fetch_all(db)
    .await?;
    let rows = rows.into_iter().map(|(file, name, width, height, bytes)| {
        let copy = CopyRow {
            name,
            width: size(width)?,
            height: size(height)?,
            bytes: size(bytes)?,
        };
        Ok((file, copy))
    });
    rows.collect()
}

/// If a copy may be sent: at least one photo has it as its current copy, is not gone, has a
/// complete credit, and a climb has a line on it. Without a line, the import no longer asks
/// Commons about the photo, so we would not learn that it was deleted.
pub async fn is_copy_shown(db: &mut PgConnection, name: &str) -> Result<bool, Error> {
    let files: Vec<String> = sqlx::query_scalar(
        "SELECT file FROM photo_copy c
         WHERE name = $1 AND EXISTS (SELECT FROM photo_link l WHERE l.file = c.file)",
    )
    .bind(name)
    .fetch_all(&mut *db)
    .await?;
    let files: Vec<String> = current_copies(db, &files).await?.into_keys().collect();
    Ok(!photos(db, &files).await?.is_empty())
}

fn size(value: i32) -> Result<u32, Error> {
    u32::try_from(value).map_err(|_| Error::Data(format!("a photo has the size {value}")))
}
