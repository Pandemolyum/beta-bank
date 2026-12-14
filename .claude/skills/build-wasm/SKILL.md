---
name: build-wasm
description: Build the beta-core Rust crate to WebAssembly with wasm-pack and make it available to the Angular app. Use after changing beta-core or when the app reports a missing/stale WASM package.
allowed-tools: Bash(cargo *) Bash(npm *) Bash(npx ng *) Read
---

Build `crates/beta-core` for the Angular app.

1. Run `cargo test -p beta-core` first; stop and report if tests fail.
2. In `app/`: `npm run wasm`. It is always a release build.
3. Report the `.wasm` file size that it prints and compare it with the previous build if known.
4. If the app's TypeScript imports from the package, run `npx ng build` in `app/` to confirm the bindings still type-check. (`npm run build` would build the WASM package again.)
