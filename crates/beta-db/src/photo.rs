//! Loads photos, and which climbs have a line on them.

use std::collections::BTreeMap;

use beta_core::photo::{self, CommonsFile, Photo};
use sqlx::types::Json;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::Error;

/// One size of a photo, and where to load it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadedPhoto {
    pub photo: Photo,
    /// From small to large.
    pub images: Vec<Image>,
}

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

fn size(pixels: i32) -> Result<u32, Error> {
    u32::try_from(pixels).map_err(|_| Error::Data(format!("the size of a photo is {pixels}")))
}
