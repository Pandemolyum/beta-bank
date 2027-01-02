//! Finds climbs and areas by name, and climbs by grade, type and photo lines.
//!
//! The index is made from packs, as on a phone, and stays in memory until the next import.

use std::sync::Arc;

use axum::extract::{RawQuery, State};
use axum::http::HeaderMap;
use axum::response::Response;
use beta_core::osm_join::What;
use beta_db::import::last_import;
use beta_db::pack;
use beta_db::tree::children;
use beta_pack::format::Pack;
use beta_pack::reader::Reader;
use beta_pack::search::{Question, SearchIndex};
use beta_pack::tree::child_ids;
use sqlx::{PgConnection, PgPool};
use tokio::sync::Mutex;

use crate::begin;
use crate::error::Error;
use crate::packs::compressed;

/// The index of everything in the database. Every request shares it.
pub type SharedIndex = Arc<Mutex<Kept<SearchIndex>>>;

/// The climbs and areas that fit the question.
pub async fn search(
    State(pool): State<PgPool>,
    State(shared): State<SharedIndex>,
    headers: HeaderMap,
    RawQuery(question): RawQuery,
) -> Result<Response, Error> {
    let question = question.unwrap_or_default();
    let question = Question::read(&question).ok_or(Error::BadRequest)?;
    let index = current(&pool, &shared).await?;
    let text = index.answer(&question);
    let text = text.ok_or_else(|| Error::Internal("the answer has no JSON".to_string()))?;
    compressed(&headers, text)
}

/// The index for the last import. Only one request at a time makes it.
async fn current(pool: &PgPool, shared: &SharedIndex) -> Result<Arc<SearchIndex>, Error> {
    // Before the transaction. Otherwise each waiting request would hold a connection, and one
    // with an older state could replace a newer index.
    let mut kept = shared.lock().await;
    let mut tx = begin(pool).await?;
    let number = last_import(&mut tx).await?;
    let make = async move || {
        let packs = load_packs(&mut tx).await?;
        tx.commit().await?;
        let mut index = SearchIndex::default();
        for pack in packs {
            // The index has no addresses of images.
            Reader::from_pack(pack, "").add_to(&mut index);
        }
        Ok(index)
    };
    kept.get(number, make).await
}

/// Of each area with nothing above it. Together they have everything.
async fn load_packs(db: &mut PgConnection) -> Result<Vec<Pack>, Error> {
    let top = children(db, None).await?;
    let mut packs = Vec::new();
    for area in child_ids(&top, What::Area) {
        packs.extend(pack::load(db, area, None).await?);
    }
    Ok(packs)
}

/// A value that is made again only after another import.
pub struct Kept<T> {
    /// With the number of the import that it was made for.
    value: Option<(Option<i64>, Arc<T>)>,
}

impl<T> Default for Kept<T> {
    fn default() -> Kept<T> {
        Kept { value: None }
    }
}

impl<T> Kept<T> {
    /// If `make` fails, nothing is kept, and the next call tries again.
    async fn get(
        &mut self,
        number: Option<i64>,
        make: impl AsyncFnOnce() -> Result<T, Error>,
    ) -> Result<Arc<T>, Error> {
        if let Some((kept, value)) = &self.value
            && *kept == number
        {
            return Ok(value.clone());
        }
        // Also frees the old one before a new one is made.
        self.value = None;
        let value = Arc::new(make().await?);
        self.value = Some((number, value.clone()));
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[tokio::test]
    async fn a_value_is_made_once_for_each_import() {
        let calls = Cell::new(0);
        let make = async || {
            calls.set(calls.get() + 1);
            Ok(calls.get())
        };
        let fail = async || Err(Error::NotFound);
        let mut kept = Kept::default();
        // A database without an import has no number.
        for (number, expected) in [
            (None, 1),
            (None, 1),
            (Some(1), 2),
            (Some(1), 2),
            (Some(2), 3),
        ] {
            assert_eq!(*kept.get(number, make).await.unwrap(), expected);
        }
        assert!(kept.get(Some(3), fail).await.is_err());
        assert_eq!(*kept.get(Some(3), make).await.unwrap(), 4);
        assert_eq!(*kept.get(Some(3), fail).await.unwrap(), 4);
    }
}
