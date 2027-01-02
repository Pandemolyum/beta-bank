//! Loads the source data of an area and of everything in it.
//!
//! The number of queries does not depend on the size of the area. The design is in
//! `docs/designs/phase-2a-region-packs.md`.

use std::collections::BTreeMap;

use beta_core::osm_join::What;
use beta_pack::format::{OpenBetaRow, OsmRow, Pack, PhotoRow};
use beta_pack::object::Objects;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::Error;
use crate::load::{load_current_lines, load_links, load_openbeta, load_osm, resolve, resolve_all};
use crate::map::map_files;
use crate::object::read_what;
use crate::photo::{climbs_on, current_copies, photos};

/// The limit for a pack that is sent. About three times Red River Gorge.
pub const MAX_CLIMBS: usize = 10_000;

/// `None` if there is no such area, or if all its objects are gone. An old ID gives the pack
/// of the current one. Fails if there are more climbs than `max_climbs`.
pub async fn load(
    db: &mut PgConnection,
    area: Uuid,
    max_climbs: Option<usize>,
) -> Result<Option<Pack>, Error> {
    let Some(area) = resolve(db, area, What::Area).await? else {
        return Ok(None);
    };
    let mut inside = load_inside(db, area).await?;
    let climbs: Vec<Uuid> = inside
        .iter()
        .filter(|(_, what)| **what == What::Route)
        .map(|(id, _)| *id)
        .collect();
    if max_climbs.is_some_and(|max| climbs.len() > max) {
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

    let above = load_above(db, &inside).await?;
    let in_tree: Vec<Uuid> = inside.keys().chain(&above).copied().collect();
    let climbs = climbs_on.values().flatten().map(|id| (*id, What::Route));
    let areas = above.iter().map(|id| (*id, What::Area));
    let mut around: BTreeMap<Uuid, What> = areas
        .chain(climbs)
        .filter(|(id, _)| !inside.contains_key(id))
        .collect();

    let ids: Vec<Uuid> = inside.keys().chain(around.keys()).copied().collect();
    let links = load_links(db, &ids).await?;
    let mut osm = load_osm(db, links.values().flat_map(|links| &links.osm)).await?;
    osm.retain(|_, stored| stored.missing_since.is_none());
    osm.extend(load_current_lines(db, osm.keys()).await?);
    let mut openbeta = load_openbeta(db, links.values().flat_map(|links| &links.openbeta)).await?;
    openbeta.retain(|_, stored| stored.missing_since.is_none());
    let objects = Objects { osm, openbeta };
    // A climb that is gone from all sources is in no pack.
    let is_current = |id: &Uuid| {
        links
            .get(id)
            .is_some_and(|links| links.is_current(&objects))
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
    let areas: Vec<Uuid> = inside.keys().copied().collect();
    let regions: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT region FROM tree_link WHERE child = ANY($1) AND region IS NOT NULL",
    )
    .bind(&areas)
    .fetch_all(&mut *db)
    .await?;
    pack.maps = Some(map_files(db, Some(&regions)).await?);
    let mut copies = current_copies(db, &files).await?;
    for (file, loaded) in photos {
        let climbs = climbs_on.get(&file).into_iter().flatten().copied();
        let climbs = climbs.filter(is_current).collect();
        let copy = copies.remove(&file);
        pack.photos
            .push(PhotoRow::new(file, loaded.photo, climbs, copy));
    }
    for (id, links) in links.iter().filter(|(id, _)| is_current(id)) {
        pack.add_links(*id, links);
    }
    let osm = objects.osm.into_iter();
    pack.osm = osm.map(|(id, stored)| OsmRow::new(id, stored)).collect();
    let openbeta = objects.openbeta.into_iter();
    pack.openbeta = openbeta
        .map(|(id, stored)| OpenBetaRow::new(id, stored))
        .collect();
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
async fn load_above(db: &mut PgConnection, ids: &BTreeMap<Uuid, What>) -> Result<Vec<Uuid>, Error> {
    let ids: Vec<Uuid> = ids.keys().copied().collect();
    let above = sqlx::query_scalar(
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
    Ok(above)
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
