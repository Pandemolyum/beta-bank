---
name: commons-attribution-fields
description: License judgments on Commons photos (Phase 1f import, API, viewer), the low findings of that review, and what to check for region packs, drawn lines and exports.
metadata:
  type: project
---

Reviewed 2026-12-27 on branch phase-1f-topo-viewer. No blocking problem. The gap reported on 2026-12-23 (only author and license name were typed) is closed: `Photo` has `license_url`, `Attribution` replaces `Artist`, emptiness is checked after converting to plain text, and API and app carry the whole credit.

Accepted, because the approved design (`docs/designs/phase-1f-topo-viewer.md`) decides it:

- The top-level license of an answer is ODbL and covers the lines. `photo.license` covers only the image.
- `commons_photo` has no `license` column. The license is in `metadata`, and the table comment says so. `photo_link` is ODbL by its comment, and has no sync time because it is calculated.
- A renamed file keeps the name that OSM uses. The link works through the redirect on Commons.
- A photo replaced between two imports has the old credit until the next import.
- A missing `LicenseUrl` gives a license without a link. The file page has the details (CC 4.0 section 3(a)(2) allows this).
- The author's own links are dropped from the credit, for the same reason.
- "May be resized" is always shown.
- The app loads images directly from Wikimedia. No copies.

**Reported as low on 2026-12-27:** `plain_text` joins names from separate blocks (`<li>`, `<div>`, `<p>`) and keeps text with `display: none`; `fixtures/expected/line-distances.json` has a real OSM line while its folder is described as MIT; the paths of `data-licensing.md` miss `html.rs` and the photo components of the app.

**Why:** CC BY and CC BY-SA need author, license link, source link and a note about changes. Text from Commons file pages, such as descriptions, is CC BY-SA 4.0 even if the photo is CC0, so it must not be imported without its own credit.

**How to apply:** Do not report the accepted points again. Check if the low findings were fixed. Also check:
- Step 11 (packs) and any copy of a photo: the pack must carry the whole credit, and a copy must follow deletions and new credits on Commons.
- Any export or screenshot that merges lines into the image: it mixes an ODbL layer with a photo under another license.
- When users draw lines: `replace_photo_links` deletes all rows of a region and makes them again from OSM only, so a user's line would vanish from `photo_link`.
- When OSM write-back arrives: the API sends parsed points, not the original tag text. Never write those back.

Related: [[read-api-decisions]], [[shipped-license-notices-gap]].
