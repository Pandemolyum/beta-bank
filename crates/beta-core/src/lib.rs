//! Shared domain logic for Beta Bank.
//!
//! Compiled natively for the server crates and to WASM for the app.

// Common causes of a panic. The parsers must not crash on any input.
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

pub mod area;
pub mod grade;
pub mod html;
pub mod length;
mod number;
pub mod openbeta;
pub mod osm;
pub mod osm_join;
pub mod photo;
pub mod route;
pub mod search;
pub mod source;
pub mod source_match;
pub mod topo;
pub mod tree;

/// The version of this crate.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_package() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
    }
}
