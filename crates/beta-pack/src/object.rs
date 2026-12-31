//! Puts the stored objects of an ID together into a climb or an area.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::{Area, AreaRecord};
use beta_core::openbeta::{OpenBetaObject, read_area, read_climb};
use beta_core::osm::{self, OsmObject, OsmRecord};
use beta_core::osm_join::{OsmElement, OsmId, What, group_from_links, objects};
use beta_core::route::{Route, RouteRecord};
use beta_core::source::{OpenBetaKind, OsmKind, Source};
use uuid::Uuid;

use crate::collect::{to_map, to_set};

/// A climb or an area. `missing_since` is empty if at least one object is current.
/// Otherwise it has the time for every object. UTC, as in `SourceInfo::synced_at`.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub item: T,
    pub missing_since: BTreeMap<Source, String>,
    /// When each OSM object was last edited. UTC, in the same form.
    pub edited_at: BTreeMap<Source, String>,
}

/// The key of an OpenBeta object.
pub type OpenBetaId = (OpenBetaKind, String);

/// Stored objects of any number of IDs.
pub struct Objects {
    /// Also the current lines in the relations among them, linked or not. A line in a
    /// relation that is not one of these was not read.
    pub osm: BTreeMap<OsmId, Stored<OsmElement>>,
    pub openbeta: BTreeMap<OpenBetaId, Stored<OpenBetaObject>>,
}

/// A stored object, with its times.
#[derive(Clone)]
pub struct Stored<T> {
    pub object: T,
    pub synced_at: String,
    pub missing_since: Option<String>,
    /// `None` for OpenBeta, which does not say it.
    pub edited_at: Option<String>,
}

/// The objects of one ID.
#[derive(Default)]
pub struct Links {
    pub main: Option<Source>,
    pub osm: BTreeSet<OsmId>,
    pub openbeta: BTreeSet<OpenBetaId>,
}

impl Links {
    /// Returns false for a source that no climb or area is linked to.
    pub fn add(&mut self, source: Source, is_main: bool) -> bool {
        match &source {
            Source::Osm(kind, number) => self.osm.insert((*kind, *number)),
            Source::OpenBeta(kind, uuid) => self.openbeta.insert((*kind, uuid.clone())),
            Source::Commons(_) | Source::User(_) => return false,
        };
        if is_main {
            self.main = Some(source);
        }
        true
    }

    /// If at least one object is not gone. Objects that are gone don't count then.
    pub fn is_current(&self, objects: &Objects) -> bool {
        let osm = self.osm.iter().filter_map(|id| objects.osm.get(id));
        let openbeta = self.openbeta.iter();
        let mut openbeta = openbeta.filter_map(|id| objects.openbeta.get(id));
        osm.map(|o| &o.missing_since).any(Option::is_none)
            || openbeta.any(|o| o.missing_since.is_none())
    }
}

/// `None` if the ID has no object that is a climb.
pub fn route(id: Uuid, links: &Links, objects: &Objects) -> Option<Loaded<Route>> {
    let read = |object: &Object| -> Option<RouteRecord> {
        match object {
            Object::Osm(object, synced_at, pitches) => match osm::read(object, synced_at)? {
                OsmRecord::Route(mut record) => {
                    // A pitch can be older than its climb, if it was gone earlier.
                    for info in record.pitches.iter_mut().filter_map(|p| p.info.as_mut()) {
                        if let Some(time) = pitches.get(&info.source) {
                            info.synced_at.clone_from(time);
                        }
                    }
                    Some(record)
                }
                OsmRecord::Area(_) => None,
            },
            Object::OpenBeta(OpenBetaKind::Climb, object, synced_at) => {
                Some(read_climb(object, synced_at))
            }
            Object::OpenBeta(OpenBetaKind::Area, ..) => None,
        }
    };
    let route = |id: String, records: Vec<RouteRecord>| {
        let mut route = Route::new(id);
        records.into_iter().for_each(|r| route.set_record(r));
        route
    };
    make(id, links, What::Route, objects, read, route)
}

/// `None` if the ID has no object that is an area.
pub fn area(id: Uuid, links: &Links, objects: &Objects) -> Option<Loaded<Area>> {
    let read = |object: &Object| -> Option<AreaRecord> {
        match object {
            Object::Osm(object, synced_at, _) => match osm::read(object, synced_at)? {
                OsmRecord::Area(record) => Some(record),
                OsmRecord::Route(_) => None,
            },
            Object::OpenBeta(OpenBetaKind::Area, object, synced_at) => {
                Some(read_area(object, synced_at))
            }
            Object::OpenBeta(OpenBetaKind::Climb, ..) => None,
        }
    };
    let area = |id: String, records: Vec<AreaRecord>| {
        let mut area = Area::new(id);
        records.into_iter().for_each(|r| area.set_record(r));
        area
    };
    make(id, links, What::Area, objects, read, area)
}

