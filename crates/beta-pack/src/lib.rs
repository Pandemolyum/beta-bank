//! Turns stored objects into climbs and areas, and these into the JSON answers of the API.
//! Also has the format of a pack, and the reader, which answers from a pack without a server.
//!
//! Compiled natively for the server crates, and to WASM for the app. The design is in `docs/designs/phase-2a-region-packs.md`.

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

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod boundary;

pub mod answer;
mod collect;
mod credit;
pub mod format;
mod json;
pub mod map;
pub mod object;
pub mod photo;
pub mod reader;
pub mod search;
pub mod tree;
