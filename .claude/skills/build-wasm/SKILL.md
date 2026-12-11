---
name: build-wasm
description: Build the beta-core Rust crate to WebAssembly with wasm-pack and make it available to the Angular app. Use after changing beta-core or when the app reports a missing/stale WASM package.
argument-hint: "[--release]"
allowed-tools: Bash(cargo *) Bash(wasm-pack *) Bash(npm *) Read
---

Build `crates/beta-core` for the Angular app.

1. Run `cargo test -p beta-core` first; stop and report if tests fail.
2. Build: `wasm-pack build crates/beta-core --target web --out-dir ../../app/src/wasm/beta-core` (add `--release` if `$ARGUMENTS` contains `--release`, otherwise `--dev`).
3. Report the size of the generated `.wasm` file and compare it with the previous build if known.
4. If the app's TypeScript imports from the package, run `npm run build` in `app/` to confirm the bindings still type-check.

Note: until the workspace exists, check that `crates/beta-core/Cargo.toml` is present and say so if it isn't, rather than creating it.
