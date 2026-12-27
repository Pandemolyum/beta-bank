---
name: app-screens-decisions
description: License judgments on the area and climb screens and fixtures/api (Phase 1d), and what to check when user records or offline packs reach the screens.
metadata:
  type: project
---

Reviewed 2026-12-25 on branch phase-1d-area-and-climb-screens, before its documentation step. No blocking problem.

- Start (if it lists areas), area and climb pages show `app-attribution` from the answer itself. Loading, error and "No data yet" pages have none, on purpose: they show no source data.
- `app-sources` shows link, license and sync time for each record. Lists show no source per entry, because the page of the item has it (as in [[read-api-decisions]]).
- `fixtures/api/` is MIT and made up. It has ODbL and OSM attribution inside only because the server sends them. The names and IDs of USA, Kentucky and Red River Gorge are real OpenBeta data (CC0). `fixtures/README.md` says all this.
- `fixtures/osm/hazards.json` has no `user`, `uid` or `changeset`. Its tags contain links to theCrag, 8a.nu and horosvaz.cz. They are OSM tag values, not data taken from those sites.
- Pitch links: fixed. Seen on 2026-12-27 in `climb.html`: each pitch has its source link and sync time.

**Why:** the approved design (`docs/designs/phase-1d-area-and-climb-screens.md`) asks for sources per record.

**How to apply:** Do not report the accepted points again. Also check:
- Photos reached the pages in Phase 1f, with `PhotoCredit` next to each one, see [[commons-attribution-fields]]. A new place that shows a photo needs it too.
- When user or Commons records reach the pages: `source_url` is `null` and `SOURCES` in `labels.ts` has no label for them.
- When region packs replace the answers kept in memory: each pack needs the license, the attribution and the provenance of each record.
