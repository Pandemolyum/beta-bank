//! Writes the answers from Wikimedia Commons into the database.

use std::collections::BTreeMap;

use beta_core::photo;
use sqlx::PgPool;

use crate::Error;
use crate::commons::{CommonsAnswer, StoredPhoto, is_forbidden};
use crate::openbeta_store::utc_text;
use crate::region::Region;
use crate::report::PhotoReport;
use crate::store::{Tx, check_age, insert_run, lock};

/// The value of `import_run.source`.
const SOURCE: &str = "commons";

/// The files on which a climb of the region has a line, in the order of their names.
pub async fn files(pool: &PgPool, region: &Region) -> Result<Vec<String>, Error> {
    let files =
        sqlx::query_scalar("SELECT DISTINCT file FROM photo_link WHERE region = $1 ORDER BY file")
            .bind(region.name)
            .fetch_all(pool)
            .await?;
    Ok(files)
}

/// Writes everything in one transaction. There is no limit for photos that are gone,
/// because nothing is deleted, and the next import brings them back.
pub async fn import(
    pool: &PgPool,
    region: &Region,
    answer: &CommonsAnswer,
) -> Result<PhotoReport, Error> {
    let forbidden = files(pool, region).await?.into_iter();
    let forbidden = forbidden.filter(|file| is_forbidden(file)).collect();
    let mut tx = pool.begin().await?;
    let data_time = utc_text(&mut tx, answer.fetched_at).await?;
    lock(&mut tx).await?;
    check_age(&mut tx, region, SOURCE, &data_time).await?;

    let mut report = PhotoReport {
        region: region.name.to_string(),
        data_time: data_time.clone(),
        forbidden,
        ..PhotoReport::default()
    };
    count_changes(&mut tx, answer, &mut report).await?;
    write_photos(&mut tx, &answer.photos, &data_time).await?;
    mark_missing(&mut tx, &answer.missing, &data_time).await?;
    insert_run(&mut tx, region, SOURCE, &data_time).await?;
    tx.commit().await?;
    Ok(report)
}

async fn count_changes(
    tx: &mut Tx<'_>,
    answer: &CommonsAnswer,
    report: &mut PhotoReport,
) -> Result<(), Error> {
    let photos = answer.photos.iter().map(|photo| &photo.file);
    let files: Vec<&String> = photos.chain(&answer.missing).collect();
    let stored: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT file, to_char(uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
                missing_since IS NOT NULL
         FROM commons_photo WHERE file = ANY($1)",
    )
    .bind(files)
    .fetch_all(&mut **tx)
    .await?;
    let stored: BTreeMap<String, (String, bool)> = stored
        .into_iter()
        .map(|(file, uploaded_at, is_missing)| (file, (uploaded_at, is_missing)))
        .collect();
    report.read = answer.photos.len();
    for StoredPhoto { file, photo, .. } in &answer.photos {
        match stored.get(file) {
            None => report.new += 1,
            Some((uploaded_at, is_missing)) => {
                report.replaced += usize::from(*uploaded_at != photo.timestamp);
                report.back += usize::from(*is_missing);
            }
        }
        if let Err(problem) = photo::read(photo, "") {
            report.without_credit.push((file.clone(), problem));
        }
    }
    let missing = answer.missing.iter().cloned();
    (report.gone, report.unknown) = missing.partition(|file| stored.contains_key(file));
    Ok(())
}

async fn write_photos(
    tx: &mut Tx<'_>,
    photos: &[StoredPhoto],
    data_time: &str,
) -> Result<(), Error> {
    let mut files = Vec::new();
    let mut uploaded_at = Vec::new();
    let (mut widths, mut heights) = (Vec::new(), Vec::new());
    let (mut images, mut metadata) = (Vec::new(), Vec::new());
    for stored in photos {
        files.push(stored.file.as_str());
        uploaded_at.push(stored.photo.timestamp.as_str());
        widths.push(i32::try_from(stored.photo.width)?);
        heights.push(i32::try_from(stored.photo.height)?);
        images.push(serde_json::to_string(&stored.images)?);
        metadata.push(serde_json::to_string(&stored.photo.metadata)?);
    }
    sqlx::query(
        "INSERT INTO commons_photo
             (file, uploaded_at, width, height, images, metadata, synced_at)
         SELECT file, uploaded_at::timestamptz, width, height, images::jsonb, metadata::jsonb,
                $7::text::timestamptz
         FROM unnest($1::text[], $2::text[], $3::integer[], $4::integer[], $5::text[], $6::text[])
             AS a (file, uploaded_at, width, height, images, metadata)
         ON CONFLICT (file) DO UPDATE SET
             uploaded_at = EXCLUDED.uploaded_at, width = EXCLUDED.width,
             height = EXCLUDED.height, images = EXCLUDED.images, metadata = EXCLUDED.metadata,
             synced_at = EXCLUDED.synced_at, missing_since = NULL",
    )
    .bind(files)
    .bind(uploaded_at)
    .bind(widths)
    .bind(heights)
    .bind(images)
    .bind(metadata)
    .bind(data_time)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A file without a row was never on Commons, and gets none.
async fn mark_missing(tx: &mut Tx<'_>, files: &[String], data_time: &str) -> Result<(), Error> {
    sqlx::query(
        "UPDATE commons_photo SET missing_since = $2::text::timestamptz
         WHERE file = ANY($1) AND missing_since IS NULL",
    )
    .bind(files)
    .bind(data_time)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
