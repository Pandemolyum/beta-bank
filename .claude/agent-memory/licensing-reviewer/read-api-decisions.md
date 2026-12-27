---
name: read-api-decisions
description: License judgments on the read API and tree_link (Phase 1c), the open point about pitch provenance, and what to check when user records, photos or a public server arrive.
metadata:
  type: project
---

Reviewed 2026-12-25 on branch phase-1c-read-api. No blocking problem.

- Every successful answer has ODbL-1.0 and both attributions, also for a climb that only OpenBeta has, because its place in the tree is calculated with OSM data. Error answers have none, on purpose.
- `tree_link` is ODbL. Its table comment says so. No `license` column, on purpose, as in [[osm-table-license-decision]].
- In lists and paths, only grades name their sources. Name, type, position and styles do not. The approved design accepts this, because the records of the item have the source.
- Topo lines are sent since Phase 1f (2026-12-27), only inside a photo with a complete credit, see [[commons-attribution-fields]].
- Pitch times: fixed. Seen on 2026-12-25 in `json.rs`: a pitch has its own `source_url`, `version`, `synced_at` and `missing_since`. Its license is that of the record. For the app, see [[app-screens-decisions]].
- `Access-Control-Allow-Origin: *` (Phase 1d) has no license effect, because every answer is public and carries its license and attribution.

**Why:** the design (`docs/designs/phase-1c-read-api.md`) decided the first four points.

**How to apply:** Do not report the accepted points again. Check:
- When user records arrive: every import deletes the `tree_link` rows of its region and of the areas above it (since Phase 1f), and makes them again from OSM and OpenBeta only, so a place that a user chose would be lost. `beta-db` stops with an error on `user/` and `commons/` sources, and does not drop them.
- When OSM write-back arrives: never send a value from a list entry, because the entry does not say which source it is from. `wall_order` always comes from OpenBeta. See [[openbeta-import-decisions]].
- When the server is opened to others: ODbL 4.6 asks to offer the whole derived database, or the changes, in machine-readable form.
