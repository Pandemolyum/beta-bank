---
name: map-view-decisions
description: License judgments on the map and its PMTiles files (Phase 2c) - accepted points, 4 low findings, and what to check when the server opens, or tiles, hillshade or a dark style change.
metadata:
  type: project
---

Reviewed 2027-01-01 on branch phase-2c-map-view (code up to step 5, documentation not committed yet). No blocking problem.

Accepted:

- `map_file` has no `license` column. Its table comment names ODbL and CC BY 4.0, as in [[osm-table-license-decision]]. Source is `build`, sync time `imported_at`.
- Natural Earth is not in the credit, because it is in the public domain.
- The credit on the map has no links (`pointer-events: none`). They are in the line "Map:" below it. The approved design decides this.
- If several map files are used, the credit shows the oldest date, also if that file is not on the screen.
- `places_apart` and points from OpenBeta are a layer over the tiles. Nothing is written into them.
- `fixtures/map/` has its own row in `fixtures/README.md` and is not under MIT.

**Reported as low on 2027-01-01:**

1. `map.html`: ESA WorldCover has no copyright notice and no note that the data was changed (CC BY 4.0, section 3(a)).
2. `README.md`, "The server": says that every answer contains its license, but `/v1/maps/` has none, and `/v1/map` and packs name map files under a top-level ODbL without the CC BY part.
3. `README.md`, "License": does not list the symbols in `app/public/map/` and the map in `fixtures/map/`.
4. `app/public/map/LICENSE.txt` does not say that it is only for the symbols, and the build puts two MapLibre files (BSD-3-Clause) next to it. See [[shipped-license-notices-gap]].

**All four were fixed on 2027-01-01.** ESA's own text for maps is now in the line "Map:", with the year 2020, which Overture's attribution page gives for the land cover of Daylight that Protomaps uses. The symbols are those of tangrams/icons, and their license file is now `symbols-LICENSE.txt`. Sending the license with a map file waits for step 25 of the build plan.

**Why:** the reviewer has no network. The exact wording that ESA asks for, and the origin of the symbols, were not checked at the source.

**How to apply:** Do not report the accepted points again. Also check:
- Server opens to others: a map file is a part of an ODbL database, so its license must come with it.
- New tile sources (heights from Mapterhorn, satellite images): each needs its own license check and credit.
- Any new place that shows a map needs the same credit on the map itself.
- Any change to `BUILDS` or `SERVER` in `map.rs`: the terms of the new provider.

Related: [[app-downloads-decisions]], [[read-api-decisions]].
