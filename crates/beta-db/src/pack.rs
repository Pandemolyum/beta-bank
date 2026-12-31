//! Loads the source data of an area and of everything in it.
//!
//! The number of queries does not depend on the size of the area. The design is in
//! `docs/designs/phase-2a-region-packs.md`.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::openbeta;
use beta_core::osm;
use beta_core::osm_join::{OsmElement, OsmId, What};
use beta_core::source::Source;
use beta_pack::format::{CopyRow, OpenBetaRow, OsmRow, Pack, PhotoRow};
use beta_pack::object::{Links, OpenBetaId, Stored};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::Error;
use crate::load::{load_current_lines, load_links, load_openbeta, load_osm, resolve, resolve_all};
use crate::object::read_what;
use crate::photo::{climbs_on, photos};

/// About three times Red River Gorge.
pub const MAX_CLIMBS: usize = 10_000;

/// `None` if there is no such area, or if all its objects are gone. An old ID gives the pack
/// of the current one.
pub async fn load(db: &mut PgConnection, area: Uuid) -> Result<Option<Pack>, Error> {
    let Some(area) = resolve(db, area, What::Area).await? else {
        return Ok(None);
    };
    let mut inside = load_inside(db, area).await?;
    let is_climb = |what: &What| *what == What::Route;
    let climbs: Vec<Uuid> = inside
        .iter()
        .filter(|(_, what)| is_climb(what))
        .map(|(id, _)| *id)
        .collect();
    if climbs.len() > MAX_CLIMBS {
        return Err(Error::TooLarge);
    }

    let files: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT file FROM photo_link WHERE climb = ANY($1)")
            .bind(&climbs)
            .fetch_all(&mut *db)
            .await?;
    let photos = photos(db, &files).await?;
    // Only of photos that can be shown.
    let files: Vec<String> = photos.keys().cloned().collect();
    let climbs_on = climbs_on(db, &files).await?;

    let mut around: BTreeMap<Uuid, What> = load_above(db, &inside).await?;
    let in_tree: Vec<Uuid> = inside.keys().chain(around.keys()).copied().collect();
    around.extend(climbs_on.values().flatten().map(|id| (*id, What::Route)));
    around.retain(|id, _| !inside.contains_key(id));

    let ids: Vec<Uuid> = inside.keys().chain(around.keys()).copied().collect();
    let links = load_links(db, &ids).await?;
    let mut osm = load_osm(db, links.values().flat_map(|links| &links.osm)).await?;
    osm.retain(|_, stored| stored.missing_since.is_none());
    osm.extend(load_current_lines(db, osm.keys()).await?);
    let mut openbeta = load_openbeta(db, links.values().flat_map(|links| &links.openbeta)).await?;
    openbeta.retain(|_, stored| stored.missing_since.is_none());
    // A climb that is gone from all sources is in no pack.
    let is_current = |id: &Uuid| {
        links.get(id).is_some_and(|links| {
            links.osm.iter().any(|id| osm.contains_key(id))
                || links.openbeta.iter().any(|id| openbeta.contains_key(id))
        })
    };
    if !is_current(&area) {
        return Ok(None);
    }

    inside.retain(|id, _| is_current(id));
    around.retain(|id, _| is_current(id));

    let mut pack = Pack::new(area);
    let rows = |ids: &BTreeMap<Uuid, What>| {
        let ids = ids.iter();
        ids.map(|(id, what)| (*id, (*what).into())).collect()
    };
    pack.inside = rows(&inside);
    pack.around = rows(&around);
    pack.old_ids = load_old_ids(db, &inside).await?;
    pack.tree = sqlx::query_as(
        "SELECT child, parent, wall_order, is_placed FROM tree_link WHERE child = ANY($1)",
    )
    .bind(&in_tree)
    .fetch_all(&mut *db)
    .await?;
    let mut copies = load_copies(db, &files).await?;
    for (file, loaded) in photos {
        let photo = loaded.photo;
        let climbs = climbs_on.get(&file).into_iter().flatten();
        pack.photos.push(PhotoRow {
            uploaded_at: photo.info.version.unwrap_or_default(),
            synced_at: photo.info.synced_at,
            width: photo.width,
            height: photo.height,
            metadata: photo.info.original,
            climbs: climbs.filter(|id| is_current(id)).copied().collect(),
            copy: copies.remove(&file),
            file,
        });
    }
    pack.links = links
        .iter()
        .filter(|(id, _)| is_current(id))
        .flat_map(|(id, links)| link_rows(*id, links))
        .collect();
    pack.osm = osm.into_iter().map(osm_row).collect();
    pack.openbeta = openbeta.into_iter().map(openbeta_row).collect();
    pack.sort();
    Ok(Some(pack))
}

