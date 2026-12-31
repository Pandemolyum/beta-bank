//! Asks Wikimedia Commons about photos, and reads the answers.
//!
//! These answers have the credits, sizes and addresses of the images. The images themselves
//! are loaded afterwards, see [`crate::copies`].

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use beta_core::photo::CommonsFile;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::http::{Body, Server, fetch};
use crate::report::escape;

pub const SERVER: Server = Server {
    name: "Commons",
    url: "https://commons.wikimedia.org/w/api.php",
    // Wikimedia asks for a way to contact us:
    // https://foundation.wikimedia.org/wiki/Policy:Wikimedia_Foundation_User-Agent_Policy
    user_agent: concat!(
        "beta-bank-ingest/",
        env!("CARGO_PKG_VERSION"),
        " (https://github.com/Pandemolyum/beta-bank)"
    ),
};

/// Commons serves only certain widths, and answers with an error for others:
/// <https://www.mediawiki.org/wiki/Common_thumbnail_sizes>
const WIDTHS: [u32; 3] = [960, 1920, 3840];

/// The limit of the API.
const FILES_PER_REQUEST: usize = 50;

/// The parts of a credit, see [`beta_core::photo::read`].
const FIELDS: [&str; 4] = ["Artist", "Attribution", "LicenseShortName", "LicenseUrl"];

