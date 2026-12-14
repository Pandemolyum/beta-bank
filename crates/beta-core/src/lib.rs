//! Shared domain logic for Beta Bank.
//!
//! Compiled natively for the server crates and to WASM for the app.

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod boundary;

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