/// The area, and everything below it. `UNION` without `ALL` ends a loop.
async fn load_inside(db: &mut PgConnection, area: Uuid) -> Result<BTreeMap<Uuid, What>, Error> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "WITH RECURSIVE below (id) AS (
             SELECT $1::uuid
             UNION
             SELECT t.child FROM below b JOIN tree_link t ON t.parent = b.id
         )
         SELECT c.id, c.what FROM below JOIN climbing_id c USING (id)",
    )
    .bind(area)
    .fetch_all(db)
    .await?;
    let rows = rows.into_iter();
    rows.map(|(id, what)| Ok((id, read_what(&what)?))).collect()
}

/// All areas above any of these IDs, because a crag can be in two areas.
async fn load_above(
    db: &mut PgConnection,
    ids: &BTreeMap<Uuid, What>,
) -> Result<BTreeMap<Uuid, What>, Error> {
    let ids: Vec<Uuid> = ids.keys().copied().collect();
    let above: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE above (id) AS (
             SELECT parent FROM tree_link WHERE child = ANY($1) AND parent IS NOT NULL
             UNION
             SELECT t.parent FROM above a JOIN tree_link t ON t.child = a.id
             WHERE t.parent IS NOT NULL
         )
         SELECT id FROM above",
    )
    .bind(ids)
    .fetch_all(db)
    .await?;
    Ok(above.into_iter().map(|id| (id, What::Area)).collect())
}

/// Every ID that leads to one of these, with that one.
async fn load_old_ids(
    db: &mut PgConnection,
    inside: &BTreeMap<Uuid, What>,
) -> Result<Vec<(Uuid, Uuid)>, Error> {
    let ids: Vec<Uuid> = inside.keys().copied().collect();
    // From an ID to its sources that are not the main one, and from there to the ID that has
    // this source as its main one.
    let candidates: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE old (id) AS (
             SELECT unnest($1::uuid[])
             UNION
             SELECT main.id FROM old
             JOIN source_link part ON part.id = old.id AND NOT part.is_main
             JOIN source_link main ON main.source = part.source AND main.is_main
         )
         SELECT id FROM old WHERE id <> ALL ($1)",
    )
    .bind(ids)
    .fetch_all(&mut *db)
    .await?;
    let current = resolve_all(db, &candidates).await?.into_iter();
    // One of several IDs that a source is a part of can be elsewhere.
    Ok(current
        .filter(|(_, current)| inside.contains_key(current))
        .collect())
}

/// By file. Only copies of the current versions.
async fn load_copies(
    db: &mut PgConnection,
    files: &[String],
) -> Result<BTreeMap<String, CopyRow>, Error> {
    let rows: Vec<(String, String, i32, i32, i32)> = sqlx::query_as(
        "SELECT file, c.name, c.width, c.height, c.bytes
         FROM photo_copy c JOIN commons_photo USING (file, uploaded_at) WHERE file = ANY($1)",
    )
    .bind(files)
    .fetch_all(db)
    .await?;
    let number = |value: i32| {
        u32::try_from(value).map_err(|_| Error::Data(format!("a copy has the size {value}")))
    };
    let rows = rows.into_iter().map(|(file, name, width, height, bytes)| {
        let copy = CopyRow {
            name,
            width: number(width)?,
            height: number(height)?,
            bytes: number(bytes)?,
        };
        Ok((file, copy))
    });
    rows.collect()
}

/// If a copy may be sent: at least one photo has it as its current version, is not gone, has a
/// complete credit, and a climb has a line on it. Without a line, the import no longer asks
/// Commons about the photo, so we would not learn that it was deleted.
pub async fn is_copy_shown(db: &mut PgConnection, name: &str) -> Result<bool, Error> {
    let files: Vec<String> = sqlx::query_scalar(
        "SELECT file FROM photo_copy c JOIN commons_photo USING (file, uploaded_at)
         WHERE c.name = $1 AND EXISTS (SELECT FROM photo_link l WHERE l.file = c.file)",
    )
    .bind(name)
    .fetch_all(&mut *db)
    .await?;
    Ok(!photos(db, &files).await?.is_empty())
}

fn link_rows(id: Uuid, links: &Links) -> impl Iterator<Item = (String, Uuid, bool)> {
    let osm = links.osm.iter().map(|(kind, id)| Source::Osm(*kind, *id));
    let openbeta = links.openbeta.iter();
    let openbeta = openbeta.map(|(kind, uuid)| Source::OpenBeta(*kind, uuid.clone()));
    let sources: BTreeSet<Source> = osm.chain(openbeta).collect();
    let sources = sources.into_iter();
    sources.map(move |source| (source.to_string(), id, links.main.as_ref() == Some(&source)))
}

fn osm_row(((kind, id), stored): (OsmId, Stored<OsmElement>)) -> OsmRow {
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

fn openbeta_row(
    ((kind, uuid), stored): (OpenBetaId, Stored<openbeta::OpenBetaObject>),
) -> OpenBetaRow {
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
