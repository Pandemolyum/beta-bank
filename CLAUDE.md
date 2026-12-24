# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project status

Beta Bank is a mobile-first, offline-capable app for outdoor climbers, built on open data (OSM + Wikimedia Commons, modeled on openclimbing.org). The build path from Rust to Android works. `beta-core` has the data types, the parsers, grade conversion, the rules that join OSM objects, and the rules that match OSM with OpenBeta. `beta-ingest` imports Red River Gorge from OSM and OpenBeta into PostGIS. The app still shows one placeholder page.

- [`README.md`](README.md): tools to install, all commands, and the manual Android check.
- [`docs/FEATURES.md`](docs/FEATURES.md): the spec (vision, data sources and licensing, features by tier, architecture, data model, open questions). Read it before design decisions.
- [`docs/designs/PLAN-OVERVIEW.md`](docs/designs/PLAN-OVERVIEW.md): the build order, by phase.

## Commands

Run from `app/`. `build`, `start` and `test` rebuild the WASM package first; `npx ng ...` does not.

| Command | What it does |
|---|---|
| `npm run setup` | First-time setup: npm packages, test browser, WASM package |
| `npm run build` | WASM package, then the production web app |
| `npm start` | WASM package, then the development server |
| `npm run wasm` | WASM package only |
| `npm run lint` | ESLint and Prettier for `app/` |
| `npm run check:rust` | rustfmt, clippy (native and WASM) and native tests |
| `npm run coverage:rust` | Test coverage of the parsers and of the joining and matching rules in `beta-core` (at least 90%); needs `cargo-llvm-cov` |
| `npm run db:start`, `npm run db:stop` | Starts and stops the development database (PostGIS in Docker) |
| `npm run import:osm -- red-river-gorge` | Imports the region from Overpass into the database; `--file <answer>` imports a saved answer |
| `npm run import:openbeta -- red-river-gorge` | The same from the OpenBeta API. Both imports then match the two sources. |
| `npm run test:db` | Tests of `beta-ingest` that need the database; run `npm run db:start` first |
| `npm test` | Angular unit tests |
| `npm run test:wasm` | Calls the WASM package from Node |
| `npm run test:e2e` | Checks the last production build in Chromium; run `npm run build` first |
| `npm run android:apk` | Debug APK from the last production build |
| `npm run android:run -- --target <id>` | Runs the last production build on a device |

Run one test:

- Rust: `cargo test -p beta-core <name>`
- Angular: `npx ng test --watch=false --filter '<name>'`
- WASM: `node --test --test-name-pattern '<name>' wasm-tests`

## Architecture in one paragraph

Angular UI wrapped with Capacitor (Android first), plus a shared Rust crate `beta-core` that is compiled to WASM for the app and used natively by the Rust backend. **Domain logic goes in `beta-core`, never in TypeScript**; Angular owns UI and drawing interaction only. Path-scoped rules in `.claude/rules/` hold the per-area details and load when matching files are touched.

## Folder structure

```
beta-bank/
├── README.md
├── Cargo.toml              # workspace root
├── rust-toolchain.toml     # pinned Rust version
├── .github/workflows/      # CI
├── crates/
│   ├── beta-core/          # shared domain logic: built to WASM for the app and natively for the server
│   ├── beta-server/        # Axum API, region packs, OSM/Commons publishing proxy (stub until step 7)
│   └── beta-ingest/        # OSM (Overpass/Geofabrik) and OpenBeta (API) ingest workers
├── app/                    # Angular + Capacitor app; wasm-pack output goes to app/src/wasm/beta-core (generated, not in git)
├── fixtures/               # test data: expected parser results and real records, with their own licenses (README.md)
├── docs/
│   ├── FEATURES.md         # the spec
│   └── designs/            # build plans (PLAN-OVERVIEW.md)
└── .claude/
    ├── rules/              # path-scoped rules, one per area
    ├── skills/             # /next-step (design, review, handoff), /build-wasm, /android-run, /check-source-license, /osm-query
    ├── agents/             # licensing-reviewer, wasm-boundary-reviewer, spec-keeper
    ├── hooks/              # format-on-edit and the reviewer agents' Bash allowlist
    └── output-styles/
```

## Always-on constraints

- The data model follows OSM's climbing schema so edits can be written back to OSM.
- The merged route database is ODbL. Every record carries provenance (source, ID, license). Details and banned sources: `.claude/rules/data-licensing.md`.
- Never fetch tiles from `tile.openstreetmap.org`; offline maps come from extracts, pre-built vector tiles, or the self-hosted tile server.
- Don't silently resolve the [open questions in FEATURES.md §6](docs/FEATURES.md#6-open-questions) in code; ask, or record the decision in the spec.
