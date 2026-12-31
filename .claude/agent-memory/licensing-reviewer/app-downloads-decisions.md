---
name: app-downloads-decisions
description: License judgments on downloads in the app (Phase 2b) - accepted points, low findings, and what to check when tiles, a search index or delta updates join a download.
metadata:
  type: project
---

Reviewed 2026-12-31 on branch phase-2b-downloads, before its documentation step (step 5). No blocking problem.

Accepted, because the approved design (`docs/designs/phase-2b-downloads.md`) decides it:

- A deleted or replaced photo, or an old credit, stays on the phone until the next update. The page shows the date.
- If a download is deleted while another one has an `info` file that can't be read, its images stay without their pack. Nothing can show them, because an image is reached only through the answer of a pack. A test expects this.
- The question before a download, the progress and the error texts have no attribution: they show no source data.
- One attribution covers all listed downloads, because `ATTRIBUTION` and `LICENSE` are constants of `beta-pack`.

**Reported as low on 2026-12-31:** the rule planned for `data-licensing.md` ("copies only together with the pack that has their credit") must name the exception above; the paths of that file do not match `download*.ts`, `downloads.*`, `pack-reader.ts` or `device-files.ts`; the design names a license only for the plugin and not for what it brings.

**Why:** a photo without its credit on the screen would break CC BY and CC BY-SA.

**How to apply:** Do not report the accepted points again. Check if the low findings were fixed. Also check:
- Map tiles in the folder of a download: their own attribution must be visible offline.
- Search over downloads: the page of results needs the attribution.
- Delta updates: a new credit must arrive even if the image stays the same.
- If `ATTRIBUTION` or the license ever differs between packs, the single attribution of a list is wrong.

Related: [[commons-attribution-fields]], [[app-screens-decisions]], [[shipped-license-notices-gap]].
