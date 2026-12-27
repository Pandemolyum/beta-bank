//! Writes an answer from OpenBeta into the database.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::area::AreaRecord;
use beta_core::openbeta::{OpenBetaObject, read_area, read_climb};
use beta_core::route::RouteRecord;
use beta_core::source::{OpenBetaKind, Source};
use sqlx::PgPool;
use sqlx::types::Json;

use crate::Error;
use crate::link::link;
use crate::openbeta::OpenBetaAnswer;
use crate::region::Region;
use crate::report::{Changes, Memory, OpenBetaReport, Unreadable};
use crate::store::{Outcome, Tx, check_age, insert_run, is_too_many, lock};

/// The value of `import_run.source`.
const SOURCE: &str = "openbeta";

/// The key of `openbeta_object`.
type Key = (&'static str, String);

/// One object of the answer, with the columns that it does not have itself.
struct Row<'a> {
    kind: OpenBetaKind,
    /// `None` for the areas above the region.
    region: Option<&'a str>,
    object: &'a OpenBetaObject,
}

/// What the database has for one object of the answer.
struct Stored {
    parent: Option<String>,
    longitude: Option<f64>,
    latitude: Option<f64>,
    fields: BTreeMap<String, String>,
    is_missing: bool,
}

/// Begins a transaction, calls [`write`], and commits, or takes everything back.
pub async fn import(
    pool: &PgPool,
    region: &Region,
    answer: &OpenBetaAnswer,
    accept_missing: bool,
) -> Result<Outcome<OpenBetaReport>, Error> {
    let mut tx = pool.begin().await?;
    let report = write(&mut tx, region, answer).await?;
    if (report.too_many_gone || report.too_few_climbs) && !accept_missing {
        tx.rollback().await?;
        return Ok(Outcome::TooManyGone(report));
    }
    tx.commit().await?;
    Ok(Outcome::Imported(report))
}

/// The whole import, without the commit.
pub async fn write(
    tx: &mut Tx<'_>,
    region: &Region,
    answer: &OpenBetaAnswer,
) -> Result<OpenBetaReport, Error> {
    let rows = rows(region, answer);
    let data_time = utc_text(tx, answer.fetched_at).await?;
    let mut report = OpenBetaReport {
        region: region.name.to_string(),
        data_time: data_time.clone(),
        without_position: rows
            .iter()
            .filter(|row| row.region.is_some() && row.position().is_none())
            .map(|row| Source::OpenBeta(row.kind, row.object.uuid.clone()).to_string())
            .collect(),
        other_totals: answer.other_totals.clone(),
        too_few_climbs: is_too_few(answer)?,
        ..OpenBetaReport::default()
    };
    lock(tx).await?;
    check_age(tx, region, SOURCE, &data_time).await?;

    let gone = find_gone(tx, region, &rows, &mut report).await?;
    count_changes(tx, &rows, &mut report).await?;
    write_objects(tx, &rows, &data_time).await?;
    mark_missing(tx, &gone, &data_time).await?;
    insert_run(tx, region, SOURCE, &data_time).await?;

    report_records(answer, &mut report);
    report.matching = link(tx, region).await?;
    Ok(report)
}

fn rows<'a>(region: &'a Region, answer: &'a OpenBetaAnswer) -> Vec<Row<'a>> {
    let row = |kind, region| {
        move |object| Row {
            kind,
            region,
            object,
        }
    };
    let above = answer.above.iter().map(row(OpenBetaKind::Area, None));
    let region = Some(region.name);
    let areas = answer.areas.iter().map(row(OpenBetaKind::Area, region));
    let climbs = answer.climbs.iter().map(row(OpenBetaKind::Climb, region));
    above.chain(areas).chain(climbs).collect()
}

