//! Keeps copies of the photos, for region packs.
//!
//! A copy belongs to one version of a photo, and its file is named after its content. So a
//! file never changes. The design is in `docs/designs/phase-2a-region-packs.md`.

use std::fs;
use std::path::Path;

use beta_db::photo::{IMAGE_TYPES, Image, current_copies, photos};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::Error;
use crate::commons_store::files;
use crate::http::FetchedImage;
use crate::region::Region;

/// With 960 pixels, there would be almost nothing to zoom into. 3840 doubles the download.
const MAX_WIDTH: u32 = 1920;

/// A photo whose image must be loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub file: String,
    pub uploaded_at: String,
    pub image: Image,
}

/// A row of `photo_copy`.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedCopy {
    pub file: String,
    pub uploaded_at: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u32,
}

/// What became of all wanted images.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub copies: Vec<SavedCopy>,
    /// The photos whose image could not be loaded, and the reason.
    pub failed: Vec<(String, String)>,
}

/// Photos of the region without a current copy, or whose file is not in the folder with all
/// its bytes. Leaves out photos that are gone or have no complete credit.
pub async fn wanted(pool: &PgPool, region: &Region, folder: &Path) -> Result<Vec<Wanted>, Error> {
    let files = files(pool, region).await?;
    let mut db = pool.acquire().await?;
    let photos = photos(&mut db, &files).await?;
    let copies = current_copies(&mut db, &files).await?;
    let has_copy = |file: &String| {
        let copy = copies.get(file);
        copy.is_some_and(|copy| has_length(&folder.join(&copy.name), copy.bytes.into()))
    };
    let missing = photos.into_iter().filter(|(file, _)| !has_copy(file));
    Ok(missing
        .filter_map(|(file, loaded)| {
            Some(Wanted {
                file,
                uploaded_at: loaded.photo.info.version?,
                image: choose(&loaded.images)?.clone(),
            })
        })
        .collect())
}

/// A file can be cut off, for example if the folder was copied and that was interrupted.
pub(crate) fn has_length(file: &Path, bytes: u64) -> bool {
    fs::metadata(file).is_ok_and(|found| found.is_file() && found.len() == bytes)
}

/// The largest image that is not too wide. A narrow original is one of the images.
fn choose(images: &[Image]) -> Option<&Image> {
    let images = images.iter().filter(|image| image.width <= MAX_WIDTH);
    images.max_by_key(|image| image.width)
}

/// Loads one image after the other. One that can't be loaded does not stop the others, but a
/// file that can't be written does.
pub fn save_all(
    wanted: &[Wanted],
    folder: &Path,
    fetch: impl Fn(&str) -> Result<FetchedImage, Error>,
) -> Result<Saved, Error> {
    let mut saved = Saved::default();
    for photo in wanted {
        match load(photo, &fetch) {
            Ok((copy, bytes)) => {
                write(folder, &copy.name, &bytes)?;
                saved.copies.push(copy);
            }
            Err(error) => saved.failed.push((photo.file.clone(), error.to_string())),
        }
    }
    Ok(saved)
}

/// Checks the type and writes the file. `fetch` is [`crate::http::fetch_image`], or a
/// stand-in in the tests.
pub fn save(
    wanted: &Wanted,
    folder: &Path,
    fetch: impl Fn(&str) -> Result<FetchedImage, Error>,
) -> Result<SavedCopy, Error> {
    let (copy, bytes) = load(wanted, fetch)?;
    write(folder, &copy.name, &bytes)?;
    Ok(copy)
}

/// The image, and the row that it will have.
fn load(
    wanted: &Wanted,
    fetch: impl Fn(&str) -> Result<FetchedImage, Error>,
) -> Result<(SavedCopy, Vec<u8>), Error> {
    let FetchedImage {
        content_type,
        bytes,
    } = fetch(&wanted.image.url)?;
    let mut types = IMAGE_TYPES.iter();
    let (_, ending) = types
        .find(|(name, _)| *name == content_type)
        .ok_or_else(|| format!("the type is \"{content_type}\", which is not a photo"))?;
    if bytes.is_empty() {
        return Err("the image is empty".into());
    }
    let copy = SavedCopy {
        file: wanted.file.clone(),
        uploaded_at: wanted.uploaded_at.clone(),
        name: format!("{}.{ending}", sha256(&bytes)),
        width: wanted.image.width,
        height: wanted.image.height,
        bytes: u32::try_from(bytes.len())?,
    };
    Ok((copy, bytes))
}

/// The SHA-256 value as 64 digits in lower case.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The file appears under its name only once it is complete. One that exists with this length
/// has the same content, because of its name. A cut-off one is replaced.
pub(crate) fn write(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), Error> {
    let file = folder.join(name);
    if has_length(&file, bytes.len() as u64) {
        return Ok(());
    }
    let part = folder.join(format!("{name}.part"));
    let written = fs::create_dir_all(folder)
        .and_then(|()| fs::write(&part, bytes))
        .and_then(|()| fs::rename(&part, &file));
    Ok(written.map_err(|error| format!("can't write {}: {error}", file.display()))?)
}

/// Writes all rows in one transaction, and replaces those of older versions. If a photo was
/// replaced since [`wanted`], its row is not used until the next import.
pub async fn store(pool: &PgPool, copies: &[SavedCopy]) -> Result<(), Error> {
    let (mut files, mut uploaded_at, mut names) = (Vec::new(), Vec::new(), Vec::new());
    let (mut widths, mut heights, mut bytes) = (Vec::new(), Vec::new(), Vec::new());
    for copy in copies {
        files.push(copy.file.as_str());
        uploaded_at.push(copy.uploaded_at.as_str());
        names.push(copy.name.as_str());
        widths.push(i32::try_from(copy.width)?);
        heights.push(i32::try_from(copy.height)?);
        bytes.push(i32::try_from(copy.bytes)?);
    }
    // A single statement is a transaction.
    sqlx::query(
        "INSERT INTO photo_copy (file, uploaded_at, name, width, height, bytes)
         SELECT file, uploaded_at::timestamptz, name, width, height, bytes
         FROM unnest($1::text[], $2::text[], $3::text[], $4::integer[], $5::integer[],
                     $6::integer[]) AS a (file, uploaded_at, name, width, height, bytes)
         ON CONFLICT (file) DO UPDATE SET
             uploaded_at = EXCLUDED.uploaded_at, name = EXCLUDED.name,
             width = EXCLUDED.width, height = EXCLUDED.height, bytes = EXCLUDED.bytes",
    )
    .bind(files)
    .bind(uploaded_at)
    .bind(names)
    .bind(widths)
    .bind(heights)
    .bind(bytes)
    .execute(pool)
    .await?;
    Ok(())
}
