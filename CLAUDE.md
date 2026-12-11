# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project status

Beta Bank is a mobile-first, offline-capable app for outdoor climbers, built on open data (OSM + Wikimedia Commons, modeled on openclimbing.org). It is in the **pre-code stage**: no source, build system or tests yet.

- [`docs/FEATURES.md`](docs/FEATURES.md): the spec (vision, data sources and licensing, features by tier, architecture, data model, open questions). Read it before design decisions.
- [`docs/designs/PLAN-OVERVIEW.md`](docs/designs/PLAN-OVERVIEW.md): the build order, by phase.

When scaffolding code, add the real build, lint and test commands here (including how to run a single test).

## Architecture in one paragraph

Angular UI wrapped with Capacitor (Android first), plus a shared Rust crate `beta-core` that is compiled to WASM for the app and used natively by the Rust backend. **Domain logic goes in `beta-core`, never in TypeScript**; Angular owns UI and drawing interaction only. Path-scoped rules in `.claude/rules/` hold the per-area details and load when matching files are touched.

## Folder structure

Items marked *(planned)* don't exist yet; create them in this shape.

```
beta-bank/
├── Cargo.toml              # (planned) workspace root
├── crates/                 # (planned)
│   ├── beta-core/          # shared domain logic: built to WASM for the app and natively for the server
│   ├── beta-server/        # Axum API, region packs, OSM/Commons publishing proxy
│   └── beta-ingest/        # OSM (Overpass/Geofabrik) and OpenBeta (Parquet) ingest workers
├── app/                    # (planned) Angular + Capacitor app; wasm-pack output goes to app/src/wasm/beta-core
├── docs/
│   ├── FEATURES.md         # the spec
│   └── designs/            # build plans (PLAN-OVERVIEW.md)
└── .claude/
    ├── rules/              # path-scoped rules, one per area
    ├── skills/             # /build-wasm, /android-run, /check-source-license, /osm-query
    ├── agents/             # licensing-reviewer, wasm-boundary-reviewer, spec-keeper
    ├── hooks/              # format-on-edit and the reviewer agents' Bash allowlist
    └── output-styles/
```

## Always-on constraints

- The data model follows OSM's climbing schema so edits can be written back to OSM.
- The merged route database is ODbL. Every record carries provenance (source, ID, license). Details and banned sources: `.claude/rules/data-licensing.md`.
- Never fetch tiles from `tile.openstreetmap.org`; offline maps come from extracts, pre-built vector tiles, or the self-hosted tile server.
- Don't silently resolve the [open questions in FEATURES.md §6](docs/FEATURES.md#6-open-questions) in code; ask, or record the decision in the spec.
