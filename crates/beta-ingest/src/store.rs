//! Writes an answer from Overpass into the database.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::AreaRecord;
use beta_core::osm::{self, OsmRecord};
use beta_core::osm_join::{Joined, OsmId, What, Why, comparable_name, join, objects};
use beta_core::route::{Route, RouteRecord};
use beta_core::source::OsmKind;
use beta_db::object::{columns, read_id, read_what, source, what_text};
use sqlx::{PgPool, Postgres, Transaction};

use crate::Error;
use crate::ids::{Assigned, Link, LinkId, Plan, plan};
use crate::link::link;
use crate::overpass::Answer;
use crate::region::Region;
use crate::report::{Joins, Memory, MissingClimb, Named, NearbyAreas, Report, Unreadable};

/// An import stops if more objects than this are newly gone, and also more than
/// this share of the region.
const MAX_GONE: usize = 20;
const MAX_GONE_PERCENT: u128 = 10;

/// Any fixed number. Only the imports use a lock.
const LOCK: i64 = 1;

/// The value of `import_run.source`.
const SOURCE: &str = "osm";

#[derive(Debug)]
pub enum Outcome<R> {
    Imported(R),
    /// The database is unchanged.
    TooManyGone(R),
}

impl<R> Outcome<R> {
    /// The report, and if the data was imported.
    pub fn into_report(self) -> (R, bool) {
        match self {
            Outcome::Imported(report) => (report, true),
            Outcome::TooManyGone(report) => (report, false),
        }
    }
}

pub(crate) type Tx<'a> = Transaction<'a, Postgres>;

/// The names of objects that are gone, by object.
type Gone = BTreeMap<OsmId, Option<String>>;

/// Begins a transaction, calls [`write`], and commits, or takes everything back.
pub async fn import(
    pool: &PgPool,
    region: &Region,
    answer: &Answer,
    accept_missing: bool,
) -> Result<Outcome<Report>, Error> {
    let mut tx = pool.begin().await?;
    let report = write(&mut tx, region, answer).await?;
    if report.too_many_gone && !accept_missing {
        tx.rollback().await?;
        return Ok(Outcome::TooManyGone(report));
    }
    tx.commit().await?;
    Ok(Outcome::Imported(report))
}

/// The whole import, without the commit.
pub async fn write(tx: &mut Tx<'_>, region: &Region, answer: &Answer) -> Result<Report, Error> {
    let mut report = Report {
        region: region.name.to_string(),
        data_time: answer.data_time.clone(),
        read: answer.elements.len() + answer.without_position.len(),
        without_position: answer.without_position.clone(),
        ..Report::default()
    };
    lock(tx).await?;
    check_age(tx, region, SOURCE, &answer.data_time).await?;

    let gone = find_gone(tx, region, answer, &mut report).await?;
    count_changes(tx, answer, &mut report).await?;
    // Before the tags are replaced: they say which links are those of a top.
    let links = load_links(tx, region, answer, &gone).await?;
    write_objects(tx, region, answer).await?;
    write_members(tx, answer).await?;
    mark_missing(tx, &gone, &answer.data_time).await?;

    let joined = join(&answer.elements);
    let groups = &joined.groups;
    let plan = plan(groups, &links);
    let new_ids = create_ids(tx, &joined, &plan).await?;
    replace_links(tx, &links, &plan, &new_ids).await?;

    report.photos = replace_photo_links(tx, region, answer, &joined, &plan, &new_ids).await?;

    insert_run(tx, region, SOURCE, &answer.data_time).await?;

    report_groups(&joined, answer, &mut report);
    report_ids(&joined, &links, &plan, &gone, answer, &mut report);
    report_records(&joined, answer, &mut report);
    report.matching = link(tx, region).await?;
    Ok(report)
}

