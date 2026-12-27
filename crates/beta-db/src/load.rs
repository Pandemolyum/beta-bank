//! Loads complete climbs and areas.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::{Area, AreaRecord};
use beta_core::openbeta::{OpenBetaObject, read_area, read_climb};
use beta_core::osm::{self, OsmObject, OsmRecord};
use beta_core::osm_join::{OsmElement, OsmId, What, group_from_links, objects};
use beta_core::route::{Route, RouteRecord};
use beta_core::source::{OpenBetaKind, OsmKind, Source};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::Error;
use crate::object::{columns, load_members, openbeta_object, osm_element, what_text};

/// A climb or an area. `missing_since` is empty if at least one object is current.
/// Otherwise it has the time for every object. UTC, as in `SourceInfo::synced_at`.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub item: T,
    pub missing_since: BTreeMap<Source, String>,
    /// When each OSM object was last edited. UTC, in the same form.
    pub edited_at: BTreeMap<Source, String>,
}

/// The ID that counts, or `None` if there is no such climb or area.
pub async fn resolve(db: &mut PgConnection, id: Uuid, what: What) -> Result<Option<Uuid>, Error> {
    // Each step goes to an ID that was not visited yet, so a loop ends.
    let id = sqlx::query_scalar(
        "WITH RECURSIVE follow (id, seen) AS (
             SELECT id, ARRAY[id] FROM climbing_id WHERE id = $1 AND what = $2
             UNION ALL
             SELECT p.id, f.seen || p.id FROM follow f
             JOIN source_link m ON m.id = f.id AND m.is_main
             CROSS JOIN LATERAL (
                 SELECT id FROM source_link
                 WHERE source = m.source AND NOT is_main ORDER BY id LIMIT 1
             ) p
             WHERE NOT p.id = ANY (f.seen)
         )
         SELECT id FROM follow ORDER BY cardinality(seen) DESC LIMIT 1",
    )
    .bind(id)
    .bind(what_text(what))
    .fetch_optional(db)
    .await?;
    Ok(id)
}

