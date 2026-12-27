//! Photos from Wikimedia Commons.

use std::collections::BTreeMap;

use crate::html::plain_text;
use crate::source::{Source, SourceInfo};

/// A photo with a complete credit: its author and the name of its license are known.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    /// `version` is the time of the upload, and `original` has the HTML.
    pub info: SourceInfo,
    /// Plain text, never empty.
    pub author: String,
    /// `None` if it does not start with `https://` or `http://`.
    pub license_url: Option<String>,
    pub width: u32,
    pub height: u32,
}

impl Photo {
    /// The current version was uploaded after `edited_at`, so a line of that time may be
    /// in the wrong place. Both times are UTC, such as `2025-07-07T16:59:03Z`.
    pub fn is_newer_than(&self, edited_at: &str) -> bool {
        // In this form, the order of the texts is that of the times.
        let uploaded_at = self.info.version.as_deref();
        uploaded_at.is_some_and(|uploaded_at| uploaded_at > edited_at)
    }
}

/// The answer of the Commons API for one file.
#[derive(Clone, Debug, PartialEq)]
pub struct CommonsFile {
    /// With `File:` at the start.
    pub title: String,
    /// The upload time.
    pub timestamp: String,
    pub width: u32,
    pub height: u32,
    /// The values of `extmetadata`.
    pub metadata: BTreeMap<String, String>,
}

/// Why a photo is rejected. Without these we can't give the attribution, or
/// don't know whether we may show the photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoError {
    MissingAuthor,
    MissingLicense,
}

/// `Attribution` replaces the author if it has text.
pub fn read(file: &CommonsFile, synced_at: &str) -> Result<Photo, PhotoError> {
    let text = |key| {
        let text = plain_text(file.metadata.get(key)?);
        (!text.is_empty()).then_some(text)
    };
    let author = text("Attribution").or_else(|| text("Artist"));
    let author = author.ok_or(PhotoError::MissingAuthor)?;
    let license = text("LicenseShortName").ok_or(PhotoError::MissingLicense)?;
    let license_url = file.metadata.get("LicenseUrl").map(|url| url.trim());
    let is_web = |url: &&str| url.starts_with("https://") || url.starts_with("http://");
    let name = file_name(&file.title).unwrap_or_else(|| file.title.clone());
    Ok(Photo {
        info: SourceInfo {
            source: Source::Commons(name),
            version: Some(file.timestamp.clone()),
            license,
            synced_at: synced_at.to_string(),
            original: file.metadata.clone(),
        },
        author,
        license_url: license_url.filter(is_web).map(str::to_string),
        width: file.width,
        height: file.height,
    })
}

/// The name of a file without `File:`, or `None` if the text does not start
/// with it. Photos and topo lines both use this, so that a line finds its photo.
///
/// Like Commons, ignores repeated spaces and the case of the first letter.
pub fn file_name(value: &str) -> Option<String> {
    let words = value.strip_prefix("File:")?.split([' ', '_']);
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    let name = words.join(" ");
    let mut rest = name.chars();
    let Some(first) = rest.next() else {
        return Some(name);
    };
    let mut upper = first.to_uppercase();
    // A letter such as `ß` has no single upper-case letter and stays.
    let first = match (upper.next(), upper.next()) {
        (Some(upper), None) => upper,
        _ => first,
    };
    Some(format!("{first}{}", rest.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(metadata: &[(&str, &str)]) -> Result<Photo, PhotoError> {
        let metadata = metadata.iter();
        let file = CommonsFile {
            title: "File:A.jpg".to_string(),
            timestamp: "2025-07-07T16:59:03Z".to_string(),
            width: 4,
            height: 3,
            metadata: metadata
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        };
        read(&file, "2026-12-26T12:00:00Z")
    }

    const LICENSE: (&str, &str) = ("LicenseShortName", "CC BY 4.0");

    #[test]
    fn the_attribution_replaces_the_author() {
        for (attribution, author) in [
            ("<i>A &amp; B</i>", "A & B"),
            (" ", "Artist"),
            ("<i></i>", "Artist"),
        ] {
            let artist = ("Artist", "<b>Artist</b>");
            let photo = photo(&[("Attribution", attribution), artist, LICENSE]).unwrap();
            assert_eq!(photo.author, author, "{attribution}");
            assert_eq!(photo.info.original["Artist"], "<b>Artist</b>");
        }
        let only = photo(&[("Attribution", "A"), LICENSE]).unwrap();
        assert_eq!(only.author, "A");
    }

    #[test]
    fn a_credit_needs_an_author_and_a_license() {
        let artist = ("Artist", "A");
        assert_eq!(photo(&[LICENSE]), Err(PhotoError::MissingAuthor));
        assert_eq!(photo(&[artist]), Err(PhotoError::MissingLicense));
        let blank = ("LicenseShortName", "<span> </span>");
        assert_eq!(photo(&[artist, blank]), Err(PhotoError::MissingLicense));
        let html = photo(&[artist, ("LicenseShortName", "<a>CC0</a>")]);
        assert_eq!(html.unwrap().info.license, "CC0");
    }

    #[test]
    fn only_a_web_address_is_a_link_to_the_license() {
        for (url, is_link) in [
            ("https://creativecommons.org/licenses/by/4.0", true),
            ("http://artlibre.org/licence/lal/en", true),
            ("javascript:alert(1)", false),
            ("//creativecommons.org", false),
            ("", false),
        ] {
            let photo = photo(&[("Artist", "A"), LICENSE, ("LicenseUrl", url)]);
            let expected = is_link.then(|| url.to_string());
            assert_eq!(photo.unwrap().license_url, expected);
        }
        assert_eq!(
            photo(&[("Artist", "A"), LICENSE]).unwrap().license_url,
            None
        );
    }

    #[test]
    fn a_photo_is_compared_with_the_last_edit() {
        let photo = photo(&[("Artist", "A"), LICENSE]).unwrap();
        assert!(photo.is_newer_than("2025-07-07T16:59:02Z"));
        assert!(!photo.is_newer_than("2025-07-07T16:59:03Z"));
        assert!(!photo.is_newer_than("2025-10-01T00:00:00Z"));
    }

    #[test]
    fn file_names_have_one_form() {
        let name = Some("El Krakonoš 2.jpg".to_string());
        assert_eq!(file_name("File:El Krakonoš 2.jpg"), name);
        assert_eq!(file_name("File: El_Krakonoš_2.jpg "), name);
        assert_eq!(file_name("File:el  Krakonoš__2.jpg"), name);
        assert_eq!(file_name("File:élan.jpg").as_deref(), Some("Élan.jpg"));
        assert_eq!(file_name("File:ß.jpg").as_deref(), Some("ß.jpg"));
        assert_eq!(file_name("File:").as_deref(), Some(""));
        assert_eq!(file_name("Category:Climbing"), None);
    }
}
