//! The format of a pack: the source data of an area and of everything in it.
//!
//! The design explains each field, and when the number of the format goes up.

use std::collections::BTreeMap;

use beta_core::osm_join::What;
use beta_core::source::{OpenBetaKind, OsmKind};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::credit::{ATTRIBUTION, Attribution, LICENSE, License};

/// Goes up if an older reader would show something wrong or leave out a warning.
pub const FORMAT: u64 = 1;

/// Unknown fields are ignored. Kinds that a reader does not know are `Unknown`, and it skips
/// what has them.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Pack {
    pub format: u64,
    /// Only for whoever reads the text. The answers of the reader have their own.
    #[serde(skip_deserializing, default = "license")]
    license: License,
    #[serde(skip_deserializing, default = "attribution")]
    attribution: [Attribution; 2],
    /// The chosen area.
    pub area: Uuid,
    /// The chosen area, and every area and climb below it.
    pub inside: Vec<(Uuid, WhatText)>,
    /// The areas above, and climbs from elsewhere on the same photos.
    pub around: Vec<(Uuid, WhatText)>,
    /// An old ID, and the current one, which is inside.
    pub old_ids: Vec<(Uuid, Uuid)>,
    /// The source, the ID, and whether the source is its main object. The object can be
    /// missing in the pack, if it is gone.
    pub links: Vec<(String, Uuid, bool)>,
    /// Child, parent, order along the wall, and `is_placed`.
    pub tree: Vec<(Uuid, Option<Uuid>, Option<i64>, bool)>,
    pub osm: Vec<OsmRow>,
    pub openbeta: Vec<OpenBetaRow>,
    pub photos: Vec<PhotoRow>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct OsmRow {
    pub kind: OsmKindText,
    pub id: u64,
    pub version: u32,
    pub edited_at: String,
    pub latitude: f64,
    pub longitude: f64,
    pub tags: BTreeMap<String, String>,
    /// In the order of the source, as the members.
    pub nodes: Vec<u64>,
    pub members: Vec<(OsmKindText, u64)>,
    pub license: String,
    pub synced_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct OpenBetaRow {
    pub kind: OpenBetaKindText,
    pub uuid: String,
    pub parent: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub fields: BTreeMap<String, String>,
    pub license: String,
    pub synced_at: String,
}

/// A photo with a complete credit.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PhotoRow {
    pub file: String,
    pub uploaded_at: String,
    pub synced_at: String,
    pub width: u32,
    pub height: u32,
    /// The parts of the credit as Commons has them, with HTML.
    pub metadata: BTreeMap<String, String>,
    /// All climbs with a line on it, also those around.
    pub climbs: Vec<Uuid>,
    /// `None` if there is no copy of this version.
    pub copy: Option<CopyRow>,
}

/// The file of `/v1/images/{name}`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CopyRow {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u32,
}

// The kinds are in the order of their texts, so that the lists are too.

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WhatText {
    Area,
    Route,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OsmKindText {
    Node,
    Relation,
    Way,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenBetaKindText {
    Area,
    Climb,
    #[serde(other)]
    Unknown,
}

fn license() -> License {
    LICENSE
}

fn attribution() -> [Attribution; 2] {
    ATTRIBUTION
}

impl Pack {
    /// Without any content.
    pub fn new(area: Uuid) -> Pack {
        Pack {
            format: FORMAT,
            license: LICENSE,
            attribution: ATTRIBUTION,
            area,
            inside: Vec::new(),
            around: Vec::new(),
            old_ids: Vec::new(),
            links: Vec::new(),
            tree: Vec::new(),
            osm: Vec::new(),
            openbeta: Vec::new(),
            photos: Vec::new(),
        }
    }

    /// Sorts all lists by their first values, so that two packs of the same data are the
    /// same text. The nodes and members of an object keep their order.
    pub fn sort(&mut self) {
        self.inside.sort();
        self.around.sort();
        self.old_ids.sort();
        self.links.sort();
        self.tree.sort();
        self.osm.sort_by_key(|row| (row.kind, row.id));
        self.openbeta
            .sort_by(|a, b| (a.kind, &a.uuid).cmp(&(b.kind, &b.uuid)));
        self.photos.sort_by(|a, b| a.file.cmp(&b.file));
        for photo in &mut self.photos {
            photo.climbs.sort();
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

impl From<What> for WhatText {
    fn from(what: What) -> WhatText {
        match what {
            What::Area => WhatText::Area,
            What::Route => WhatText::Route,
        }
    }
}

impl WhatText {
    pub fn read(self) -> Option<What> {
        match self {
            WhatText::Area => Some(What::Area),
            WhatText::Route => Some(What::Route),
            WhatText::Unknown => None,
        }
    }
}

impl From<OsmKind> for OsmKindText {
    fn from(kind: OsmKind) -> OsmKindText {
        match kind {
            OsmKind::Node => OsmKindText::Node,
            OsmKind::Way => OsmKindText::Way,
            OsmKind::Relation => OsmKindText::Relation,
        }
    }
}

impl OsmKindText {
    pub fn read(self) -> Option<OsmKind> {
        match self {
            OsmKindText::Node => Some(OsmKind::Node),
            OsmKindText::Way => Some(OsmKind::Way),
            OsmKindText::Relation => Some(OsmKind::Relation),
            OsmKindText::Unknown => None,
        }
    }
}

impl From<OpenBetaKind> for OpenBetaKindText {
    fn from(kind: OpenBetaKind) -> OpenBetaKindText {
        match kind {
            OpenBetaKind::Area => OpenBetaKindText::Area,
            OpenBetaKind::Climb => OpenBetaKindText::Climb,
        }
    }
}

impl OpenBetaKindText {
    pub fn read(self) -> Option<OpenBetaKind> {
        match self {
            OpenBetaKindText::Area => Some(OpenBetaKind::Area),
            OpenBetaKindText::Climb => Some(OpenBetaKind::Climb),
            OpenBetaKindText::Unknown => None,
        }
    }
}