/// One object as `beta-core` reads it, and when it was synced.
enum Object {
    /// Also when each of its pitches was synced.
    Osm(OsmObject, String, BTreeMap<Source, String>),
    OpenBeta(OpenBetaKind, OpenBetaObject, String),
}

fn make<R, T>(
    id: Uuid,
    links: &Links,
    what: What,
    stored: &Objects,
    read: impl Fn(&Object) -> Option<R>,
    make: impl Fn(String, Vec<R>) -> T,
) -> Option<Loaded<T>> {
    let (objects, missing_since) = objects_of(links, what, stored);
    let records: Vec<R> = objects.iter().filter_map(&read).collect();
    if records.is_empty() {
        return None;
    }
    let edited_at = links.osm.iter().filter_map(|id| {
        let stored = stored.osm.get(id)?;
        Some((osm_source(stored), stored.edited_at.clone()?))
    });
    Some(Loaded {
        item: make(id.to_string(), records),
        missing_since,
        edited_at: to_map(edited_at),
    })
}

/// The main object, then the other OSM objects, and then OpenBeta. Leaves out all
/// objects that are gone, unless all are.
fn objects_of(
    links: &Links,
    what: What,
    stored: &Objects,
) -> (Vec<Object>, BTreeMap<Source, String>) {
    let Objects { osm, openbeta } = stored;
    let current_line = |id: &OsmId| {
        let line = osm.get(id).filter(|_| id.0 == OsmKind::Way)?;
        line.missing_since.is_none().then(|| line.object.clone())
    };
    let mut osm: Vec<&Stored<OsmElement>> = links.osm.iter().filter_map(|id| osm.get(id)).collect();
    let mut openbeta: Vec<(OpenBetaKind, &Stored<OpenBetaObject>)> = links
        .openbeta
        .iter()
        .filter_map(|key| Some((key.0, openbeta.get(key)?)))
        .collect();
    let mut missing_since = BTreeMap::new();
    if links.is_current(stored) {
        osm.retain(|o| o.missing_since.is_none());
        openbeta.retain(|(_, o)| o.missing_since.is_none());
    } else {
        let osm = osm.iter().map(|o| (osm_source(o), &o.missing_since));
        let openbeta = openbeta
            .iter()
            .map(|(kind, o)| (openbeta_source(*kind, o), &o.missing_since));
        for (source, time) in osm.chain(openbeta) {
            missing_since.extend(time.clone().map(|time| (source, time)));
        }
    }

    let is_main = |source: Source| links.main.as_ref() == Some(&source);
    // Relations, ways, nodes, and then by number.
    osm.sort_by_key(|o| {
        let (kind, number) = o.object.id();
        (!is_main(osm_source(o)), std::cmp::Reverse(kind), number)
    });
    openbeta.sort_by_key(|(kind, o)| !is_main(openbeta_source(*kind, o)));

    let mut found = Vec::new();
    if let Some((first, _)) = osm.split_first() {
        let linked = to_set(osm.iter().map(|o| o.object.id()));
        let members = osm.iter().flat_map(|o| &o.object.members);
        let elements = to_map(
            members
                .filter_map(|id| Some((*id, current_line(id)?)))
                .chain(osm.iter().map(|o| (o.object.id(), o.object.clone()))),
        );
        let group = group_from_links(what, first.object.id(), &linked, &elements);
        let synced_at = to_map(osm.iter().map(|o| (o.object.id(), o.synced_at.as_str())));
        for object in objects(&group, &elements) {
            let time = |object: &OsmObject| {
                let time = synced_at.get(&(object.kind, object.id));
                time.copied().unwrap_or(&first.synced_at).to_string()
            };
            let pitches = object.members.iter();
            let pitches = pitches.map(|pitch| (Source::Osm(pitch.kind, pitch.id), time(pitch)));
            let pitches = to_map(pitches);
            let time = time(&object);
            found.push(Object::Osm(object, time, pitches));
        }
    }
    let from_openbeta = openbeta
        .into_iter()
        .map(|(kind, o)| Object::OpenBeta(kind, o.object.clone(), o.synced_at.clone()));
    // The imports never link an OSM object to the ID of an OpenBeta object.
    if matches!(links.main, Some(Source::OpenBeta(..))) {
        found = from_openbeta.chain(found).collect();
    } else {
        found.extend(from_openbeta);
    }
    (found, missing_since)
}

fn osm_source(stored: &Stored<OsmElement>) -> Source {
    Source::Osm(stored.object.kind, stored.object.id)
}

fn openbeta_source(kind: OpenBetaKind, stored: &Stored<OpenBetaObject>) -> Source {
    Source::OpenBeta(kind, stored.object.uuid.clone())
}
