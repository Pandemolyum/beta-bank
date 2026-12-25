//! Gives every OpenBeta object its ID, and connects it to the OSM climb or area
//! that is the same. The last step of both imports.
//!
//! Every OpenBeta object is the main object of its own ID, and that link is never
//! changed. One with a match is also a part of the ID of the OSM climb or area.
//! The part links are made again by every import, so they depend only on the data.
//! The area tree follows from the matches, so it is made here too.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::openbeta::{OpenBetaObject, read_climb};
use beta_core::osm::{self, OsmRecord};
use beta_core::osm_join::{Group, OsmElement, OsmId, What, join, objects};
use beta_core::route::RouteRecord;
use beta_core::source::{OpenBetaKind, OsmKind, Source};
use beta_core::source_match::{Matches, Pair, distance, match_sources, osm_name};
use sqlx::types::Json;

use crate::Error;
use crate::region::Region;
use crate::report::{MatchCounts, MatchLine, MatchReport, Named, TreeReport};
use crate::store::{Tx, read_id, source};
use crate::tree_store;

/// The ID that each OpenBeta object is a part of, by the text form of its source.
type PartLinks = BTreeMap<String, String>;

/// The columns of `openbeta_object` that [`openbeta_object`] reads: UUID, parent,
/// latitude, longitude and fields.
pub(crate) type OpenBetaColumns = (
    String,
    Option<String>,
    Option<f64>,
    Option<f64>,
    Json<BTreeMap<String, String>>,
);

/// The current objects of a region, from both sources.
pub(crate) struct Data {
    pub groups: Vec<Group>,
    pub elements: BTreeMap<OsmId, OsmElement>,
    pub areas: Vec<OpenBetaObject>,
    pub climbs: Vec<OpenBetaObject>,
}

/// Returns `None` if the region has no OpenBeta data. The `import_run` of this
/// import must be there already.
pub async fn link(tx: &mut Tx<'_>, region: &Region) -> Result<Option<MatchReport>, Error> {
    let areas = load_openbeta(tx, region, "area").await?;
    let climbs = load_openbeta(tx, region, "climb").await?;
    if areas.is_empty() && climbs.is_empty() {
        return Ok(None);
    }
    let elements = load_osm(tx, region).await?;
    let data = Data {
        groups: join(&elements).groups,
        elements,
        areas,
        climbs,
    };
    let matches = match_sources(&data.groups, &data.elements, &data.areas, &data.climbs);

    create_ids(tx, region).await?;
    let before = load_part_links(tx, &data).await?;
    let after = wanted_part_links(tx, &matches).await?;
    replace_part_links(tx, &before, &after).await?;
    let tree = tree_store::store(tx, region, &data, &matches).await?;
    Ok(Some(MatchReport {
        tree,
        ..report(&data, &matches, &before, &after)
    }))
}

async fn load_openbeta(
    tx: &mut Tx<'_>,
    region: &Region,
    kind: &str,
) -> Result<Vec<OpenBetaObject>, Error> {
    let rows: Vec<OpenBetaColumns> = sqlx::query_as(
        "SELECT uuid::text, parent::text, ST_Y(place), ST_X(place), fields
         FROM openbeta_object
         WHERE region = $1 AND kind = $2 AND missing_since IS NULL ORDER BY uuid",
    )
    .bind(region.name)
    .bind(kind)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().map(openbeta_object).collect())
}

pub(crate) fn openbeta_object(
    (uuid, parent, latitude, longitude, Json(fields)): OpenBetaColumns,
) -> OpenBetaObject {
    OpenBetaObject {
        uuid,
        parent,
        latitude,
        longitude,
        fields,
    }
}

/// Loads the objects of the last answer from OSM. These are the objects that the
/// OSM import joined, so every group has an ID.
async fn load_osm(tx: &mut Tx<'_>, region: &Region) -> Result<BTreeMap<OsmId, OsmElement>, Error> {
    type Columns = (
        String,
        i64,
        i32,
        f64,
        f64,
        Json<BTreeMap<String, String>>,
        Vec<i64>,
    );
    let rows: Vec<Columns> = sqlx::query_as(
        "SELECT kind, osm_id, version, ST_Y(place), ST_X(place), tags, node_ids
         FROM osm_object
         WHERE missing_since IS NULL AND synced_at =
             (SELECT max(data_time) FROM import_run WHERE region = $1 AND source = 'osm')",
    )
    .bind(region.name)
    .fetch_all(&mut **tx)
    .await?;
    let mut elements = BTreeMap::new();
    let mut relations = Vec::new();
    for (kind, osm_id, version, latitude, longitude, Json(tags), nodes) in rows {
        let id = read_id(&kind, osm_id)?;
        if id.0 == OsmKind::Relation {
            relations.push(osm_id);
        }
        let nodes: Result<Vec<u64>, _> = nodes.into_iter().map(u64::try_from).collect();
        elements.insert(
            id,
            OsmElement {
                kind: id.0,
                id: id.1,
                version: u32::try_from(version)?,
                latitude,
                longitude,
                tags,
                nodes: nodes?,
                members: Vec::new(),
            },
        );
    }
    let members: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT relation_id, kind, osm_id FROM osm_member
         WHERE relation_id = ANY($1) ORDER BY relation_id, position",
    )
    .bind(relations)
    .fetch_all(&mut **tx)
    .await?;
    for (relation, kind, osm_id) in members {
        let relation = (OsmKind::Relation, u64::try_from(relation)?);
        if let Some(relation) = elements.get_mut(&relation) {
            relation.members.push(read_id(&kind, osm_id)?);
        }
    }
    Ok(elements)
}

