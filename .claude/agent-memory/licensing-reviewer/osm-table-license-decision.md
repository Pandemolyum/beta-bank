---
name: osm-table-license-decision
description: osm_object has no license column on purpose (approved Phase 1a design). What to check when another source, the API or a database export arrives.
metadata:
  type: project
---

Reviewed 2026-12-24 on branch phase-1-osm-import. No blocking problem.

- `osm_object` has no `license` column. The approved design (`docs/designs/phase-1a-osm-import.md`, "Tables") says that the table holds only OSM data, and `osm::read` sets `ODbL-1.0`. I accepted this, and suggested a `COMMENT ON TABLE` in a new migration, so that a dump names its license.
- `synced_at` is the time of the data that Overpass states, not the time of the import. This is on purpose, so that an old saved file never looks fresh.
- `target/osm/*.json` holds raw answers with mapper names. It is ignored by git, and the README says not to pass the files on.

**Why:** the design argues that one license per table can't be wrong, but the license is lost for any reader that skips `osm::read`.

**How to apply:** Do not report the missing column again while only OSM data is in the table. Report it if another source is written there, or if an API, export or region pack reads the table with plain SQL and sends no license. When OpenBeta or user records arrive, check that they bring their own license, and that the import can't fail on or change an ID whose main link is not from OSM: `load_links` reads only OSM links, so `plan` can't see such a main link.
