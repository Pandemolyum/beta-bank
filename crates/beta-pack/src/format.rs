//! The format of a pack: the source data of an area and of everything in it.
//!
//! The design explains each field, and when the number of the format goes up.

use std::collections::BTreeMap;

use beta_core::openbeta::{self, OpenBetaObject};
use beta_core::osm;
use beta_core::osm_join::{OsmElement, OsmId, What};
use beta_core::photo::{self, CommonsFile, Photo};
use beta_core::source::{OpenBetaKind, OsmKind, Source};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::credit::{ATTRIBUTION, Attribution, LICENSE, License};
use crate::map::MapRow;
use crate::object::{Links, OpenBetaId, Stored};
use crate::photo::{Image, LoadedPhoto};

/// Goes up if an older reader would show something wrong or leave out a warning.
pub const FORMAT: u64 = 1;

/// The types of images that we keep, and the endings of their files. The reader
/// drops copies with any other ending.
pub const IMAGE_TYPES: [(&str, &str); 3] = [
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
];

/// A SHA-256 value as text, with digits in lower case. The names of images and map files
/// have one.
pub(crate) fn is_sha256(text: &str) -> bool {
    let is_digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    text.len() == 64 && text.bytes().all(is_digit)
}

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
    /// The current map file of each region in it. `None` if the pack is older than the maps.
    #[serde(default)]
    pub maps: Option<Vec<MapRow>>,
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
            maps: None,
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
        if let Some(maps) = &mut self.maps {
            maps.sort_by(|a, b| a.name.cmp(&b.name));
        }
    }

    /// Adds the links of an ID.
    pub fn add_links(&mut self, id: Uuid, links: &Links) {
        let osm = links.osm.iter().map(|(kind, id)| Source::Osm(*kind, *id));
        let openbeta = links.openbeta.iter();
        let openbeta = openbeta.map(|(kind, uuid)| Source::OpenBeta(*kind, uuid.clone()));
        let is_main = |source: &Source| links.main.as_ref() == Some(source);
        let sources = osm.chain(openbeta);
        self.links
            .extend(sources.map(|source| (source.to_string(), id, is_main(&source))));
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

impl OsmRow {
    /// The object must not be gone.
    pub fn new((kind, id): OsmId, stored: Stored<OsmElement>) -> OsmRow {
        let object = stored.object;
        let members = object.members.into_iter();
        OsmRow {
            kind: kind.into(),
            id,
            version: object.version,
            edited_at: stored.edited_at.unwrap_or_default(),
            latitude: object.latitude,
            longitude: object.longitude,
            tags: object.tags,
            nodes: object.nodes,
            members: members.map(|(kind, id)| (kind.into(), id)).collect(),
            license: osm::LICENSE.to_string(),
            synced_at: stored.synced_at,
        }
    }

    /// `None` for an unknown kind.
    pub fn read(self) -> Option<(OsmId, Stored<OsmElement>)> {
        let kind = self.kind.read()?;
        let members = self.members.into_iter();
        let object = OsmElement {
            kind,
            id: self.id,
            version: self.version,
            latitude: self.latitude,
            longitude: self.longitude,
            tags: self.tags,
            nodes: self.nodes,
            members: members
                .filter_map(|(kind, id)| Some((kind.read()?, id)))
                .collect(),
        };
        let stored = Stored {
            object,
            synced_at: self.synced_at,
            missing_since: None,
            edited_at: Some(self.edited_at),
        };
        Some(((kind, self.id), stored))
    }
}

impl OpenBetaRow {
    /// The object must not be gone.
    pub fn new((kind, uuid): OpenBetaId, stored: Stored<OpenBetaObject>) -> OpenBetaRow {
        let object = stored.object;
        OpenBetaRow {
            kind: kind.into(),
            uuid,
            parent: object.parent,
            latitude: object.latitude,
            longitude: object.longitude,
            fields: object.fields,
            license: openbeta::LICENSE.to_string(),
            synced_at: stored.synced_at,
        }
    }

    /// `None` for an unknown kind.
    pub fn read(self) -> Option<(OpenBetaId, Stored<OpenBetaObject>)> {
        let key = (self.kind.read()?, self.uuid.clone());
        let stored = Stored {
            object: OpenBetaObject {
                uuid: self.uuid,
                parent: self.parent,
                latitude: self.latitude,
                longitude: self.longitude,
                fields: self.fields,
            },
            synced_at: self.synced_at,
            missing_since: None,
            edited_at: None,
        };
        Some((key, stored))
    }
}

impl PhotoRow {
    pub fn new(file: String, photo: Photo, climbs: Vec<Uuid>, copy: Option<CopyRow>) -> PhotoRow {
        PhotoRow {
            file,
            uploaded_at: photo.info.version.unwrap_or_default(),
            synced_at: photo.info.synced_at,
            width: photo.width,
            height: photo.height,
            metadata: photo.info.original,
            climbs,
            copy,
        }
    }

    /// The only image is the copy, with `images` before its name. `None` without a complete
    /// credit.
    pub fn read(&self, images: &str) -> Option<LoadedPhoto> {
        let stored = CommonsFile {
            title: format!("File:{}", self.file),
            timestamp: self.uploaded_at.clone(),
            width: self.width,
            height: self.height,
            metadata: self.metadata.clone(),
        };
        let copy = self.copy.iter().map(|copy| Image {
            width: copy.width,
            height: copy.height,
            url: format!("{images}{}", copy.name),
        });
        Some(LoadedPhoto {
            photo: photo::read(&stored, &self.synced_at).ok()?,
            images: copy.collect(),
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: &str = "2026-01-01T00:00:00Z";

    /// Without this, a field could be lost between the server and the reader.
    #[test]
    fn objects_are_the_same_after_writing_and_reading() {
        let element = OsmElement {
            kind: OsmKind::Relation,
            id: 1,
            version: 2,
            latitude: 43.123_456_789_012_3,
            longitude: -73.06,
            tags: BTreeMap::from([("name".to_string(), "A \"B\"".to_string())]),
            nodes: vec![3, 2],
            members: vec![(OsmKind::Way, 5), (OsmKind::Node, 4)],
        };
        let stored = Stored {
            object: element.clone(),
            synced_at: TIME.to_string(),
            missing_since: None,
            edited_at: Some("2025-01-01T00:00:00Z".to_string()),
        };
        let row = OsmRow::new(element.id(), stored);
        assert_eq!(row.license, "ODbL-1.0");
        let row: OsmRow = through_json(&row);
        let (id, read) = row.read().unwrap();
        assert_eq!((id, read.object), (element.id(), element));
        assert_eq!(read.synced_at, TIME);
        assert_eq!(read.edited_at.as_deref(), Some("2025-01-01T00:00:00Z"));

        let object = OpenBetaObject {
            uuid: "a".to_string(),
            parent: Some("b".to_string()),
            latitude: Some(0.1),
            longitude: None,
            fields: BTreeMap::from([("name".to_string(), "é".to_string())]),
        };
        let stored = Stored {
            object: object.clone(),
            synced_at: TIME.to_string(),
            missing_since: None,
            edited_at: None,
        };
        let row = OpenBetaRow::new((OpenBetaKind::Climb, "a".to_string()), stored);
        assert_eq!(row.license, "CC0-1.0");
        let row: OpenBetaRow = through_json(&row);
        let (key, read) = row.read().unwrap();
        assert_eq!(key, (OpenBetaKind::Climb, "a".to_string()));
        assert_eq!((read.object, read.synced_at.as_str()), (object, TIME));
    }

    fn through_json<T: Serialize + for<'a> Deserialize<'a>>(value: &T) -> T {
        serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
    }
}