/// The text form of times in `beta-core`.
pub(crate) async fn utc_text(tx: &mut Tx<'_>, seconds: u64) -> Result<String, Error> {
    let text = sqlx::query_scalar(
        "SELECT to_char(to_timestamp($1::bigint) AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(i64::try_from(seconds)?)
    .fetch_one(&mut **tx)
    .await?;
    Ok(text)
}

/// The lists of climbs were cut off.
fn is_too_few(answer: &OpenBetaAnswer) -> Result<bool, Error> {
    let stated = usize::try_from(answer.total_climbs)?;
    let missing = stated.saturating_sub(answer.climbs.len());
    Ok(is_too_many(missing, stated))
}

/// Finds the stored objects of the region that are not in the answer.
async fn find_gone(
    tx: &mut Tx<'_>,
    region: &Region,
    rows: &[Row<'_>],
    report: &mut OpenBetaReport,
) -> Result<Vec<Key>, Error> {
    let known: Vec<(String, String)> = sqlx::query_as(
        "SELECT kind, uuid::text FROM openbeta_object
         WHERE region = $1 AND missing_since IS NULL ORDER BY kind, uuid",
    )
    .bind(region.name)
    .fetch_all(&mut **tx)
    .await?;
    let in_answer: BTreeSet<Key> = rows.iter().map(Row::key).collect();
    let mut gone = Vec::new();
    for (kind, uuid) in known {
        let kind = read_kind(&kind)?;
        let changes = report.changes(kind);
        changes.known += 1;
        let key = (kind_text(kind), uuid);
        if !in_answer.contains(&key) {
            changes.newly_gone += 1;
            gone.push(key);
        }
    }
    let known = report.areas.known + report.climbs.known;
    report.too_many_gone = is_too_many(gone.len(), known);
    Ok(gone)
}

async fn count_changes(
    tx: &mut Tx<'_>,
    rows: &[Row<'_>],
    report: &mut OpenBetaReport,
) -> Result<(), Error> {
    let stored = load_stored(tx, rows).await?;
    for row in rows.iter().filter(|row| row.region.is_some()) {
        let changes = report.changes(row.kind);
        changes.read += 1;
        match stored.get(&row.key()) {
            None => changes.new += 1,
            Some(stored) => {
                let object = row.object;
                let is_same = stored.parent == object.parent
                    && stored.longitude.zip(stored.latitude) == row.position()
                    && stored.fields == object.fields;
                changes.changed += usize::from(!is_same);
                changes.back += usize::from(stored.is_missing);
            }
        }
    }
    Ok(())
}

async fn load_stored(tx: &mut Tx<'_>, rows: &[Row<'_>]) -> Result<BTreeMap<Key, Stored>, Error> {
    type Columns = (
        String,
        String,
        Option<String>,
        Option<f64>,
        Option<f64>,
        Json<BTreeMap<String, String>>,
        bool,
    );
    let (kinds, uuids): (Vec<_>, Vec<_>) = rows.iter().map(Row::key).unzip();
    let stored: Vec<Columns> = sqlx::query_as(
        "SELECT kind, uuid::text, parent::text, ST_X(place), ST_Y(place), fields,
                missing_since IS NOT NULL
         FROM openbeta_object
         JOIN unnest($1::text[], $2::text[]::uuid[]) AS a (kind, uuid) USING (kind, uuid)",
    )
    .bind(kinds)
    .bind(uuids)
    .fetch_all(&mut **tx)
    .await?;
    stored
        .into_iter()
        .map(|columns| {
            let (kind, uuid, parent, longitude, latitude, Json(fields), is_missing) = columns;
            let stored = Stored {
                parent,
                longitude,
                latitude,
                fields,
                is_missing,
            };
            Ok(((kind_text(read_kind(&kind)?), uuid), stored))
        })
        .collect()
}

async fn write_objects(tx: &mut Tx<'_>, rows: &[Row<'_>], data_time: &str) -> Result<(), Error> {
    let (kinds, uuids): (Vec<_>, Vec<_>) = rows.iter().map(Row::key).unzip();
    let parents: Vec<Option<&str>> = rows.iter().map(|r| r.object.parent.as_deref()).collect();
    let regions: Vec<Option<&str>> = rows.iter().map(|row| row.region).collect();
    let mut fields = Vec::new();
    for row in rows {
        fields.push(serde_json::to_string(&row.object.fields)?);
    }
    let positions = rows.iter().map(|row| row.position().unzip());
    let (longitudes, latitudes): (Vec<_>, Vec<_>) = positions.unzip();
    sqlx::query(
        "INSERT INTO openbeta_object (kind, uuid, parent, region, fields, place, synced_at)
         SELECT kind, uuid::uuid, parent::uuid, region, fields::jsonb,
                ST_SetSRID(ST_MakePoint(longitude, latitude), 4326), $8::text::timestamptz
         FROM unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[],
                     $6::float8[], $7::float8[])
             AS a (kind, uuid, parent, region, fields, longitude, latitude)
         ON CONFLICT (kind, uuid) DO UPDATE SET
             parent = EXCLUDED.parent, region = EXCLUDED.region, fields = EXCLUDED.fields,
             place = EXCLUDED.place, synced_at = EXCLUDED.synced_at, missing_since = NULL",
    )
    .bind(kinds)
    .bind(uuids)
    .bind(parents)
    .bind(regions)
    .bind(fields)
    .bind(longitudes)
    .bind(latitudes)
    .bind(data_time)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn mark_missing(tx: &mut Tx<'_>, gone: &[Key], data_time: &str) -> Result<(), Error> {
    let (kinds, uuids): (Vec<&str>, Vec<&str>) = gone
        .iter()
        .map(|(kind, uuid)| (*kind, uuid.as_str()))
        .unzip();
    sqlx::query(
        "UPDATE openbeta_object o SET missing_since = $3::text::timestamptz
         FROM unnest($1::text[], $2::text[]) AS a (kind, uuid)
         WHERE o.kind = a.kind AND o.uuid = a.uuid::uuid",
    )
    .bind(kinds)
    .bind(uuids)
    .bind(data_time)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Builds all records, to count what can't be read and to measure the memory.
fn report_records(answer: &OpenBetaAnswer, report: &mut OpenBetaReport) {
    let before = Memory::now();
    let climbs = answer.climbs.iter();
    let routes: Vec<RouteRecord> = climbs.map(|c| read_climb(c, &report.data_time)).collect();
    let areas = answer.areas.iter();
    let areas: Vec<AreaRecord> = areas.map(|a| read_area(a, &report.data_time)).collect();
    report.memory = Memory::new(before, Memory::now(), &routes, &areas);
    report.unreadable = Unreadable::count(&routes);
}

impl Row<'_> {
    fn key(&self) -> Key {
        (kind_text(self.kind), self.object.uuid.clone())
    }

    /// In the order of PostGIS: longitude, latitude.
    fn position(&self) -> Option<(f64, f64)> {
        self.object.longitude.zip(self.object.latitude)
    }
}

impl OpenBetaReport {
    fn changes(&mut self, kind: OpenBetaKind) -> &mut Changes {
        match kind {
            OpenBetaKind::Area => &mut self.areas,
            OpenBetaKind::Climb => &mut self.climbs,
        }
    }
}

fn kind_text(kind: OpenBetaKind) -> &'static str {
    match kind {
        OpenBetaKind::Area => "area",
        OpenBetaKind::Climb => "climb",
    }
}

fn read_kind(kind: &str) -> Result<OpenBetaKind, Error> {
    match kind {
        "area" => Ok(OpenBetaKind::Area),
        "climb" => Ok(OpenBetaKind::Climb),
        other => Err(format!("unknown kind of object: {other}").into()),
    }
}
