//! Which import was the last one.

use sqlx::PgConnection;

use crate::Error;

/// The number of the last import of climbs, areas or photos. Each has a higher one, which it
/// writes in its own transaction. `None` without any import.
pub async fn last_import(db: &mut PgConnection) -> Result<Option<i64>, Error> {
    let last = sqlx::query_scalar("SELECT max(id) FROM import_run");
    Ok(last.fetch_one(db).await?)
}
