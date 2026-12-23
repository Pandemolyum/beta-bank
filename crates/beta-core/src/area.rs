//! A climbing area, and what each source says about it.

use crate::route::{Names, Place};
use crate::source::{self, Record, Source, SourceInfo};

/// Our own ID, and the records that describe the area.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    id: String,
    records: Vec<AreaRecord>,
}

/// What one source says about an area.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaRecord {
    pub info: SourceInfo,
    pub names: Names,
    pub kind: AreaKind,
    pub place: Option<Place>,
    pub description: Option<String>,
    /// An area can be in several areas.
    pub parents: Vec<Source>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaKind {
    Area,
    Crag,
    Boulder,
}

impl Area {
    pub fn new(id: String) -> Area {
        Area {
            id,
            records: Vec::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn records(&self) -> &[AreaRecord] {
        &self.records
    }

    /// Links a record. Replaces the one with the same source, if there is one.
    pub fn set_record(&mut self, record: AreaRecord) {
        source::set_record(&mut self.records, record);
    }

    pub fn remove_record(&mut self, source: &Source) -> Option<AreaRecord> {
        source::remove_record(&mut self.records, source)
    }

    /// True if a record comes from a user.
    pub fn has_local_edits(&self) -> bool {
        source::has_local_edits(&self.records)
    }

    pub fn names(&self) -> Vec<(&Source, &Names)> {
        self.records
            .iter()
            .filter(|r| r.names != Names::default())
            .map(|r| (&r.info.source, &r.names))
            .collect()
    }

    pub fn places(&self) -> Vec<(&Source, &Place)> {
        self.records
            .iter()
            .filter_map(|r| Some((&r.info.source, r.place.as_ref()?)))
            .collect()
    }
}

impl AreaRecord {
    /// All other fields are empty.
    pub fn new(info: SourceInfo, kind: AreaKind) -> AreaRecord {
        AreaRecord {
            info,
            names: Names::default(),
            kind,
            place: None,
            description: None,
            parents: Vec::new(),
        }
    }
}

impl Record for AreaRecord {
    fn source(&self) -> &Source {
        &self.info.source
    }
}