/// The saved answers. An answer is a text, so that one that is not JSON can be saved too.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SavedFile {
    /// When the first answer was requested, in seconds since 1970.
    pub fetched_at: u64,
    pub requests: Vec<SavedRequest>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SavedRequest {
    pub width: u32,
    /// The names without `File:`.
    pub files: Vec<String>,
    pub answer: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommonsAnswer {
    pub fetched_at: u64,
    pub photos: Vec<StoredPhoto>,
    /// Commons does not have them.
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoredPhoto {
    /// The name that OSM uses. A renamed file has another title.
    pub file: String,
    pub photo: CommonsFile,
    /// From small to large, each address once.
    pub images: Vec<Image>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub url: String,
}

#[derive(Deserialize)]
struct RawAnswer {
    error: Option<Value>,
    #[serde(rename = "continue")]
    more: Option<Value>,
    query: Option<RawQuery>,
}

#[derive(Deserialize)]
struct RawQuery {
    #[serde(default)]
    normalized: Vec<RawChange>,
    #[serde(default)]
    redirects: Vec<RawChange>,
    #[serde(default)]
    pages: Vec<RawPage>,
}

/// How a title was changed.
#[derive(Deserialize)]
struct RawChange {
    from: String,
    to: String,
}

#[derive(Deserialize)]
struct RawPage {
    title: String,
    #[serde(default)]
    missing: bool,
    #[serde(default)]
    invalid: bool,
    imageinfo: Option<Vec<RawInfo>>,
}

#[derive(Clone, Deserialize)]
struct RawInfo {
    timestamp: String,
    width: u32,
    height: u32,
    thumburl: String,
    thumbwidth: u32,
    thumbheight: u32,
    /// An empty list, and not an object, if Commons has no fields.
    #[serde(default)]
    extmetadata: Value,
}

/// Commons forbids these characters in a title. `|` would also separate two titles.
pub fn is_forbidden(file: &str) -> bool {
    file.contains(['#', '<', '>', '[', ']', '|', '{', '}'])
}

/// Sends one request after the other. `fetched_at` is the time of the first one.
pub fn download(
    files: &[String],
    fetched_at: u64,
    delays: &[Duration],
) -> Result<SavedFile, Error> {
    let mut requests = Vec::new();
    for files in files.chunks(FILES_PER_REQUEST) {
        for width in WIDTHS {
            let form = form(width, files);
            let form: Vec<(&str, &str)> = form.iter().map(|(k, v)| (*k, v.as_str())).collect();
            requests.push(SavedRequest {
                width,
                files: files.to_vec(),
                answer: fetch(&SERVER, &Body::Form(&form), delays)?,
            });
        }
    }
    Ok(SavedFile {
        fetched_at,
        requests,
    })
}

fn form(width: u32, files: &[String]) -> Vec<(&'static str, String)> {
    let titles: Vec<String> = files.iter().map(|file| title(file)).collect();
    [
        ("action", "query"),
        ("format", "json"),
        ("formatversion", "2"),
        ("redirects", "1"),
        ("prop", "imageinfo"),
        ("iiprop", "timestamp|size|url|extmetadata"),
        ("iiurlwidth", &width.to_string()),
        ("iiextmetadatafilter", &FIELDS.join("|")),
        ("titles", &titles.join("|")),
    ]
    .map(|(key, value)| (key, value.to_string()))
    .into()
}

fn title(file: &str) -> String {
    format!("File:{file}")
}

/// Reads the text of the saved file. Fails if an answer is not complete, or if Commons has
/// changed something that we rely on.
pub fn read(file: &str) -> Result<CommonsAnswer, Error> {
    let saved: SavedFile = serde_json::from_str(file)
        .map_err(|error| format!("this is not a saved answer from Commons: {error}"))?;
    let mut photos: BTreeMap<String, StoredPhoto> = BTreeMap::new();
    let mut missing = BTreeSet::new();
    for request in saved.requests {
        let pages = Pages::read(&request.answer)?;
        for file in request.files {
            let Some(info) = pages.take(&file)? else {
                missing.insert(file);
                continue;
            };
            add(&mut photos, file, info, request.width)?;
        }
    }
    // The requests are sent one after the other, so a file can change between two of them.
    if let Some(file) = missing.iter().find(|file| photos.contains_key(*file)) {
        return Err(changed(file));
    }
    Ok(CommonsAnswer {
        fetched_at: saved.fetched_at,
        photos: photos.into_values().collect(),
        missing: missing.into_iter().collect(),
    })
}

fn changed(file: &str) -> Error {
    let file = escape(file);
    format!("the photo {file} changed on Commons during the download. Run the import again").into()
}

/// Adds the image of one width.
fn add(
    photos: &mut BTreeMap<String, StoredPhoto>,
    file: String,
    (title, info): (String, RawInfo),
    width: u32,
) -> Result<(), Error> {
    check_address(&file, &info.thumburl)?;
    // If the original is not wider, the address is that of the original.
    let (image_width, image_height) = if info.width <= width {
        (info.width, info.height)
    } else {
        (info.thumbwidth, info.thumbheight)
    };
    let image = Image {
        width: image_width,
        height: image_height,
        url: info.thumburl,
    };
    let photo = CommonsFile {
        title,
        timestamp: info.timestamp,
        width: info.width,
        height: info.height,
        metadata: fields(&info.extmetadata),
    };
    let stored = photos.entry(file.clone()).or_insert_with(|| StoredPhoto {
        file: file.clone(),
        photo: photo.clone(),
        images: Vec::new(),
    });
    if stored.photo != photo {
        return Err(changed(&file));
    }
    let images = &mut stored.images;
    if !images
        .iter()
        .any(|other| other.width == image.width || other.url == image.url)
    {
        images.push(image);
        images.sort_by_key(|image| image.width);
    }
    Ok(())
}

/// The app loads every address that we store, so it must lead to Wikimedia.
fn check_address(file: &str, url: &str) -> Result<(), Error> {
    let host = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next());
    let is_name = |host: &str| {
        host.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-.".contains(c))
    };
    if host.is_some_and(|host| is_name(host) && host.ends_with(".wikimedia.org")) {
        return Ok(());
    }
    let (file, url) = (escape(file), escape(url));
    Err(format!("the image of {file} has an address that is not at Wikimedia: {url}").into())
}

/// The character U+0000 is removed, because PostgreSQL can't store it.
fn fields(metadata: &Value) -> BTreeMap<String, String> {
    let field = |key: &str| {
        let text = match metadata.get(key)?.get("value")? {
            Value::String(text) => text.replace('\0', ""),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        Some((key.to_string(), text))
    };
    FIELDS.iter().filter_map(|key| field(key)).collect()
}

/// The pages of one answer, and how titles were changed.
struct Pages {
    normalized: BTreeMap<String, String>,
    redirects: BTreeMap<String, String>,
    pages: BTreeMap<String, RawPage>,
}

impl Pages {
    fn read(answer: &str) -> Result<Pages, Error> {
        let raw: RawAnswer = serde_json::from_str(answer)
            .map_err(|error| format!("the answer is not complete JSON from Commons: {error}"))?;
        if let Some(error) = raw.error {
            let error = escape(&error.to_string());
            return Err(format!("the answer has an error: {error}").into());
        }
        if raw.more.is_some() {
            return Err("the answer is not complete: Commons would continue it".into());
        }
        let query = raw.query.ok_or("the answer has no pages")?;
        let changes = |changes: Vec<RawChange>| -> BTreeMap<String, String> {
            changes.into_iter().map(|c| (c.from, c.to)).collect()
        };
        let pages = query.pages.into_iter();
        Ok(Pages {
            normalized: changes(query.normalized),
            redirects: changes(query.redirects),
            pages: pages.map(|page| (page.title.clone(), page)).collect(),
        })
    }

    /// The title and the values of a file, or `None` if Commons does not have it.
    fn take(&self, file: &str) -> Result<Option<(String, RawInfo)>, Error> {
        let asked = title(file);
        let mut title = self.normalized.get(&asked).unwrap_or(&asked);
        // A redirect can lead to another one, but not back.
        for _ in 0..self.redirects.len() {
            match self.redirects.get(title) {
                Some(to) => title = to,
                None => break,
            }
        }
        let title = title.clone();
        let shown = escape(file);
        let page = self.pages.get(&title);
        let page = page.ok_or_else(|| format!("the answer does not mention the photo {shown}"))?;
        if page.missing || page.invalid {
            return Ok(None);
        }
        let info = page.imageinfo.as_deref().and_then(<[RawInfo]>::first);
        let info = info.ok_or_else(|| format!("the answer has no values for the photo {shown}"))?;
        Ok(Some((title, info.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_has_the_titles_and_the_width() {
        let form = form(960, &["A b.jpg".to_string(), "C.jpg".to_string()]);
        for (key, value) in [
            ("titles", "File:A b.jpg|File:C.jpg"),
            ("iiurlwidth", "960"),
            (
                "iiextmetadatafilter",
                "Artist|Attribution|LicenseShortName|LicenseUrl",
            ),
        ] {
            assert!(form.contains(&(key, value.to_string())), "{key}");
        }
    }

    #[test]
    fn addresses_must_lead_to_wikimedia() {
        for url in [
            "https://thumb.wikimedia.org/a.jpg?x=1",
            "https://upload.wikimedia.org/a.jpg",
        ] {
            assert!(check_address("A.jpg", url).is_ok(), "{url}");
        }
        for url in [
            "http://upload.wikimedia.org/a.jpg",
            "//upload.wikimedia.org/a.jpg",
            "https://example.org/a.jpg",
            "https://wikimedia.org.example.org/a.jpg",
            "https://evilwikimedia.org/a.jpg",
            "https://example.org?.wikimedia.org/a.jpg",
            "https://example.org\\.wikimedia.org/a.jpg",
            "https://user@upload.wikimedia.org/a.jpg",
            "javascript:alert(1)",
            "",
        ] {
            assert!(check_address("A.jpg", url).is_err(), "{url}");
        }
    }
}