/// Creates an ID for each OpenBeta object that has none, also for the areas above
/// the region.
async fn create_ids(tx: &mut Tx<'_>, region: &Region) -> Result<(), Error> {
    sqlx::query(
        "WITH object AS (
             SELECT kind, 'openbeta/' || kind || '/' || uuid AS source
             FROM openbeta_object WHERE region = $1 OR region IS NULL
         ), new AS MATERIALIZED (
             SELECT kind, source, uuidv7() AS id FROM object
             WHERE NOT EXISTS (
                 SELECT FROM source_link l WHERE l.source = object.source AND l.is_main
             )
         ), new_id AS (
             INSERT INTO climbing_id (id, what)
             SELECT id, CASE kind WHEN 'climb' THEN 'route' ELSE 'area' END FROM new
         )
         INSERT INTO source_link (source, id, is_main) SELECT source, id, true FROM new",
    )
    .bind(region.name)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Objects that are gone keep their links, so these are not loaded.
async fn load_part_links(tx: &mut Tx<'_>, data: &Data) -> Result<PartLinks, Error> {
    let areas = data.areas.iter().map(|area| area_source(&area.uuid));
    let climbs = data.climbs.iter().map(|climb| climb_source(&climb.uuid));
    let sources: Vec<String> = areas.chain(climbs).collect();
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT source, id::text FROM source_link WHERE NOT is_main AND source = ANY($1)",
    )
    .bind(sources)
    .fetch_all(&mut **tx)
    .await?;
    Ok(links.into_iter().collect())
}

/// One link for each match, to the ID with the OSM climb or area as main object.
async fn wanted_part_links(tx: &mut Tx<'_>, matches: &Matches) -> Result<PartLinks, Error> {
    let climbs = matches.climbs.iter();
    let climbs = climbs.map(|(osm, uuid)| (source(*osm), climb_source(uuid)));
    let areas = matches.areas.iter();
    let areas = areas.map(|(osm, uuid)| (source(*osm), area_source(uuid)));
    let pairs: Vec<(String, String)> = climbs.chain(areas).collect();
    let osm: Vec<&str> = pairs.iter().map(|(osm, _)| osm.as_str()).collect();
    let ids: Vec<(String, String)> = sqlx::query_as(
        "SELECT source, id::text FROM source_link WHERE is_main AND source = ANY($1)",
    )
    .bind(osm)
    .fetch_all(&mut **tx)
    .await?;
    let ids: BTreeMap<String, String> = ids.into_iter().collect();
    pairs
        .into_iter()
        .map(|(osm, openbeta)| {
            let id = ids.get(&osm).ok_or_else(|| format!("{osm} has no ID"))?;
            Ok((openbeta, id.clone()))
        })
        .collect()
}

