# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project status

Beta Bank is a mobile-first, offline-capable app for outdoor climbers, built on open data (OSM + Wikimedia Commons, modeled on openclimbing.org). The build path from Rust to Android works. `beta-core` has the data types, the parsers, grade conversion, the rules for photo credits, and those that join OSM objects, match OSM with OpenBeta, and make one area tree. `beta-ingest` imports two regions, Red River Gorge and Falls of Lana, from OSM and OpenBeta into PostGIS, the credits and copies of their photos from Wikimedia Commons, and cuts their maps out of a Protomaps build. `beta-server` answers read-only requests for areas, climbs, photos and the map, and sends an area as one pack for offline use. `beta-pack` makes the answers from stored objects, on the server and from a pack, and the index of the search from packs. The app shows them, from the start area down to a climb, draws the climbs as lines on their photos, and converts grades and lengths to what the climber chose in the settings. A map shows all crags and the position of the climber. A search finds climbs and areas by name, grade and type, in the downloads and on the server. The Android app can download an area with its photos and its map, and then shows and searches it without a network. Everything else needs the server.

- [`README.md`](README.md): tools to install, all commands, and the manual Android check.
- [`docs/FEATURES.md`](docs/FEATURES.md): the spec (vision, data sources and licensing, features by tier, architecture, data model, open questions). Read it before design decisions.
- [`docs/designs/PLAN-OVERVIEW.md`](docs/designs/PLAN-OVERVIEW.md): the build order, by phase.

## Commands

Run from `app/`. `build`, `start` and `test` rebuild both WASM packages first; `npx ng ...` rebuilds none.

| Command | What it does |
|---|---|
| `npm run setup` | First-time setup: npm packages, test browser, WASM packages |
| `npm run build` | WASM packages, then the production web app |
| `npm start` | WASM packages, then the development server |
| `npm run wasm` | WASM packages only: `beta-core`, and `beta-pack`, the reader of packs |
| `npm run lint` | ESLint and Prettier for `app/` |
| `npm run check:rust` | rustfmt, clippy (native and WASM) and native tests |
| `npm run coverage:rust` | Test coverage of the parsers and of the rules for joining, matching and the area tree in `beta-core` (at least 90%); needs `cargo-llvm-cov` |
| `npm run db:start`, `npm run db:stop` | Starts and stops the development database (PostGIS in Docker) |
| `npm run db:backup`, `npm run db:restore -- <file>` | Saves the database in `backups/`, and restores it next to the current one. Make a backup before an import. A restore needs a stopped server. |
| `npm run import:osm -- red-river-gorge` | Imports the region (or `falls-of-lana`) from Overpass into the database; `--file <answer>` imports a saved answer |
| `npm run import:openbeta -- red-river-gorge` | The same from the OpenBeta API. Both imports then match the two sources. |
| `npm run import:commons -- falls-of-lana` | Credits and image addresses of the photos with lines, from the Commons API, and copies of the images in `data/photos/`; run it after `import:osm` |
| `npm run import:map -- red-river-gorge` | Cuts the map of the region out of the newest Protomaps build, with Docker, into `data/maps/` |
| `npm run server` | Read API on `http://127.0.0.1:3000`; needs `npm run db:start` and data from the imports |
| `npm run check:packs` | Compares every answer from packs, and a sample of searches, with the running server, and reports crags on no map; run it after importing a new region |
| `npm run test:db` | Tests of `beta-ingest`, `beta-db` and `beta-server` that need the database; run `npm run db:start` first |
| `npm test` | Angular unit tests |
| `npm run test:wasm` | Calls the WASM packages from Node; run `npm run wasm` first |
| `npm run test:e2e` | Checks the last production build in Chromium; run `npm run build` first. `E2E_CHROMIUM=<program>` uses another Chromium. |
| `npm run android:apk` | Debug APK from the last production build |
| `npm run android:run -- --target <id>` | Runs the last production build on a device |

Run one test:

- Rust: `cargo test -p beta-core <name>`
- Angular: `npx ng test --watch=false --filter '<name>'`
- WASM: `node --test --test-name-pattern '<name>' wasm-tests`

## Architecture in one paragraph

Angular UI wrapped with Capacitor (Android first), plus a shared Rust crate `beta-core` that is compiled to WASM for the app and used natively by the Rust backend. A second crate, `beta-pack`, turns stored objects into the JSON answers: the server uses it, and as a second WASM package it reads region packs. **Domain logic goes in `beta-core`, never in TypeScript**; Angular owns UI and drawing interaction only. Path-scoped rules in `.claude/rules/` hold the per-area details and load when matching files are touched.

## Folder structure

```
beta-bank/
├── README.md
├── Cargo.toml              # workspace root
├── rust-toolchain.toml     # pinned Rust version
├── .github/workflows/      # CI
├── crates/
│   ├── beta-core/          # shared domain logic: built to WASM for the app and natively for the server
│   ├── beta-pack/          # from stored objects to JSON answers, the format of region packs, their reader, and the index of the search (server and WASM)
│   ├── beta-db/            # loads climbs, areas, the area tree and packs from the database; used by the server and the imports
│   ├── beta-server/        # Axum read API with region packs; later also the OSM/Commons publishing proxy
│   └── beta-ingest/        # OSM (Overpass/Geofabrik), OpenBeta (API), Commons (photo credits and copies) and Protomaps (map files) ingest workers
├── app/                    # Angular + Capacitor app; wasm-pack output goes to app/src/wasm/ (generated, not in git)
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
