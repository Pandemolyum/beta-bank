//! Everything exported to TypeScript.
//!
//! Compiled only for `wasm32-unknown-unknown`. Keep domain logic out of this
//! file, so that it can be tested without WASM.

use wasm_bindgen::prelude::*;

/// Runs when the module loads. Writes panic messages to the browser console.
#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen(js_name=coreVersion)]
pub fn core_version() -> String {
    crate::version().to_string()
}

#[wasm_bindgen(js_name=buildCommit)]
pub fn build_commit() -> String {
    option_env!("BETA_COMMIT").unwrap_or("unknown").to_string()
}
