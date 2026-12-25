//! One stored object of a source, and the texts that the tables use.

use std::collections::BTreeMap;

use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::{OsmElement, OsmId, What};
use beta_core::source::{OsmKind, Source};
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{PgConnection, Row};

use crate::Error;

/// Reads the columns `kind`, `osm_id`, `version`, `latitude`, `longitude`, `tags`
/// and `node_ids`. [`load_members`] adds the members.
pub fn osm_element(row: &PgRow) -> Result<OsmElement, Error> {
    let (kind, id) = read_id(row.try_get("kind")?, row.try_get("osm_id")?)?;
    let version: i32 = row.try_get("version")?;
    let Json(tags): Json<BTreeMap<String, String>> = row.try_get("tags")?;
    let nodes: Vec<i64> = row.try_get("node_ids")?;
    Ok(OsmElement {
        kind,
        id,
        version: u32::try_from(version)
            .map_err(|_| Error::Data(format!("the version of an object is {version}")))?,
        latitude: row.try_get("latitude")?,
        longitude: row.try_get("longitude")?,
        tags,
        nodes: nodes
            .into_iter()
            .map(read_number)
            .collect::<Result<_, _>>()?,
        members: Vec::new(),
    })
}

/// Reads the columns `uuid` and `parent` as text, `latitude`, `longitude` and
/// `fields`.
pub fn openbeta_object(row: &PgRow) -> Result<OpenBetaObject, Error> {
    let Json(fields): Json<BTreeMap<String, String>> = row.try_get("fields")?;
    Ok(OpenBetaObject {
        uuid: row.try_get("uuid")?,
        parent: row.try_get("parent")?,
        latitude: row.try_get("latitude")?,
        longitude: row.try_get("longitude")?,
        fields,
    })
}

/// Adds the members of all relations.
pub async fn load_members(
    db: &mut PgConnection,
    elements: &mut BTreeMap<OsmId, OsmElement>,
) -> Result<(), Error> {
    let relations = elements
        .keys()
        .filter(|(kind, _)| *kind == OsmKind::Relation);
    let relations: Vec<i64> = relations
        .map(|(_, id)| write_number(*id))
        .collect::<Result<_, _>>()?;
    let members: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT relation_id, kind, osm_id FROM osm_member
         WHERE relation_id = ANY($1) ORDER BY relation_id, position",
    )
    .bind(relations)
    .fetch_all(db)
    .await?;
    for (relation, kind, osm_id) in members {
        let relation = (OsmKind::Relation, read_number(relation)?);
        if let Some(relation) = elements.get_mut(&relation) {
            relation.members.push(read_id(&kind, osm_id)?);
        }
    }
    Ok(())
}

/// The two columns of the key of `osm_object`.
pub fn columns<'a>(
    ids: impl IntoIterator<Item = &'a OsmId>,
) -> Result<(Vec<&'static str>, Vec<i64>), Error> {
    let mut kinds = Vec::new();
    let mut numbers = Vec::new();
    for (kind, id) in ids {
        kinds.push(kind_text(*kind));
        numbers.push(write_number(*id)?);
    }
    Ok((kinds, numbers))
}

/// The text form of `source_link.source`.
pub fn source((kind, id): OsmId) -> String {
    Source::Osm(kind, id).to_string()
}

pub fn kind_text(kind: OsmKind) -> &'static str {
    match kind {
        OsmKind::Node => "node",
        OsmKind::Way => "way",
        OsmKind::Relation => "relation",
    }
}

pub fn read_id(kind: &str, id: i64) -> Result<OsmId, Error> {
    let kind = match kind {
        "node" => OsmKind::Node,
        "way" => OsmKind::Way,
        "relation" => OsmKind::Relation,
        other => return Err(Error::Data(format!("unknown kind of object: {other}"))),
    };
    Ok((kind, read_number(id)?))
}

/// The text of `climbing_id.what`.
pub fn what_text(what: What) -> &'static str {
    match what {
        What::Route => "route",
        What::Area => "area",
    }
}

pub fn read_what(what: &str) -> Result<What, Error> {
    match what {
        "route" => Ok(What::Route),
        "area" => Ok(What::Area),
        other => Err(Error::Data(format!("unknown kind of ID: {other}"))),
    }
}

fn read_number(id: i64) -> Result<u64, Error> {
    u64::try_from(id).map_err(|_| Error::Data(format!("the number of an object is {id}")))
}

fn write_number(id: u64) -> Result<i64, Error> {
    i64::try_from(id).map_err(|_| Error::Data(format!("the number {id} is too large")))
}
