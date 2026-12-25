//! The license, the attribution, and the links to the sources.

use beta_core::source::{OpenBetaKind, OsmKind, Source};
use serde::Serialize;

#[derive(Serialize)]
pub struct License {
    name: &'static str,
    url: &'static str,
}

#[derive(Serialize)]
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
        Source::Commons(_) | Source::User(_) => None,
    }
}