/// Two imports, of any source, can't run at the same time.
pub(crate) async fn lock(tx: &mut Tx<'_>) -> Result<(), Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(LOCK)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Fails if the data is older than the last import from the same source.
pub(crate) async fn check_age(
    tx: &mut Tx<'_>,
    region: &Region,
    source: &str,
    data_time: &str,
) -> Result<(), Error> {
    let newer: Option<String> = sqlx::query_scalar(
        "SELECT max(data_time)::text FROM import_run
         WHERE region = $1 AND source = $2 HAVING max(data_time) > $3::text::timestamptz",
    )
    .bind(region.name)
    .bind(source)
    .bind(data_time)
    .fetch_optional(&mut **tx)
    .await?;
    match newer {
        Some(newer) => Err(format!(
            "the data is from {data_time}, but the last import had data from {newer}"
        )
        .into()),
        None => Ok(()),
    }
}

pub(crate) async fn insert_run(
    tx: &mut Tx<'_>,
    region: &Region,
    source: &str,
    data_time: &str,
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO import_run (region, source, data_time)
         VALUES ($1, $2, $3::text::timestamptz)",
    )
    .bind(region.name)
    .bind(source)
    .bind(data_time)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// More are missing than a real change explains.
pub(crate) fn is_too_many(missing: usize, total: usize) -> bool {
    // `total` can come from an answer, so it can be any number.
    let (share, limit) = (missing as u128 * 100, total as u128 * MAX_GONE_PERCENT);
    missing > MAX_GONE && share > limit
}

/// Finds the stored objects of the region that are not in the answer. An object that is in
/// the answer without a position is not gone.
async fn find_gone(
    tx: &mut Tx<'_>,
    region: &Region,
    answer: &Answer,
    report: &mut Report,
) -> Result<Gone, Error> {
    let known: Vec<(String, i64, Option<String>)> = sqlx::query_as(
        "SELECT kind, osm_id, tags->>'name' FROM osm_object
         WHERE region = $1 AND missing_since IS NULL",
    )
    .bind(region.name)
    .fetch_all(&mut **tx)
    .await?;
    report.known = known.len();

    let without_position: BTreeSet<&OsmId> = answer.without_position.iter().collect();
    let mut gone = Gone::new();
    for (kind, id, name) in known {
        let object = read_id(&kind, id)?;
        if !answer.elements.contains_key(&object) && !without_position.contains(&object) {
            gone.insert(object, name);
        }
    }
    report.newly_gone = gone.len();
    report.too_many_gone = is_too_many(gone.len(), report.known);
    Ok(gone)
}

async fn count_changes(tx: &mut Tx<'_>, answer: &Answer, report: &mut Report) -> Result<(), Error> {
    let (kinds, ids) = columns(answer.elements.keys())?;
    let stored: Vec<(String, i64, i32, bool)> = sqlx::query_as(
        "SELECT kind, osm_id, version, missing_since IS NOT NULL
         FROM osm_object JOIN unnest($1::text[], $2::bigint[]) AS a (kind, osm_id)
         USING (kind, osm_id)",
    )
    .bind(kinds)
    .bind(ids)
    .fetch_all(&mut **tx)
    .await?;
    report.new = answer.elements.len() - stored.len();
    for (kind, id, version, is_missing) in stored {
        let element = answer.elements.get(&read_id(&kind, id)?);
        let is_same = element.is_some_and(|e| i64::from(e.version) == i64::from(version));
        report.changed += usize::from(!is_same);
        report.back += usize::from(is_missing);
    }
    Ok(())
}

/// Every object in the answer belongs to this region from now on.
async fn write_objects(tx: &mut Tx<'_>, region: &Region, answer: &Answer) -> Result<(), Error> {
    let (kinds, ids) = columns(answer.elements.keys())?;
    let mut versions = Vec::new();
    let mut edited_at = Vec::new();
    let mut tags = Vec::new();
    let (mut longitudes, mut latitudes) = (Vec::new(), Vec::new());
    let mut nodes = Vec::new();
    for (id, element) in &answer.elements {
        let details = answer.details.get(id).ok_or("an object has no details")?;
        versions.push(i32::try_from(element.version)?);
        edited_at.push(details.edited_at.as_str());
        tags.push(serde_json::to_string(&element.tags)?);
        longitudes.push(element.longitude);
        latitudes.push(element.latitude);
        // `unnest` can't return arrays, so each one crosses as text. A number
        // that is too large fails in the cast.
        let numbers: Vec<String> = element.nodes.iter().map(u64::to_string).collect();
        nodes.push(format!("{{{}}}", numbers.join(",")));
    }
    sqlx::query(
        "INSERT INTO osm_object
             (kind, osm_id, version, edited_at, tags, place, node_ids, synced_at, region)
         SELECT kind, osm_id, version, edited_at::timestamptz, tags::jsonb,
                ST_SetSRID(ST_MakePoint(longitude, latitude), 4326),
                node_ids::bigint[], $9::text::timestamptz, $10
         FROM unnest($1::text[], $2::bigint[], $3::integer[], $4::text[], $5::text[],
                     $6::float8[], $7::float8[], $8::text[])
             AS a (kind, osm_id, version, edited_at, tags, longitude, latitude, node_ids)
         ON CONFLICT (kind, osm_id) DO UPDATE SET
             version = EXCLUDED.version, edited_at = EXCLUDED.edited_at,
             tags = EXCLUDED.tags, place = EXCLUDED.place, node_ids = EXCLUDED.node_ids,
             synced_at = EXCLUDED.synced_at, region = EXCLUDED.region,
             missing_since = NULL",
    )
    .bind(kinds)
    .bind(ids)
    .bind(versions)
    .bind(edited_at)
    .bind(tags)
    .bind(longitudes)
    .bind(latitudes)
    .bind(nodes)
    .bind(&answer.data_time)
    .bind(region.name)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn write_members(tx: &mut Tx<'_>, answer: &Answer) -> Result<(), Error> {
    let mut all_relations = Vec::new();
    let mut relations = Vec::new();
    let mut positions = Vec::new();
    let mut members = Vec::new();
    let mut roles = Vec::new();
    for (id, element) in &answer.elements {
        if element.kind != OsmKind::Relation {
            continue;
        }
        let relation = i64::try_from(element.id)?;
        all_relations.push(relation);
        let details = answer.details.get(id).ok_or("an object has no details")?;
        for ((position, member), role) in element.members.iter().enumerate().zip(&details.roles) {
            relations.push(relation);
            positions.push(i32::try_from(position)?);
            members.push(*member);
            roles.push(role.as_str());
        }
    }
    sqlx::query("DELETE FROM osm_member WHERE relation_id = ANY($1)")
        .bind(all_relations)
        .execute(&mut **tx)
        .await?;
    let (kinds, ids) = columns(&members)?;
    sqlx::query(
        "INSERT INTO osm_member (relation_id, position, kind, osm_id, role)
         SELECT * FROM unnest($1::bigint[], $2::integer[], $3::text[], $4::bigint[], $5::text[])",
    )
    .bind(relations)
    .bind(positions)
    .bind(kinds)
    .bind(ids)
    .bind(roles)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn mark_missing(tx: &mut Tx<'_>, gone: &Gone, data_time: &str) -> Result<(), Error> {
    let (kinds, ids) = columns(gone.keys())?;
    sqlx::query(
        "UPDATE osm_object o SET missing_since = $3::text::timestamptz
         FROM unnest($1::text[], $2::bigint[]) AS a (kind, osm_id)
         WHERE o.kind = a.kind AND o.osm_id = a.osm_id",
    )
    .bind(kinds)
    .bind(ids)
    .bind(data_time)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Loads the links of all objects that are in the answer, gone or in the box, and
/// all other links of the same IDs. Links of other sources are never loaded, and so
/// never changed. The stored objects must still be those of the last import.
async fn load_links(
    tx: &mut Tx<'_>,
    region: &Region,
    answer: &Answer,
    gone: &Gone,
) -> Result<Vec<Link>, Error> {
    let (kinds, ids) = columns(answer.elements.keys().chain(gone.keys()))?;
    let rows: Vec<(String, i64, String, String, bool, bool, bool)> = sqlx::query_as(
        "WITH osm_link AS (
             SELECT l.id, l.is_main, o.kind, o.osm_id, o.place, o.missing_since,
                    o.tags->>'climbing' IS NOT DISTINCT FROM 'route_top' AS was_top
             FROM source_link l
             JOIN osm_object o ON l.source = 'osm/' || o.kind || '/' || o.osm_id
         ), wanted AS (
             SELECT id FROM osm_link WHERE place && ST_MakeEnvelope($1, $2, $3, $4, 4326)
             UNION
             SELECT id FROM osm_link
             JOIN unnest($5::text[], $6::bigint[]) AS a (kind, osm_id) USING (kind, osm_id)
         )
         SELECT l.kind, l.osm_id, l.id::text, c.what, l.is_main,
                l.missing_since IS NOT NULL, l.was_top
         FROM osm_link l JOIN wanted USING (id) JOIN climbing_id c USING (id)
         ORDER BY l.kind, l.osm_id, l.id",
    )
    .bind(region.west)
    .bind(region.south)
    .bind(region.east)
    .bind(region.north)
    .bind(kinds)
    .bind(ids)
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|(kind, osm_id, id, what, is_main, was_missing, was_top)| {
            let object = read_id(&kind, osm_id)?;
            let is_in_answer = answer.elements.contains_key(&object);
            Ok(Link {
                object,
                id,
                what: read_what(&what)?,
                is_main,
                is_missing: !is_in_answer && (was_missing || gone.contains_key(&object)),
                is_in_answer,
                was_top,
            })
        })
        .collect()
}

/// Returns the new IDs by the index of their group.
async fn create_ids(
    tx: &mut Tx<'_>,
    joined: &Joined,
    plan: &Plan,
) -> Result<BTreeMap<usize, String>, Error> {
    let assigned = joined.groups.iter().zip(&plan.assigned).enumerate();
    let (indexes, whats): (Vec<usize>, Vec<&str>) = assigned
        .filter(|(_, (_, assigned))| **assigned == Assigned::New)
        .map(|(index, (group, _))| (index, what_text(group.what)))
        .unzip();
    let ids: Vec<String> =
        sqlx::query_scalar("SELECT uuidv7()::text FROM generate_series(1, $1::bigint)")
            .bind(i64::try_from(indexes.len())?)
            .fetch_all(&mut **tx)
            .await?;
    sqlx::query(
        "INSERT INTO climbing_id (id, what)
         SELECT id::uuid, what FROM unnest($1::text[], $2::text[]) AS a (id, what)",
    )
    .bind(&ids)
    .bind(whats)
    .execute(&mut **tx)
    .await?;
    Ok(indexes.into_iter().zip(ids).collect())
}

async fn replace_links(
    tx: &mut Tx<'_>,
    old: &[Link],
    plan: &Plan,
    new_ids: &BTreeMap<usize, String>,
) -> Result<(), Error> {
    let (sources, ids): (Vec<String>, Vec<&str>) = old
        .iter()
        .map(|link| (source(link.object), link.id.as_str()))
        .unzip();
    sqlx::query(
        "DELETE FROM source_link l USING unnest($1::text[], $2::text[]) AS a (source, id)
         WHERE l.source = a.source AND l.id = a.id::uuid",
    )
    .bind(sources)
    .bind(ids)
    .execute(&mut **tx)
    .await?;

    let mut sources = Vec::new();
    let mut ids = Vec::new();
    let mut are_main = Vec::new();
    for (object, id, is_main) in &plan.links {
        sources.push(source(*object));
        ids.push(match id {
            LinkId::Known(id) => id,
            LinkId::New(index) => new_ids.get(index).ok_or("a group has no ID")?,
        });
        are_main.push(*is_main);
    }
    sqlx::query(
        "INSERT INTO source_link (source, id, is_main)
         SELECT source, id::uuid, is_main
         FROM unnest($1::text[], $2::text[], $3::boolean[]) AS a (source, id, is_main)",
    )
    .bind(sources)
    .bind(ids)
    .bind(are_main)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Stores on which photos the climbs of the region have a readable line. The names are
/// written as `beta-core` writes them, so that SQL can compare them. Returns the number of
/// photos.
async fn replace_photo_links(
    tx: &mut Tx<'_>,
    region: &Region,
    answer: &Answer,
    joined: &Joined,
    plan: &Plan,
    new_ids: &BTreeMap<usize, String>,
) -> Result<usize, Error> {
    let (mut files, mut climbs) = (Vec::new(), Vec::new());
    for (index, (group, assigned)) in joined.groups.iter().zip(&plan.assigned).enumerate() {
        if group.what != What::Route {
            continue;
        }
        let id = match assigned {
            Assigned::Kept(id) | Assigned::TakenOver(id) => id,
            Assigned::New => new_ids.get(&index).ok_or("a group has no ID")?,
        };
        let mut route = Route::new(id.clone());
        for object in objects(group, &answer.elements) {
            if let Some(OsmRecord::Route(record)) = osm::read(&object, &answer.data_time) {
                route.set_record(record);
            }
        }
        for file in route.photos() {
            files.push(file.to_string());
            climbs.push(id.as_str());
        }
    }
    sqlx::query("DELETE FROM photo_link WHERE region = $1")
        .bind(region.name)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO photo_link (file, climb, region)
         SELECT file, climb::uuid, $3 FROM unnest($1::text[], $2::text[]) AS a (file, climb)",
    )
    .bind(&files)
    .bind(climbs)
    .bind(region.name)
    .execute(&mut **tx)
    .await?;
    Ok(files.iter().collect::<BTreeSet<_>>().len())
}

fn report_groups(joined: &Joined, answer: &Answer, report: &mut Report) {
    let named = |object: OsmId| named(object, answer);
    let mut joins = Joins::default();
    for group in &joined.groups {
        match group.what {
            What::Route => report.climbs += 1,
            What::Area => report.areas += 1,
        }
        if group.what == What::Route && group.areas.is_empty() {
            report.climbs_without_area.push(named(group.main));
        }
        let has = |wanted: fn(&Why) -> bool| {
            let mut whys = group.parts.iter().map(|(_, why)| why);
            usize::from(whys.any(wanted))
        };
        joins.pitches += has(|why| *why == Why::Pitch);
        joins.points_on_lines += has(|why| *why == Why::PointOnLine);
        joins.tops += has(|why| *why == Why::Top);
        joins.areas_in_relations += has(|why| *why == Why::AreaInRelation);
        joins.nearby_areas += has(|why| matches!(why, Why::AreaNearby { .. }));
        for (part, why) in &group.parts {
            if let Why::AreaNearby { metres } = why {
                report.nearby_areas.push(NearbyAreas {
                    main: named(group.main),
                    part: *part,
                    metres: *metres,
                });
            }
        }
    }
    report.joins = joins;
    report.kept_apart = joined.kept_apart.iter().copied().map(named).collect();
    report.loose_tops = joined.loose_tops.iter().copied().map(named).collect();
}

fn report_ids(
    joined: &Joined,
    old: &[Link],
    plan: &Plan,
    gone: &Gone,
    answer: &Answer,
    report: &mut Report,
) {
    let mut received = BTreeSet::new();
    let mut new_climbs = Vec::new();
    for (group, assigned) in joined.groups.iter().zip(&plan.assigned) {
        match assigned {
            Assigned::Kept(id) => {
                report.ids_kept += 1;
                received.insert(id);
            }
            Assigned::TakenOver(id) => {
                report.ids_taken_over += 1;
                received.insert(id);
            }
            Assigned::New => {
                report.ids_new += 1;
                if group.what == What::Route {
                    new_climbs.push(named(group.main, answer));
                }
            }
        }
    }
    report.ids_without_object = plan.without_object.clone();

    let parts: BTreeSet<OsmId> = joined
        .groups
        .iter()
        .flat_map(|group| group.parts.iter().map(|(id, _)| *id))
        .collect();
    for (object, id, is_main) in &plan.links {
        if let LinkId::Known(id) = id
            && *is_main
            && !received.contains(id)
            && parts.contains(object)
        {
            report.ids_leading_elsewhere.push(id.clone());
        }
    }

    // A climb is missing if all its objects are missing. The links of objects in
    // the answer are already with their new climb.
    let present: BTreeSet<OsmId> = old
        .iter()
        .filter(|link| !link.is_missing)
        .map(|link| link.object)
        .collect();
    let still_there: BTreeSet<&String> = plan
        .links
        .iter()
        .filter(|(object, _, _)| present.contains(object))
        .filter_map(|(_, id, _)| match id {
            LinkId::Known(id) => Some(id),
            LinkId::New(_) => None,
        })
        .collect();
    for link in old {
        let Some(name) = gone.get(&link.object) else {
            continue;
        };
        if !link.is_main
            || link.what != What::Route
            || received.contains(&link.id)
            || still_there.contains(&link.id)
        {
            continue;
        }
        let comparable =
            |name: &Option<String>| name.as_ref().and_then(|name| comparable_name(name));
        let wanted = comparable(name);
        report.newly_missing_climbs.push(MissingClimb {
            id: link.id.clone(),
            main: Named {
                object: link.object,
                name: name.clone(),
            },
            new_with_same_name: new_climbs
                .iter()
                .filter(|new| wanted.is_some() && comparable(&new.name) == wanted)
                .map(|new| new.object)
                .collect(),
        });
    }
}

/// Builds all records, to count what can't be read and to measure the memory.
fn report_records(joined: &Joined, answer: &Answer, report: &mut Report) {
    let before = Memory::now();
    let mut routes: Vec<RouteRecord> = Vec::new();
    let mut areas: Vec<AreaRecord> = Vec::new();
    for group in &joined.groups {
        for object in objects(group, &answer.elements) {
            match osm::read(&object, &answer.data_time) {
                Some(OsmRecord::Route(record)) => routes.push(record),
                Some(OsmRecord::Area(record)) => areas.push(record),
                None => {}
            }
        }
    }
    report.memory = Memory::new(before, Memory::now(), &routes, &areas);
    report.unreadable = Unreadable::count(&routes);
}

fn named(object: OsmId, answer: &Answer) -> Named {
    let element = answer.elements.get(&object);
    Named {
        object,
        name: element.and_then(|e| e.tags.get("name")).cloned(),
    }
}
