//! Loads complete climbs and areas.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::Area;
use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::{OsmElement, OsmId, What};
use beta_core::route::Route;
use beta_core::source::{OpenBetaKind, OsmKind, Source};
pub use beta_pack::object::Loaded;
use beta_pack::object::{self, Links, Objects, OpenBetaId, Stored};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, PgConnection, Row};
use uuid::Uuid;

use crate::Error;
use crate::object::{columns, load_members, openbeta_object, osm_element, what_text};

/// The ID that counts, or `None` if there is no such climb or area.
pub async fn resolve(db: &mut PgConnection, id: Uuid, what: What) -> Result<Option<Uuid>, Error> {
    let known: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM climbing_id WHERE id = $1 AND what = $2")
            .bind(id)
            .bind(what_text(what))
            .fetch_all(&mut *db)
            .await?;
    Ok(resolve_all(db, &known).await?.remove(&id))
}

/// The IDs that count, by ID. Takes climbs and areas. Unknown IDs are left out.
pub async fn resolve_all(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, Uuid>, Error> {
    // Each step goes to an ID that was not visited yet, so a loop ends.
    let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "WITH RECURSIVE follow (start, id, seen) AS (
             SELECT id, id, ARRAY[id] FROM climbing_id WHERE id = ANY($1)
             UNION ALL
             SELECT f.start, p.id, f.seen || p.id FROM follow f
             JOIN source_link m ON m.id = f.id AND m.is_main
             CROSS JOIN LATERAL (
                 SELECT id FROM source_link
                 WHERE source = m.source AND NOT is_main ORDER BY id LIMIT 1
             ) p
             WHERE NOT p.id = ANY (f.seen)
         )
         SELECT DISTINCT ON (start) start, id FROM follow ORDER BY start, cardinality(seen) DESC",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// In the order of `ids`. IDs without objects are left out.
pub async fn routes(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Route>>, Error> {
    let (links, objects) = load(db, ids).await?;
    let routes = ids
        .iter()
        .filter_map(|id| object::route(*id, links.get(id)?, &objects));
    Ok(routes.collect())
}

/// In the order of `ids`. IDs without objects are left out.
pub async fn areas(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Area>>, Error> {
    let (links, objects) = load(db, ids).await?;
    let areas = ids
        .iter()
        .filter_map(|id| object::area(*id, links.get(id)?, &objects));
    Ok(areas.collect())
}

/// Uses the same number of queries for any number of IDs.
async fn load(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<(BTreeMap<Uuid, Links>, Objects), Error> {
    let links = load_links(db, ids).await?;
    let mut osm = load_osm(db, links.values().flat_map(|links| &links.osm)).await?;
    osm.extend(load_current_lines(db, osm.keys()).await?);
    let openbeta = load_openbeta(db, links.values().flat_map(|links| &links.openbeta)).await?;
    Ok((links, Objects { osm, openbeta }))
}

pub(crate) async fn load_links(
    db: &mut PgConnection,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, Links>, Error> {
    let rows: Vec<(Uuid, String, bool)> =
        sqlx::query_as("SELECT id, source, is_main FROM source_link WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(db)
            .await?;
    let mut links: BTreeMap<Uuid, Links> = BTreeMap::new();
    for (id, text, is_main) in rows {
        let links = links.entry(id).or_default();
        let source = Source::parse(&text);
        if !source.is_some_and(|source| links.add(source, is_main)) {
            return Err(Error::Data(format!("unknown source: {text}")));
        }
    }
    Ok(links)
}

/// The columns that [`stored_osm`] reads.
const OSM_COLUMNS: &str =
    "kind, osm_id, version, ST_Y(place) AS latitude, ST_X(place) AS longitude,
     tags, node_ids,
     to_char(synced_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS synced_at,
     to_char(missing_since AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS missing_since,
     to_char(edited_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS edited_at";

/// Without the members.
fn stored_osm(row: &PgRow) -> Result<(OsmId, Stored<OsmElement>), Error> {
    let object = osm_element(row)?;
    let stored = Stored {
        synced_at: row.try_get("synced_at")?,
        missing_since: row.try_get("missing_since")?,
        edited_at: Some(row.try_get("edited_at")?),
        object,
    };
    Ok((stored.object.id(), stored))
}

/// With the members of the relations.
pub(crate) async fn load_osm(
    db: &mut PgConnection,
    ids: impl Iterator<Item = &OsmId>,
) -> Result<BTreeMap<OsmId, Stored<OsmElement>>, Error> {
    let ids: BTreeSet<&OsmId> = ids.collect();
    let (kinds, numbers) = columns(ids)?;
    let query = format!(
        "SELECT {OSM_COLUMNS}
         FROM osm_object JOIN unnest($1::text[], $2::bigint[]) AS a (kind, osm_id)
         USING (kind, osm_id)"
    );
    // The text has no input.
    let rows = sqlx::query(AssertSqlSafe(query))
        .bind(kinds)
        .bind(numbers)
        .fetch_all(&mut *db)
        .await?;
    let rows = rows.iter().map(stored_osm);
    let mut stored: BTreeMap<OsmId, Stored<OsmElement>> = rows.collect::<Result<_, _>>()?;
    let relations = stored
        .iter()
        .filter(|((kind, _), _)| *kind == OsmKind::Relation);
    let mut relations = relations
        .map(|(id, stored)| (*id, stored.object.clone()))
        .collect();
    load_members(db, &mut relations).await?;
    for (id, relation) in relations {
        if let Some(stored) = stored.get_mut(&id) {
            stored.object = relation;
        }
    }
    Ok(stored)
}

/// The lines in the relations among `ids` that are not gone, also those that are
/// not linked. A line in a relation that is not one of them was not read.
pub(crate) async fn load_current_lines(
    db: &mut PgConnection,
    ids: impl Iterator<Item = &OsmId>,
) -> Result<BTreeMap<OsmId, Stored<OsmElement>>, Error> {
    let relations = ids.filter(|(kind, _)| *kind == OsmKind::Relation);
    let (_, relations) = columns(relations)?;
    let query = format!(
        "SELECT {OSM_COLUMNS}
         FROM osm_object
         WHERE missing_since IS NULL AND kind = 'way' AND osm_id IN (
             SELECT osm_id FROM osm_member WHERE relation_id = ANY($1) AND kind = 'way'
         )"
    );
    let rows = sqlx::query(AssertSqlSafe(query))
        .bind(relations)
        .fetch_all(db)
        .await?;
    rows.iter().map(stored_osm).collect()
}

pub(crate) async fn load_openbeta(
    db: &mut PgConnection,
    keys: impl Iterator<Item = &OpenBetaId>,
) -> Result<BTreeMap<OpenBetaId, Stored<OpenBetaObject>>, Error> {
    let sources: BTreeSet<&OpenBetaId> = keys.collect();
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
