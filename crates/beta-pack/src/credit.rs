//! The license, the attribution, and the links to the sources.

use beta_core::source::{OpenBetaKind, OsmKind, Source};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct License {
    name: &'static str,
    url: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct Attribution {
    text: &'static str,
    url: &'static str,
}

/// Of a whole answer. The tree is calculated from both sources, so this is the
/// same for every answer.
pub const LICENSE: License = License {
    name: "ODbL-1.0",
    url: "https://opendatacommons.org/licenses/odbl/1-0/",
};

pub const ATTRIBUTION: [Attribution; 2] = [
    Attribution {
        text: "© OpenStreetMap contributors",
        url: "https://www.openstreetmap.org/copyright",
    },
    Attribution {
        text: "OpenBeta",
        url: "https://openbeta.io/",
    },
];

/// The page of an object at its source. `None` for sources that the API does not
/// send yet.
pub fn source_url(source: &Source) -> Option<String> {
    match source {
        Source::Osm(kind, id) => {
            let kind = match kind {
                OsmKind::Node => "node",
                OsmKind::Way => "way",
                OsmKind::Relation => "relation",
            };
            Some(format!("https://www.openstreetmap.org/{kind}/{id}"))
        }
        Source::OpenBeta(kind, uuid) => {
            let kind = match kind {
                OpenBetaKind::Climb => "climb",
                OpenBetaKind::Area => "area",
            };
            Some(format!("https://openbeta.io/{kind}/{uuid}"))
        }
        Source::Commons(file) => Some(format!(
            "https://commons.wikimedia.org/wiki/File:{}",
            encode(file)
        )),
        Source::User(_) => None,
    }
}

/// The name of a file in the address of its page. Commons writes spaces as `_`.
fn encode(file: &str) -> String {
    let mut text = String::new();
    for byte in file.bytes() {
        match byte {
            b' ' => text.push('_'),
            b'-' | b'_' | b'.' | b'~' => text.push(char::from(byte)),
            _ if byte.is_ascii_alphanumeric() => text.push(char::from(byte)),
            _ => text.push_str(&format!("%{byte:02X}")),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_leads_to_its_page() {
        for (file, page) in [
            (
                "Roviště - El Krakonoš.jpg",
                "Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A1.jpg",
            ),
            ("What? 100%.jpg", "What%3F_100%25.jpg"),
            ("A & B (2)~/'\".jpg", "A_%26_B_%282%29~%2F%27%22.jpg"),
        ] {
            let url = source_url(&Source::Commons(file.to_string()));
            let expected = format!("https://commons.wikimedia.org/wiki/File:{page}");
            assert_eq!(url, Some(expected));
        }
        assert_eq!(source_url(&Source::User("1".to_string())), None);
    }
}
