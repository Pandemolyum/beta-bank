//! Turns stored objects into climbs and areas, and these into the JSON answers of the API.
//! Also has the format of a pack, and the reader, which answers from a pack without a server.
//!
//! The design is in `docs/designs/phase-2a-region-packs.md`.

// Common causes of a panic. A pack can be damaged, and must not crash the reader.
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]

pub mod answer;
mod credit;
pub mod format;
mod json;
pub mod object;
pub mod photo;
pub mod reader;
pub mod tree;
