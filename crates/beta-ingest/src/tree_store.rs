//! Stores which area contains which areas and climbs. The rules are in
//! [`beta_core::tree`].

use std::collections::{BTreeMap, BTreeSet};

use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::What;
use beta_core::source::Source;
use beta_core::source_match::Matches;
use beta_core::tree::{self, Input, Tree};
use beta_db::object::openbeta_object;

use crate::Error;
use crate::link::{Data, area_source, by_uuid};
use crate::region::Region;
use crate::report::TreeReport;
use crate::store::Tx;

/// Replaces the links of the region, and those of the areas above it. Every group and
/// every OpenBeta object must have its ID already.
pub(crate) async fn store(
    tx: &mut Tx<'_>,
    region: &Region,
    data: &Data,
    matches: &Matches,
) -> Result<TreeReport, Error> {
    let (region_area, above) = region
        .openbeta_path
        .split_last()
        .ok_or("the region has no OpenBeta area")?;
    let mut areas = load_above(tx, above).await?;
    areas.extend(data.areas.iter().cloned());
    let tree = tree::build(&Input {
        groups: &data.groups,
        matches,
        areas: &areas,
        climbs: &data.climbs,
        region_area,
    });
    write(tx, region, above, &tree).await?;
    Ok(report(&tree, data, &areas))
}

/// The areas above the region belong to no region.
async fn load_above(tx: &mut Tx<'_>, uuids: &[&str]) -> Result<Vec<OpenBetaObject>, Error> {
    let rows = sqlx::query(
        "SELECT uuid::text AS uuid, parent::text AS parent,
                ST_Y(place) AS latitude, ST_X(place) AS longitude, fields
         FROM openbeta_object
         WHERE kind = 'area' AND uuid = ANY($1::text[]::uuid[]) AND missing_since IS NULL",
    )
    .bind(uuids)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.iter().map(openbeta_object).collect::<Result<_, _>>()?)
}

/// `above` are the UUIDs of the areas above the region. Several regions can share them, so
/// their links have no region.
async fn write(tx: &mut Tx<'_>, region: &Region, above: &[&str], tree: &Tree) -> Result<(), Error> {
    let above: Vec<String> = above.iter().map(|uuid| area_source(uuid)).collect();
    let children = tree.links.iter().map(|link| &link.child);
    let parents = tree.links.iter().filter_map(|link| link.parent.as_ref());
    let sources: BTreeSet<String> = children.chain(parents).map(Source::to_string).collect();
    let sources: Vec<String> = sources.into_iter().collect();
    let ids: Vec<(String, String)> = sqlx::query_as(
        "SELECT source, id::text FROM source_link WHERE is_main AND source = ANY($1)",
    )
    .bind(sources)
    .fetch_all(&mut **tx)
    .await?;
    let ids: BTreeMap<String, String> = ids.into_iter().collect();
    let id = |source: &Source| {
        let id = ids.get(&source.to_string());
        id.ok_or_else(|| format!("{source} has no ID"))
    };

    let mut children = Vec::new();
    let mut parents = Vec::new();
    let mut wall_orders = Vec::new();
    let mut are_placed = Vec::new();
    let mut regions = Vec::new();
    for link in &tree.links {
        children.push(id(&link.child)?);
        parents.push(link.parent.as_ref().map(id).transpose()?);
        wall_orders.push(link.wall_order.map(i64::from));
        are_placed.push(link.is_placed);
        let is_shared = above.contains(&link.child.to_string());
        regions.push((!is_shared).then_some(region.name));
    }
    sqlx::query(
        "DELETE FROM tree_link WHERE region = $1 OR (region IS NULL AND child IN (
             SELECT id FROM source_link WHERE is_main AND source = ANY($2)
         ))",
    )
    .bind(region.name)
    .bind(&above)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO tree_link (child, parent, wall_order, is_placed, region)
         SELECT child::uuid, parent::uuid, wall_order, is_placed, region
         FROM unnest($1::text[], $2::text[], $3::bigint[], $4::boolean[], $5::text[])
             AS a (child, parent, wall_order, is_placed, region)",
    )
    .bind(children)
    .bind(parents)
    .bind(wall_orders)
    .bind(are_placed)
    .bind(regions)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// `areas` are those of the tree, with the ones above the region.
fn report(tree: &Tree, data: &Data, areas: &[OpenBetaObject]) -> TreeReport {
    let (areas, climbs) = (by_uuid(areas), by_uuid(&data.climbs));
    let named = |source: &Source| {
        let name = match source {
            Source::Osm(kind, id) => {
                let element = data.elements.get(&(*kind, *id));
                element.and_then(|e| e.tags.get("name")).map(String::as_str)
            }
            Source::OpenBeta(_, uuid) => {
                let object = areas.get(uuid.as_str()).or(climbs.get(uuid.as_str()));
                object.and_then(|object| object.name())
            }
            Source::Commons(_) | Source::User(_) => None,
        };
        (source.to_string(), name.map(str::to_string))
    };

    let mut report = TreeReport::default();
    // The links are sorted by child.
    for links in tree.links.chunk_by(|a, b| a.child == b.child) {
        let link = &links[0];
        let (count, not_placed) = match link.what {
            What::Area => (&mut report.areas, &mut report.areas_not_placed),
            What::Route => (&mut report.climbs, &mut report.climbs_not_placed),
        };
        *count += 1;
        *not_placed += usize::from(!link.is_placed);
        if links.len() > 1 {
            report.in_several_areas.push(named(&link.child));
        }
    }
    let loops = tree.loops.iter();
    report.loops = loops
        .map(|(child, parent)| [named(child), named(parent)])
        .collect();
    report
}
