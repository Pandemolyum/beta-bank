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
- Topo lines are left out, because their photo could not be credited.
- **Open, reported as medium:** a pitch in the API has only `source`. The design says that its license and time are those of the record. The license is, but the time can differ: a pitch that went missing before its relation, or that came without a position, has an older `synced_at`.

**Why:** the design (`docs/designs/phase-1c-read-api.md`) decided the first four points. The reason that it gives for pitches is wrong in these two cases.

**How to apply:** Do not report the accepted points again. Check if the pitch times were fixed or accepted. Also check:
- When user records arrive: every import deletes all of `tree_link` and makes it again from OSM and OpenBeta only, so a place that a user chose would be lost. `beta-db` stops with an error on `user/` and `commons/` sources, and does not drop them.
- When OSM write-back arrives: never send a value from a list entry, because the entry does not say which source it is from. `wall_order` always comes from OpenBeta. See [[openbeta-import-decisions]].
- When photos arrive: the fixed attribution of two sources is not enough, see [[commons-attribution-fields]].
- When the server is opened to others: ODbL 4.6 asks to offer the whole derived database, or the changes, in machine-readable form.
