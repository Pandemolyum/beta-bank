//! Imports open climbing data into the database.
//!
//! The designs are in `docs/designs/phase-1a-osm-import.md` and
//! `docs/designs/phase-1b-openbeta-import.md`. That of the area tree is in
//! `docs/designs/phase-1c-read-api.md`, and that of the photos in
//! `docs/designs/phase-1f-topo-viewer.md`. Copies of the photos are in
//! `docs/designs/phase-2a-region-packs.md`, and the map files in
//! `docs/designs/phase-2c-map-view.md`.

use sqlx::migrate::Migrator;

pub mod commons;
pub mod commons_store;
pub mod copies;
pub mod http;
pub mod ids;
pub mod link;
pub mod map;
pub mod openbeta;
pub mod openbeta_store;
pub mod overpass;
pub mod region;
pub mod report;
pub mod store;
mod tree_store;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The tables. Only the imports apply it.
pub static MIGRATOR: Migrator = sqlx::migrate!();
