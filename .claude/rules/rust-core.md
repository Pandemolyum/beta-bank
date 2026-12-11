---
paths:
  - "crates/beta-core/**"
---

# beta-core crate

`beta-core` is compiled twice: to `wasm32-unknown-unknown` via wasm-pack for the app, and natively for `beta-server` / `beta-ingest`. Anything here must behave identically in both.

- Must build for `wasm32-unknown-unknown`. No `std::fs`, `std::net`, threads, `tokio`, or system time calls in core logic; take time, randomness and I/O as inputs from the caller.
- Gate platform-specific glue behind features (e.g. `wasm` feature for `wasm-bindgen` exports) so the server build doesn't pull in JS bindings.
- Keep `wasm-bindgen` exports in a thin boundary module; domain types and functions stay plain Rust and are unit-tested natively.
- Prefer `serde` types at the WASM boundary; keep the exported surface small and stable since the Angular app depends on it.
- Watch binary size: avoid heavy deps (big regex/unicode tables, full image codec sets) without a reason; enable only needed features.
- Verify both targets after changes: `cargo test -p beta-core` and `wasm-pack build crates/beta-core --target web`.
