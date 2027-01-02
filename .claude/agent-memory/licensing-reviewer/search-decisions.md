---
name: search-decisions
description: License judgments on the search (Phase 2d) - accepted points, 1 low finding, and what to check when results show photos, ticks or a stored index.
metadata:
  type: project
---

Reviewed 2027-01-02 on branch phase-2d-search-and-filters, steps 1 to 5 (documentation step not committed yet). No blocking problem.

Accepted:

- Entries of a search name no source, as in [[read-api-decisions]]. The page of the climb or area has the records. `other_name` is from a record too.
- Overlapping downloads are skipped by ID and not merged, so no provenance is mixed.
- One attribution below both blocks, because `ATTRIBUTION` and `LICENSE` are constants.
- "Has a topo" uses the photos of the reader, which needs `photo::read` to give a complete credit. The rows show no photo.
- The index of the server is made again after each row in `import_run`, which `import:commons` writes too. So a photo that is gone leaves the filter.
- `form_urlencoded` and `percent-encoding` (both MIT OR Apache-2.0) are now in `beta_pack_bg.wasm`. Their notices are a part of [[shipped-license-notices-gap]].

**Reported as low on 2027-01-02:** `search.html` shows the name of the limit ("In Kentucky") without `app-attribution` as long as nothing is asked.

**Why:** `.claude/rules/angular.md` asks for the attribution wherever OSM or OpenBeta data is shown. One name is no substantial part of a database, so the ODbL itself is not broken.

**How to apply:** Do not report the accepted points again. Check if the low finding was fixed. Also check:

- Photos or thumbnails in the results: each needs `PhotoCredit`, see [[commons-attribution-fields]].
- A stored index file, or one that the server sends: it needs the license and the attribution inside.
- OSM write-back must never take a value from a search entry, see [[openbeta-import-decisions]].
