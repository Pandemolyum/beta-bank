---
paths:
  - "crates/beta-core/**"
---

# beta-core crate

`beta-core` is compiled twice: to `wasm32-unknown-unknown` via wasm-pack for the app, and natively for `beta-server` / `beta-ingest`. Anything here must behave identically in both.

- Must build for `wasm32-unknown-unknown`. No `std::fs`, `std::net`, threads, `tokio`, or system time calls in core logic; take time, randomness and I/O as inputs from the caller.
- Select WASM glue by build target (`cfg(all(target_arch = "wasm32", target_os = "unknown"))`), never by a Cargo feature: a forgotten feature gives a package without exports and no error. This also keeps JS bindings out of the server build.
- Keep `wasm-bindgen` exports in the thin boundary module (`src/boundary.rs`); domain types and functions stay plain Rust and are unit-tested natively.
- Boundary functions never panic on input data. Return an error, or a value that marks the input as unreadable.
- Prefer `serde` types at the WASM boundary; keep the exported surface small and stable since the Angular app depends on it.
- Watch binary size: avoid heavy deps (big regex/unicode tables, full image codec sets) without a reason; enable only needed features.
- Verify both targets after changes, from `app/`: `npm run check:rust`, `npm run wasm` and `npm run test:wasm`.