async fn replace_part_links(
    tx: &mut Tx<'_>,
    before: &PartLinks,
    after: &PartLinks,
) -> Result<(), Error> {
    let sources: Vec<&String> = before.keys().collect();
    sqlx::query("DELETE FROM source_link WHERE NOT is_main AND source = ANY($1)")
        .bind(sources)
        .execute(&mut **tx)
        .await?;
    let (sources, ids): (Vec<&String>, Vec<&String>) = after.iter().unzip();
    sqlx::query(
        "INSERT INTO source_link (source, id, is_main)
         SELECT source, id::uuid, false FROM unnest($1::text[], $2::text[]) AS a (source, id)",
    )
    .bind(sources)
    .bind(ids)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn report(data: &Data, matches: &Matches, before: &PartLinks, after: &PartLinks) -> MatchReport {
    let groups: BTreeMap<OsmId, &Group> = data.groups.iter().map(|g| (g.main, g)).collect();
    let area_by_uuid = by_uuid(&data.areas);
    let climb_by_uuid = by_uuid(&data.climbs);
    let line = |kind: OpenBetaKind| {
        let by_uuid = match kind {
            OpenBetaKind::Area => &area_by_uuid,
            OpenBetaKind::Climb => &climb_by_uuid,
        };
        let groups = &groups;
        move |(osm, uuid): &Pair| {
            let group = groups.get(osm)?;
            let openbeta = by_uuid.get(uuid.as_str())?;
            let (osm_grades, openbeta_grades) = match kind {
                OpenBetaKind::Area => (String::new(), String::new()),
                OpenBetaKind::Climb => {
                    (osm_grades(group, data), grades(&[read_climb(openbeta, "")]))
                }
            };
            Some(MatchLine {
                osm: *osm,
                openbeta: Source::OpenBeta(kind, uuid.clone()).to_string(),
                metres: distance(data.elements.get(osm)?, openbeta),
                osm_name: osm_name(group, &data.elements).unwrap_or_default().into(),
                openbeta_name: openbeta.name().unwrap_or_default().into(),
                osm_grades,
                openbeta_grades,
            })
        }
    };
    let climb_lines = |pairs: &[Pair]| -> Vec<MatchLine> {
        pairs.iter().filter_map(line(OpenBetaKind::Climb)).collect()
    };
    let area_lines = |pairs: &[Pair]| -> Vec<MatchLine> {
        pairs.iter().filter_map(line(OpenBetaKind::Area)).collect()
    };

    let named = |id: OsmId| Named {
        object: id,
        name: data
            .elements
            .get(&id)
            .and_then(|e| e.tags.get("name"))
            .cloned(),
    };
    let linked: BTreeSet<OsmId> = matches
        .areas
        .iter()
        .chain(&matches.inside)
        .map(|(osm, _)| *osm)
        .collect();
    let osm = |what: What| data.groups.iter().filter(move |group| group.what == what);
    let split_areas = matches.split_areas.iter().map(|(area, crags)| {
        let crags = crags.iter().map(|uuid| area_source(uuid)).collect();
        (named(*area), crags)
    });
    let mut found = climb_lines(&matches.climbs);
    found.extend(area_lines(&matches.areas));
    found.sort_by_cached_key(|line| source(line.osm));
    let mut unclear = climb_lines(&matches.unclear_climbs);
    unclear.extend(area_lines(&matches.unclear_areas));
    MatchReport {
        climbs: counts(
            matches.climbs.len(),
            osm(What::Route).count(),
            data.climbs.len(),
            &climb_source(""),
            (before, after),
        ),
        areas: counts(
            matches.areas.len(),
            osm(What::Area).count(),
            data.areas.len(),
            &area_source(""),
            (before, after),
        ),
        unclear,
        inside: area_lines(&matches.inside),
        split_areas: split_areas.collect(),
        areas_without_link: osm(What::Area)
            .map(|group| group.main)
            .filter(|area| !linked.contains(area))
            .map(named)
            .collect(),
        matches: found,
        list: None,
        tree: TreeReport::default(),
    }
}

/// `prefix` is the start of the sources that count.
fn counts(
    matched: usize,
    osm: usize,
    openbeta: usize,
    prefix: &str,
    (before, after): (&PartLinks, &PartLinks),
) -> MatchCounts {
    let of_kind = |links: &PartLinks, is_wanted: &dyn Fn(&str, &str) -> bool| {
        let links = links
            .iter()
            .filter(|(source, _)| source.starts_with(prefix));
        links.filter(|(source, id)| is_wanted(source, id)).count()
    };
    MatchCounts {
        matched,
        only_osm: osm - matched,
        only_openbeta: openbeta - matched,
        new: of_kind(after, &|source, _| !before.contains_key(source)),
        lost: of_kind(before, &|source, _| !after.contains_key(source)),
        moved: of_kind(after, &|source, id| {
            before.get(source).is_some_and(|before| before != id)
        }),
    }
}

pub(crate) fn by_uuid(objects: &[OpenBetaObject]) -> BTreeMap<&str, &OpenBetaObject> {
    objects.iter().map(|o| (o.uuid.as_str(), o)).collect()
}

fn osm_grades(group: &Group, data: &Data) -> String {
    let records: Vec<RouteRecord> = objects(group, &data.elements)
        .iter()
        .filter_map(|object| match osm::read(object, "") {
            Some(OsmRecord::Route(record)) => Some(record),
            _ => None,
        })
        .collect();
    grades(&records)
}

/// Each text once, as the source writes it.
fn grades(records: &[RouteRecord]) -> String {
    let mut texts: Vec<&str> = Vec::new();
    for grade in records.iter().flat_map(|record| &record.grades) {
        if !texts.contains(&grade.text()) {
            texts.push(grade.text());
        }
    }
    texts.join(", ")
}

fn climb_source(uuid: &str) -> String {
    Source::OpenBeta(OpenBetaKind::Climb, uuid.to_string()).to_string()
}

fn area_source(uuid: &str) -> String {
    Source::OpenBeta(OpenBetaKind::Area, uuid.to_string()).to_string()
}
