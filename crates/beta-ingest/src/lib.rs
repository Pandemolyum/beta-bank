//! Imports open climbing data into the database.
//!
//! The design is in `docs/designs/phase-1a-osm-import.md`.

pub mod ids;
pub mod overpass;
pub mod report;
pub mod store;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
