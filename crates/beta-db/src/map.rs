//! Loads which map files there are.

pub use beta_pack::map::{MapRow, is_map_name};
use sqlx::PgConnection;

use crate::Error;

/// A row of `map_file`, from the name to the time of the data.
type Row = (String, i32, f64, f64, f64, f64, String);

/// The map files of these regions, or all, by name. A region can have none.
pub async fn map_files(
    db: &mut PgConnection,
    regions: Option<&[String]>,
) -> Result<Vec<MapRow>, Error> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT name, bytes, south, west, north, east,
                to_char(data_time AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM map_file WHERE $1::text[] IS NULL OR region = ANY($1)
         ORDER BY name COLLATE \"C\"",
    )
    .bind(regions)
    .fetch_all(db)
    .await?;
    let rows = rows.into_iter();
    rows.map(|(name, bytes, south, west, north, east, data_time)| {
        let bytes = u32::try_from(bytes)
            .map_err(|_| Error::Data(format!("a map file has {bytes} bytes")))?;
        Ok(MapRow {
            name,
            bytes,
            south,
            west,
            north,
            east,
            data_time,
        })
    })
    .collect()
}
