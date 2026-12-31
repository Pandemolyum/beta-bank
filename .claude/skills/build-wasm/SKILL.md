---
name: build-wasm
description: Build the beta-core and beta-pack Rust crates to WebAssembly with wasm-pack and make them available to the Angular app. Use after changing one of them or when the app reports a missing/stale WASM package.
allowed-tools: Bash(cargo *) Bash(npm *) Bash(npx ng *) Read
---

Build the two WASM packages for the Angular app:

| Package | From | Changes with | The app loads it |
|---|---|---|---|
| `app/src/wasm/beta-core` | `crates/beta-core` | `beta-core` | At its start |
| `app/src/wasm/beta-pack` | `crates/beta-pack`, which contains `beta-core` | Either crate | From step 12 of the build plan on, only for a downloaded area |

1. Run `cargo test -p beta-core -p beta-pack` first; stop and report if tests fail.
2. In `app/`: `npm run wasm`. It always makes release builds of both packages.
3. Report both `.wasm` file sizes that it prints and compare them with the previous build if known. `beta-core` must stay small, because it delays each start. In `beta-pack`, `collect()` into a map or a set adds sorting code for each type: use `collect.rs`.
4. If the app's TypeScript imports from a package, run `npx ng build` in `app/` to confirm the bindings still type-check. (`npm run build` would build the WASM packages again.)
