---
name: app-screens-decisions
description: License judgments on the area and climb screens and fixtures/api (Phase 1d), the low finding about pitch links, and what to check when photos, user records or offline packs reach the screens.
metadata:
  type: project
---

Reviewed 2026-12-25 on branch phase-1d-area-and-climb-screens, before its documentation step. No blocking problem.

- Start (if it lists areas), area and climb pages show `app-attribution` from the answer itself. Loading, error and "No data yet" pages have none, on purpose: they show no source data.
- `app-sources` shows link, license and sync time for each record. Lists show no source per entry, because the page of the item has it (as in [[read-api-decisions]]).
- `fixtures/api/` is MIT and made up. It has ODbL and OSM attribution inside only because the server sends them. The names and IDs of USA, Kentucky and Red River Gorge are real OpenBeta data (CC0). `fixtures/README.md` says all this.
- `fixtures/osm/hazards.json` has no `user`, `uid` or `changeset`. Its tags contain links to theCrag, 8a.nu and horosvaz.cz. They are OSM tag values, not data taken from those sites.
- **Reported as low:** the climb page names only "OpenStreetMap" for pitches, and does not show the link and sync time of each pitch that the API sends.

**Why:** the approved design (`docs/designs/phase-1d-area-and-climb-screens.md`) asks for sources per record, and a pitch is not a record of its own there.

**How to apply:** Do not report the accepted points again. Check if the pitch links were added or declined. Also check:
- When photos reach the pages: the fixed attribution is not enough, see [[commons-attribution-fields]].
- When user or Commons records reach the pages: `source_url` is `null` and `SOURCES` in `labels.ts` has no label for them.
- When region packs replace the answers kept in memory: each pack needs the license, the attribution and the provenance of each record.
