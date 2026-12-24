//! Photos from Wikimedia Commons.

use std::collections::BTreeMap;

use crate::source::{Source, SourceInfo};

/// A complete credit needs more than the author and the license. These values
/// are in `info.original`: `Attribution`, which replaces the author if it is
/// present, and `LicenseUrl`.
#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub info: SourceInfo,
    /// HTML from Commons, unchanged. Never insert it into a page as HTML.
    pub author: String,
    pub width: u32,
    pub height: u32,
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

pub fn read(file: &CommonsFile, synced_at: &str) -> Result<Photo, PhotoError> {
    let value = |key| {
        let text = file.metadata.get(key)?;
        (!text.trim().is_empty()).then(|| text.clone())
    };
    let author = value("Artist").ok_or(PhotoError::MissingAuthor)?;
    let license = value("LicenseShortName").ok_or(PhotoError::MissingLicense)?;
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