/// In the order of `ids`. IDs without objects are left out.
pub async fn routes(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Route>>, Error> {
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
    load(db, ids, What::Route, read, route).await
}

/// In the order of `ids`. IDs without objects are left out.
pub async fn areas(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Area>>, Error> {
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
    load(db, ids, What::Area, read, area).await
}

/// One object as `beta-core` reads it, and when it was synced.
enum Object {
    /// Also when each of its pitches was synced.
    Osm(OsmObject, String, BTreeMap<Source, String>),
    OpenBeta(OpenBetaKind, OpenBetaObject, String),
}

/// A stored object, with its times.
#[derive(Clone)]
struct Stored<T> {
    object: T,
    synced_at: String,
    missing_since: Option<String>,
    /// `None` for OpenBeta, which does not say it.
    edited_at: Option<String>,
}

/// The objects of one ID.
#[derive(Default)]
struct Links {
    main: Option<Source>,
    osm: BTreeSet<OsmId>,
    openbeta: BTreeSet<(OpenBetaKind, String)>,
}

/// Uses the same number of queries for any number of IDs.
async fn load<R, T>(
    db: &mut PgConnection,
    ids: &[Uuid],
    what: What,
    read: impl Fn(&Object) -> Option<R>,
    make: impl Fn(String, Vec<R>) -> T,
) -> Result<Vec<Loaded<T>>, Error> {
    let links = load_links(db, ids).await?;
    let osm = load_osm(db, links.values().flat_map(|links| &links.osm)).await?;
    let lines = load_current_lines(db, osm.keys()).await?;
    let openbeta = load_openbeta(db, links.values().flat_map(|links| &links.openbeta)).await?;

    let mut loaded = Vec::new();
    for id in ids {
        let Some(links) = links.get(id) else {
            continue;
        };
        let (objects, missing_since) = objects_of(links, what, &osm, &lines, &openbeta);
        let records: Vec<R> = objects.iter().filter_map(&read).collect();
        if !records.is_empty() {
            let edited_at = links.osm.iter().filter_map(|id| {
                let stored = osm.get(id)?;
                Some((osm_source(stored), stored.edited_at.clone()?))
            });
            loaded.push(Loaded {
                item: make(id.to_string(), records),
                missing_since,
                edited_at: edited_at.collect(),
            });
        }
    }
    Ok(loaded)
}

/// The main object, then the other OSM objects, and then OpenBeta. Leaves out all
/// objects that are gone, unless all are.
fn objects_of(
    links: &Links,
    what: What,
    osm: &BTreeMap<OsmId, Stored<OsmElement>>,
    lines: &BTreeMap<OsmId, OsmElement>,
    openbeta: &BTreeMap<(OpenBetaKind, String), Stored<OpenBetaObject>>,
) -> (Vec<Object>, BTreeMap<Source, String>) {
    let mut osm: Vec<&Stored<OsmElement>> = links.osm.iter().filter_map(|id| osm.get(id)).collect();
    let mut openbeta: Vec<(OpenBetaKind, &Stored<OpenBetaObject>)> = links
        .openbeta
        .iter()
        .filter_map(|key| Some((key.0, openbeta.get(key)?)))
        .collect();
    let mut missing_since = BTreeMap::new();
    let is_any_current = osm.iter().any(|o| o.missing_since.is_none())
        || openbeta.iter().any(|(_, o)| o.missing_since.is_none());
    if is_any_current {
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
        let linked: BTreeSet<OsmId> = osm.iter().map(|o| o.object.id()).collect();
        let members = osm.iter().flat_map(|o| &o.object.members);
        let elements: BTreeMap<OsmId, OsmElement> = members
            .filter_map(|id| Some((*id, lines.get(id)?.clone())))
            .chain(osm.iter().map(|o| (o.object.id(), o.object.clone())))
            .collect();
        let group = group_from_links(what, first.object.id(), &linked, &elements);
        let synced_at: BTreeMap<OsmId, &str> = osm
            .iter()
            .map(|o| (o.object.id(), o.synced_at.as_str()))
            .collect();
        for object in objects(&group, &elements) {
            let time = |object: &OsmObject| {
                let time = synced_at.get(&(object.kind, object.id));
                time.copied().unwrap_or(&first.synced_at).to_string()
            };
            let pitches = object.members.iter();
            let pitches = pitches
                .map(|pitch| (Source::Osm(pitch.kind, pitch.id), time(pitch)))
                .collect();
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

async fn load_links(db: &mut PgConnection, ids: &[Uuid]) -> Result<BTreeMap<Uuid, Links>, Error> {
    let rows: Vec<(Uuid, String, bool)> =
        sqlx::query_as("SELECT id, source, is_main FROM source_link WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(db)
            .await?;
    let mut links: BTreeMap<Uuid, Links> = BTreeMap::new();
    for (id, text, is_main) in rows {
        let links = links.entry(id).or_default();
        let source = Source::parse(&text);
        match &source {
            Some(Source::Osm(kind, number)) => {
                links.osm.insert((*kind, *number));
            }
            Some(Source::OpenBeta(kind, uuid)) => {
                links.openbeta.insert((*kind, uuid.clone()));
            }
            Some(Source::Commons(_) | Source::User(_)) | None => {
                return Err(Error::Data(format!("unknown source: {text}")));
            }
        }
        if is_main {
            links.main = source;
        }
    }
    Ok(links)
}

/// With the members of the relations.
async fn load_osm(
    db: &mut PgConnection,
    ids: impl Iterator<Item = &OsmId>,
) -> Result<BTreeMap<OsmId, Stored<OsmElement>>, Error> {
    let ids: BTreeSet<&OsmId> = ids.collect();
    let (kinds, numbers) = columns(ids)?;
    let rows = sqlx::query(
        "SELECT kind, osm_id, version, ST_Y(place) AS latitude, ST_X(place) AS longitude,
                tags, node_ids,
                to_char(synced_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS synced_at,
                to_char(missing_since AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS missing_since,
                to_char(edited_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS edited_at
         FROM osm_object JOIN unnest($1::text[], $2::bigint[]) AS a (kind, osm_id)
         USING (kind, osm_id)",
    )
    .bind(kinds)
    .bind(numbers)
    .fetch_all(&mut *db)
    .await?;
    let mut elements = BTreeMap::new();
    let mut times: BTreeMap<OsmId, (String, Option<String>, String)> = BTreeMap::new();
    for row in &rows {
        let element = osm_element(row)?;
        let missing_since = row.try_get("missing_since")?;
        let (synced_at, edited_at) = (row.try_get("synced_at")?, row.try_get("edited_at")?);
        times.insert(element.id(), (synced_at, missing_since, edited_at));
        elements.insert(element.id(), element);
    }
    load_members(db, &mut elements).await?;
    let stored = elements.into_iter().zip(times.into_values());
    Ok(stored
        .map(|((id, object), (synced_at, missing_since, edited_at))| {
            let stored = Stored {
                object,
                synced_at,
                missing_since,
                edited_at: Some(edited_at),
            };
            (id, stored)
        })
        .collect())
}

/// The lines in the relations among `ids` that are not gone, also those that are
/// not linked. A line in a relation that is not one of them was not read.
async fn load_current_lines(
    db: &mut PgConnection,
    ids: impl Iterator<Item = &OsmId>,
) -> Result<BTreeMap<OsmId, OsmElement>, Error> {
    let relations = ids.filter(|(kind, _)| *kind == OsmKind::Relation);
    let (_, relations) = columns(relations)?;
    let rows = sqlx::query(
        "SELECT kind, osm_id, version, ST_Y(place) AS latitude, ST_X(place) AS longitude,
                tags, node_ids
         FROM osm_object
         WHERE missing_since IS NULL AND kind = 'way' AND osm_id IN (
             SELECT osm_id FROM osm_member WHERE relation_id = ANY($1) AND kind = 'way'
         )",
    )
    .bind(relations)
    .fetch_all(db)
    .await?;
    let elements = rows.iter().map(|row| {
        let element = osm_element(row)?;
        Ok((element.id(), element))
    });
    elements.collect()
}

async fn load_openbeta(
    db: &mut PgConnection,
    keys: impl Iterator<Item = &(OpenBetaKind, String)>,
) -> Result<BTreeMap<(OpenBetaKind, String), Stored<OpenBetaObject>>, Error> {
    let sources: BTreeSet<&(OpenBetaKind, String)> = keys.collect();
    let (kinds, uuids): (Vec<&str>, Vec<&str>) = sources
        .iter()
        .map(|(kind, uuid)| (openbeta_kind_text(*kind), uuid.as_str()))
        .unzip();
    let rows = sqlx::query(
        "SELECT kind, uuid::text AS uuid, parent::text AS parent,
                ST_Y(place) AS latitude, ST_X(place) AS longitude, fields,
                to_char(synced_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS synced_at,
                to_char(missing_since AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS missing_since
         FROM openbeta_object
         JOIN unnest($1::text[], $2::text[]::uuid[]) AS a (kind, uuid) USING (kind, uuid)",
    )
    .bind(kinds)
    .bind(uuids)
    .fetch_all(db)
    .await?;
    let objects = rows.iter().map(|row| {
        let kind = match row.try_get("kind")? {
            "climb" => OpenBetaKind::Climb,
            "area" => OpenBetaKind::Area,
            other => return Err(Error::Data(format!("unknown kind of object: {other}"))),
        };
        let stored = Stored {
            object: openbeta_object(row)?,
            synced_at: row.try_get("synced_at")?,
            missing_since: row.try_get("missing_since")?,
            edited_at: None,
        };
        Ok(((kind, stored.object.uuid.clone()), stored))
    });
    objects.collect()
}

fn openbeta_kind_text(kind: OpenBetaKind) -> &'static str {
    match kind {
        OpenBetaKind::Area => "area",
        OpenBetaKind::Climb => "climb",
    }
}
