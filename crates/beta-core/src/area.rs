//! A climbing area, and what each source says about it.

use crate::route::{Hazard, Names, Place, main_name, other_names};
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
    /// Hazards of the area itself, not those of its climbs.
    pub hazards: Vec<Hazard>,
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

    /// The main name of the first record that has one. For lists.
    pub fn name(&self) -> Option<&str> {
        main_name(self.records.iter().map(|r| &r.names))
    }

    /// Every main or other name in any record, except the one that [`Area::name`]
    /// returns. Each text once.
    pub fn other_names(&self) -> Vec<&str> {
        other_names(self.records.iter().map(|r| &r.names))
    }

    /// The type of the first record. For lists.
    pub fn kind(&self) -> Option<AreaKind> {
        self.records.first().map(|r| r.kind)
    }

    /// The position of the first record that has one. For lists.
    pub fn place(&self) -> Option<&Place> {
        self.records.iter().find_map(|r| r.place.as_ref())
    }

    /// A record has a hazard. Those of the climbs in the area do not count.
    pub fn has_hazards(&self) -> bool {
        self.records.iter().any(|r| !r.hazards.is_empty())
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
            hazards: Vec::new(),
            parents: Vec::new(),
        }
    }
}

impl Record for AreaRecord {
    fn source(&self) -> &Source {
        &self.info.source
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::route::PlaceKind;
    use crate::source::OsmKind;

    #[test]
    fn a_list_takes_each_value_from_the_first_record_that_has_it() {
        let record = |id, kind| {
            let info = SourceInfo {
                source: Source::Osm(OsmKind::Node, id),
                version: None,
                license: "ODbL-1.0".to_string(),
                synced_at: "2026-12-24T00:00:00Z".to_string(),
                original: BTreeMap::new(),
            };
            AreaRecord::new(info, kind)
        };
        let mut area = Area::new("a1".to_string());
        assert_eq!((area.name(), area.kind(), area.place()), (None, None, None));

        area.set_record(record(1, AreaKind::Boulder));
        assert_eq!((area.name(), area.place()), (None, None));
        for (id, name) in [(2, "Wall"), (3, "The Wall")] {
            let mut record = record(id, AreaKind::Crag);
            record.names.main = Some(name.to_string());
            record.place = Some(Place {
                latitude: id as f64,
                longitude: 0.0,
                what: PlaceKind::Centre,
            });
            area.set_record(record);
        }
        assert_eq!(area.name(), Some("Wall"));
        assert_eq!(area.other_names(), ["The Wall"]);
        assert_eq!(area.kind(), Some(AreaKind::Boulder));
        assert_eq!(area.place().map(|place| place.latitude), Some(2.0));
    }
}
