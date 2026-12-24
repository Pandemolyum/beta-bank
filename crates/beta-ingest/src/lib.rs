//! Imports open climbing data into the database.
//!
//! The designs are in `docs/designs/phase-1a-osm-import.md` and
//! `docs/designs/phase-1b-openbeta-import.md`.

pub mod http;
pub mod ids;
pub mod link;
pub mod openbeta;
pub mod openbeta_store;
pub mod overpass;
pub mod region;
pub mod report;
pub mod store;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
