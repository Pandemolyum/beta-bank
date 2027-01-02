//! Turns rows of the database into the types of `beta-core`.
//!
//! The design is in `docs/designs/phase-1c-read-api.md`, and that of the photos in
//! `docs/designs/phase-1f-topo-viewer.md`. That of the packs is in
//! `docs/designs/phase-2a-region-packs.md`, and that of the map files in
//! `docs/designs/phase-2c-map-view.md`. The tables are in
//! `crates/beta-ingest/migrations/`.

use std::fmt;

pub mod import;
pub mod load;
pub mod map;
pub mod object;
pub mod pack;
pub mod photo;
pub mod tree;

#[derive(Debug)]
pub enum Error {
    Database(sqlx::Error),
    /// The database has something that the imports never write.
    Data(String),
    /// The area has more climbs than a pack may have.
    TooLarge,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Database(error) => error.fmt(f),
            Error::Data(problem) => f.write_str(problem),
            Error::TooLarge => f.write_str("the area is too large"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Database(error) => Some(error),
            Error::Data(_) | Error::TooLarge => None,
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Error {
        Error::Database(error)
    }
}
