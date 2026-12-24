---
name: openbeta-import-decisions
description: License judgments on the OpenBeta import and the OSM/OpenBeta matching (Phase 1b), and what to check when user records, manual joins, an API or OSM write-back arrive.
metadata:
  type: project
---

Reviewed 2026-12-24 on branch phase-1b-openbeta-import. No blocking problem.

- License per table, as for OSM ([[osm-table-license-decision]]): `openbeta_object` is CC0. `source_link` is ODbL, because the matches are calculated with OSM data. Table comments say so. No `license` column, on purpose.
- `synced_at` of OpenBeta objects is the time of the request, because the answer has no time.
- The list of matches in `target/matches/` contains OSM data. Its first line carries the attribution. It is not in git.
- OpenBeta user names (`authorMetadata`) and photos are not requested. First-ascent names are, see [[fixture-data-decisions]].
- Every OpenBeta object has its own ID, so no OSM object is ever linked to an ID with an OpenBeta main object.

**Why:** the approved design (`docs/designs/phase-1b-openbeta-import.md`) decided these points, and OpenBeta stays separable from OSM until the OSM community has discussed an import.

**How to apply:** Do not report these again. Do check:
- When user records or manual joins arrive: every import deletes all part links of the OpenBeta objects in the region and rebuilds them from the matches. A link that a person made would be lost. Reported as low on 2026-12-24.
- When OSM write-back arrives: an ID can have an OSM and an OpenBeta record. Only values from the OSM record or from the user may be sent to OSM, never a value that came from the OpenBeta record.
- When the API or packs read `openbeta_object` with plain SQL: the license and source must go with it.
