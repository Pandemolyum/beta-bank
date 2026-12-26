# Phase 1f: Topo Viewer

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-26
*   **Last updated:** 2026-12-26

--------------------------------------------------------------------------------

## Overview

This design shows photos of the rock in the app, with the climbs drawn on them as lines. It covers step 10 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path), the topo viewer ([T1](../FEATURES.md#33-topos-and-drawing-on-the-phone)).

The page of a climb and the page of its crag get a preview of each photo. A tap opens the viewer: the photo fills the screen, two fingers zoom, and a tap on a line shows which climb it is, with a link to its page.

The lines are already in the database, because they are tags of the climbs in OpenStreetMap (OSM). The photos are on Wikimedia Commons. A new import reads their credits and image addresses, and the app loads the images directly from Commons.

Red River Gorge has no photo in OSM. So this phase also adds a **second region**, Falls of Lana in Vermont. To run it, from `app/`:

```sh
npm run db:start
npm run import:osm -- falls-of-lana
npm run import:openbeta -- falls-of-lana
npm run import:commons -- falls-of-lana
npm run server
```

**Words in this document:**

| Word | Meaning |
|---|---|
| Line | A climb drawn on a photo: the value of a tag such as `wikimedia_commons:path`. [Phase 0b](phase-0b-data-types-grades-topo.md#topo-lines) reads it. |
| File | A photo on Commons, by its name without `File:`, as `beta-core` writes it |
| Credit | Author, license with link, and a link to the page of the file. The [rule](../FEATURES.md#23-data-strategy) asks for all of them, and a note if the image was changed. |
| Marker | A letter at a point of a line, such as `B` for a bolt |
| Group, main object, tree | As in [Phase 1c](phase-1c-read-api.md#overview) |

Steps 1 to 6 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-26:**

*   **The test area is Falls of Lana, Vermont.** The database gets ready for two regions in this phase. The app then starts at "USA", with a choice of Kentucky and Vermont.
*   **The app loads the photos directly from Commons.** Step 11 decides again for region packs, which need copies.
*   **Topos appear on the page of the climb and on the page of its area.**
*   **If a photo is newer than the last edit of the climb in OSM, its line is shown with a warning.**

## The Problem

### What the sources have

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-26 with one [Overpass](https://overpass-api.de/) query for every object in the world with the tags `climbing` and `wikimedia_commons:path`, and the Commons API for a random sample of 400 of its photos.

| Lines in the world | |
|---|---|
| Climbs with a line | 7,308. North America has 12. |
| Lines, on photos | 7,890, on 2,005 photos |
| Unreadable lines, or lines without a photo | 0 |
| Points in a line | 4 in the median, at most 19. 23 lines have a single point. |
| Climbs on one photo | 3 in the median, 10 or fewer on 95% of the photos, at most 40 |
| Climbs that share an exact part of their line with another climb on the same photo | 1,750 (24%) |
| Markers | 4,822 bolts, 1,735 anchors, 45 unfinished, 31 slings, 16 pitons. No unknown letter. |

| Photos in the sample | |
|---|---|
| Format | 399 JPEG, 1 PNG |
| Width | 1,024 to 5,712 pixels, 3,216 in the median. 76 are narrower than 1,280. |
| License | 180 CC0, 122 CC BY-SA 4.0, 89 CC BY 4.0, 5 older CC BY or CC BY-SA, 4 none |
| Has the field `Attribution`, which replaces the author | 117 |
| HTML in the author and in `Attribution` | Only links, and `&amp;` inside their addresses |
| No credit at all | 4, all uploaded in the last 8 days. Commons then sends `extmetadata` as an empty **list** and not as an object. |
| Lines on a photo that is newer than the last edit of the climb | 0 of 1,616 |

**Falls of Lana** has the only crag in North America with several lines: "The North Overhangs", with 7 climbs, 11 lines and 4 photos. All four are CC BY-SA 4.0. OpenBeta has 8 climbs at Falls of Lana.

### What can go wrong

*   **A climber follows a line in the wrong place.** The photo was replaced, or the app mixes up two climbs that share a part of their line.
*   **A photo is shown without its credit.** That breaks its license.
*   **The author is HTML,** which could run code if it were inserted into a page.
*   **A photo can't be loaded,** because it was deleted or renamed on Commons, or because Commons refuses the size. It answers with HTTP 400 for a width that is not one of its [steps](https://www.mediawiki.org/wiki/Common_thumbnail_sizes).
*   **The import of one region damages the other.** Today, each import replaces the whole [area tree](phase-1c-read-api.md#the-table-tree_link). Two regions with data of the same time could also mark each other's objects as [gone](phase-1a-osm-import.md#when-an-object-is-gone).
*   **The lines hide the rock,** or are not visible on it.
*   **A wide photo is tiny on a phone.** "North Overhangs base" has 4,554 × 1,618 pixels, and is only 146 pixels high on a screen that is 412 pixels wide.

## Goals

1.  **Every climb with a readable line on a photo with a credit shows that photo,** with its own line highlighted. The page of an area shows the photos of the climbs that are directly in it.
2.  **From every line in the viewer, its climb can be opened.** If several lines are near the tap, the viewer offers all of them.
3.  **Every photo has its full credit wherever it is shown.** A photo without a complete credit is never shown.
4.  **No HTML of a source is inserted into a page.**
5.  **A line on a photo that is newer than the last edit of the climb has a warning,** in the preview and in the viewer.
6.  **The import of one region never changes the other one.** After both, all climbs of both regions can be reached from the start page.
7.  **If a photo can't be loaded, the page says so,** and the climbs on it can still be opened.
8.  **Everything in the viewer also works without gestures:** with buttons, with the keyboard, and with a screen reader. The [accessibility goals of Phase 1d](phase-1d-area-and-climb-screens.md#goals) apply too.

## Non-Goals

*   **Offline photos** and copies on our server ([step 11 and 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)).
*   **Drawing or changing lines,** a smooth curve in place of straight parts, numbers on the lines, and colors by grade ([steps 20 to 23](PLAN-OVERVIEW.md#phase-4-drawing-topos-on-the-phone-the-main-differentiator)).
*   **Photos without a line,** such as a photo of a whole crag. Many climbs and crags have one.
*   **Lines of single pitches** ([T9](../FEATURES.md#33-topos-and-drawing-on-the-phone)). A line is read only from the objects of the climb, and not from the pitches in its relation. Falls of Lana has none.
*   **A mark for climbs with a topo in lists,** and a filter for it ([B4](../FEATURES.md#31-browse-and-discover), step 14).
*   **A region without OpenBeta data.** It still has no tree.

## Technical Plan (Architecture)

```text
 Overpass --> import:osm ------> osm_object  (tags with the lines)
                   |                  |
                   +------------> photo_link (which climb is on which file)
                                      |
 Commons ---> import:commons <--------+ which files
    |              |
    |              +------------> commons_photo (credit, sizes, addresses)
    |                                 |
    |                            beta-server: /v1/routes, /v1/areas, /v1/photos
    |                                 |  credit, lines, image addresses
    |  images                         v
    +--------------------------> app: preview on two pages, and the viewer
```

### Two regions

*   **`osm_object` gets the column `region`,** the region whose import wrote the object last. An import looks for objects that are gone only among those of its own region. The [matching with OpenBeta](phase-1b-openbeta-import.md#which-climbs-are-the-same) also loads only objects of its region.
*   **`tree_link` gets the column `region`.** An import replaces only the links of its region.
*   **The links of the areas above a region belong to no region:** their `region` is empty. USA is above both. Every import adds those that are missing and deletes none, so "USA" is there once.
*   **A migration fills both columns for Red River Gorge.** Nothing has to be imported again.

The box of the new region is 43.89 to 43.92 north and 73.09 to 73.04 west. Its OpenBeta area is ["Lake Dunmore/Falls of Lana"](https://openbeta.io/area/db550d35-0ffd-5fd4-8b27-a8e0907e8d79), below USA, Vermont and "2. Central Vermont". The [checks that the build plan asks for](PLAN-OVERVIEW.md#phase-1-read-only-data-path) before a second region are in [What we have already tried](#what-we-have-already-tried).

### Which photos a climb has

*   A climb is on a photo if one of its current OSM records has a readable line and the tag with the file. The import of OSM stores this in the table `photo_link`, because the name of a file has [several forms](../../crates/beta-core/src/photo.rs) that SQL can't compare.
*   **The order of the photos** is that of the numbers in the tags: `wikimedia_commons:path` first, then `:2:path`, up to `:10:path`. As text, `:2` would come before the first one.
*   **The page of an area** has the photos of the climbs that are directly in it, each once, in the order of its lists.

### The import of photos

`npm run import:commons -- <region>` asks the [Commons API](https://commons.wikimedia.org/w/api.php) about each file in `photo_link` that belongs to the region.

*   **50 files with each request, and one request for each of three widths:** 960, 1920 and 3840. The API answers with one address for each request. We never build an address ourselves, because their form changes: today, images come from two hosts.
*   **If the original is narrower than a width,** the API gives the address of the original. Each address is stored once, with its real width.
*   **Renamed files are followed.** The table keeps the name that OSM uses, and the real name for the link to Commons.
*   **What is stored:** the five fields for the credit, unchanged, and the size, the time of the upload, the format and the addresses. Every address must start with `https://` and have a host that ends with `.wikimedia.org`. Otherwise the import fails.
*   **A file that is gone** is marked with `missing_since` and not deleted, as in the other tables. It comes back if a later answer has it.
*   **The report** counts the files, and lists those that are gone, that have no complete credit, or that have a format we can't show. We show JPEG, PNG and WebP.
*   Without a line in the region, the import says so and sends no request.

**Run it after each import of OSM.** It is a separate command, because a failure of Commons must not stop the import of climbs. A photo that Commons does not know completely yet, such as a new upload, appears after the next import.

### The credit

The rule is in `beta-core`:

| Part | From |
|---|---|
| Author | `Attribution` if it has text, otherwise `Artist`, as plain text |
| License | `LicenseShortName`, with a link to `LicenseUrl` if that is a web address |
| Page of the file | The real name on Commons |

**Plain text** means: tags are left out, the [five basic entities](https://html.spec.whatwg.org/multipage/named-characters.html), `&nbsp;` and numeric ones are decoded, other entities stay as they are, and repeated spaces become one. The content of `<style>` and `<script>` is left out. If no text for the author or the license is left, the photo is rejected.

The app shows it as one sentence, with three links:

> Photo: Adamfranco, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0), [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:North_Overhangs_base.jpg). Shown in a smaller size, with lines from OpenStreetMap.

The lines are drawn as a separate layer over the image and are never merged into one file. They stay under the ODbL, and the photo under its own license.

### When a line may be in the wrong place

A line can't say [which version of the photo](../../.claude/rules/topo-path-format.md) it was drawn on. But OSM knows when the climb was last edited, and Commons when the current version was uploaded. **If the upload is later, the line gets a warning:** "This photo is newer than the last edit of the climb. The line may be in the wrong place."

This rule misses a replaced photo if someone edited the climb later for another reason. In the sample of 1,616 lines, it gives no warning at all, so there is no flood of false ones.

### The previews

On both pages, a section "Photos" comes after the warnings, or on the area page after the line about converted grades. Each photo has:

*   the image with a width of 960 pixels, over the full width of the page, with all its lines. On the page of a climb, its own line is highlighted.
*   the credit, and the warning if a line needs one. On the page of a climb, only its own line counts.

The image is a link to the viewer. The space for it is reserved, so nothing moves when it arrives, and it is loaded only when it comes [near the screen](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/img#loading).

### The viewer

The address is `/photo?file=<name>&climb=<id>`. The name is not a part of the path, because web servers take a path that ends in `.jpg` for a file.

```text
+--------------------------------+
| [Close]              [-]  [+]  |
|                                |
|     photo with all lines       |   two fingers: zoom
|     one is highlighted         |   one finger:  move
|                                |   tap:         choose a line
+--------------------------------+
| The Box               5.9    > |   the climbs near the tap,
| The Box (Left)        5.9+   > |   each opens its page
| [All 7 climbs on this photo]   |
| Markers: S sling. Not confirmed|
| Photo: Adamfranco, CC BY-SA …  |
+--------------------------------+
```

*   **A tap chooses, and does not open.** It highlights the nearest line and shows its climb below the photo. [T1](../FEATURES.md#33-topos-and-drawing-on-the-phone) says "tap a line to open the route". With 24% of the climbs sharing a part of their line, opening one at once would often open the wrong one.
*   **Which climbs are offered:** all with a line at most 24 pixels from the tap, but only if they are at most 8 pixels farther than the nearest one. All of them are highlighted. A tap next to all lines removes the choice.
*   **Without a choice,** the list has all climbs of the photo. If the viewer was opened from a climb, that one is chosen.
*   **Each row** has the name, the grade in the [chosen system](phase-1e-grade-system-and-units.md#which-grade-is-shown), and the same marks for hazards, danger and closure as in the lists of areas. A button in each row highlights the line, so the photo can also be used without tapping a line.
*   **Zoom** goes from the whole photo to 8 times that size, around the fingers. Moving stops at the edge of the photo. The buttons `+` and `−` zoom by 1.5 around the centre, and the arrow keys move.
*   **The image** starts with the 960 pixels of the preview, which the browser already has, and loads 1920 at once. When zoomed to more than 2, it loads 3840. The old image stays until the new one is there.
*   **Lines** have the same width at each zoom. Each has a dark edge, so that it is visible on light and dark rock. A highlighted one is yellow and twice as wide, the others are white. Dotted parts are dotted.
*   **Markers** are small circles with their letter. Below the photo, the page explains those that are on it: B bolt, A anchor, P piton, S sling, U unfinished. "Not confirmed" is next to them, because of the [trust rule](../FEATURES.md#5-core-data-model-sketch) for anchors. A marker that we don't know is a circle without a letter. A line with a single point is a larger circle.
*   **Close and the back button** go back to the page before. If there is none, Close opens the start page.

**Hit-testing is in `beta-core`,** as the [rule for topos](../../.claude/rules/topo-path-format.md) asks: a function gives the distance from a point to a line. Which finger moved how far is part of the UI and is in the app.

**If `beta-core` is not loaded,** the lines are still visible, because the server sends their points. A tap on them does nothing, and the list below still works.

### What we have already tried

On 2026-12-26:

| What | Result |
|---|---|
| All lines of the world and 400 photos | The numbers [above](#what-the-sources-have) |
| The 11 real lines over their 4 photos, in Chromium | They follow the rock. White edges make them visible on dark and light parts. |
| Widths 330, 500, 960, 1280, 1920 and 3840 for "North Overhangs base" | HTTP 200, with 23, 52, 189, 342, 782 and 2,775 KB. 1000 gives HTTP 400. |
| An original that is narrower than the width | The API gives the address of the original |
| Headers of the images | `Access-Control-Allow-Origin: *`, and cookies. Loaded with `crossorigin="anonymous"`, no cookies are sent or stored. |
| Zooming with two fingers with pointer events and CSS, without a library, in Chromium 161 | Fingers from 40 to 200 pixels apart give exactly 5 times, around their centre. The line keeps its 3 pixels. |
| Both imports for Falls of Lana, with the code of today, in a separate database | OSM: 70 objects, 31 climbs, 4 crags. OpenBeta: 4 areas, 8 climbs. Nothing unreadable. |
| The distances for joining and matching there | No area was joined by its distance, so the 300 m were not needed. One climb is in both sources: "The Box", 150 m apart, inside the 1,000 m. |
| The tree there | 11 areas and 38 climbs. "The North Overhangs" is inside the OpenBeta crag "Box, The" and has all 7 climbs with lines. Three crags and one point without a name are not placed. |
| The two [migrations](#the-tables) on a copy of the real database | They run. 1,804 objects and 3,620 links belong to Red River Gorge, and only the links of USA and Kentucky to no region. |

**Not tried:** how smooth zooming is on the phone with an image 3,840 pixels wide, zooming in Chromium 119, and loading images from Commons inside the Android app.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | Plain text, credit, the rule for newer photos, and distances, natively. Distances also as WASM. |
| Database | Two regions, `photo_link`, storing photos, and the answers of the server |
| Angular | Previews, the viewer, and the calculations for zooming |
| Browser (Playwright) | Taps, two fingers, the keyboard and a photo that fails, with a made-up image. No test loads a real photo. |
| Phone | By hand: real photos and real fingers |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A line is in the wrong place on a replaced photo | The upload is newer than the last edit | A warning. It misses the case with a later edit. Accepted, decided by the author. |
| A mapper drew the line wrongly | Not detected | The link to the source on the page of the climb. Corrections are [C2](../FEATURES.md#35-community-and-contribution). |
| A photo is changed or deleted on Commons between two imports | The image can't be loaded, or not detected | The page says so, and the climbs can still be opened. Commons does [not recommend](https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia) direct use for this reason. Accepted until step 11. |
| Commons removes a width or changes its addresses | The image can't be loaded | Import again. The widths are one constant. |
| Wikimedia sees the IP address of each climber | Known | Accepted by the author. The app sends no cookies and no address of the page. The privacy policy of the first release must say it: a [note](#notes-for-later-steps). |
| Zooming is slow on a phone with a large image | Measured on the phone | If it is not smooth, 1920 becomes the largest size |
| The largest image has 2.8 MB, on mobile data | Known | It is loaded only when zoomed to more than 2 |
| The HTML of an author has a form that we did not see | The report lists photos without a credit | The app shows text and never HTML, so the worst case is a strange text |
| The 300 m and 1,000 m for joining do not fit Vermont | The report of the imports | [Tried](#what-we-have-already-tried) |

## Alternatives Considered

### Alternative A: Our server keeps copies of the photos

*   **Pros**: Photos can't vanish, and Wikimedia does not see the climbers. Region packs need copies anyway.
*   **Cons**: Storage, backups and resizing, before step 11 decides on sizes and the format.
*   **Reason for Rejection**: Decided by the author. The app only knows addresses from the server, so changing them later does not change the app.

### Alternative B: The app builds the image address from the name of the file

[`Special:FilePath`](https://commons.wikimedia.org/wiki/Special:FilePath) leads to an image by its name.

*   **Pros**: No addresses in the database.
*   **Cons**: One more request for each image, and it does not say how large the original is.
*   **Reason for Rejection**: The credit must be imported anyway, and the addresses come with it.

### Alternative C: Search the tags when a page is opened

*   **Pros**: No table `photo_link`.
*   **Cons**: The same file can be written with spaces or `_`, and with a small first letter. SQL would need its own version of a rule of `beta-core`.
*   **Reason for Rejection**: Two versions of a rule can differ. The import already reads every line.

### Alternative D: A library for zooming, or the zoom of the browser

*   **Pros**: Less code.
*   **Cons**: A library is one more dependency for about 60 lines of code. The zoom of the browser also enlarges the buttons and the list.
*   **Reason for Rejection**: The [trial](#what-we-have-already-tried) works without one, and drawing on the photo (step 20) needs control over each finger.

### Alternative E: A canvas in place of SVG

*   **Pros**: Fast with thousands of shapes.
*   **Cons**: Invisible to screen readers and to tests, and blurred unless it is drawn again for each zoom.
*   **Reason for Rejection**: A photo has at most 40 lines.

### Alternative F: Red River Gorge with our own photos

*   **Pros**: No second region.
*   **Cons**: Photos and lines must be published first.
*   **Reason for Rejection**: Decided by the author. A second region is needed sooner or later.

## Detailed Implementation Plan

### Order of work

1.  **Two regions** (files 1 to 8). `check:rust` and `test:db` pass. Both regions are imported, and the app shows both.
2.  **Rules in `beta-core`** (files 9 to 16). `check:rust`, `coverage:rust`, `wasm`, `test:wasm` and `lint` pass.
3.  **The import of photos** (files 17 to 26). `check:rust` and `test:db` pass.
4.  **The server sends photos** (files 27 to 34). `check:rust` and `test:db` pass, and `npm test` with the new files in `fixtures/api/`.
5.  **Previews and viewer** (files 35 to 47). `lint`, `test`, `build` and `test:e2e` pass, also `test:e2e` on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
6.  **Phone and documentation** (files 48 to 57): the [Verification Plan](#verification-plan).

Commit after each step. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them. No step adds a dependency.

### Target Files to Create/Modify

#### Step 1: Two regions

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-ingest/migrations/0005_regions.sql` | Create | [The two columns](#the-tables) |
| 2 | `crates/beta-ingest/src/region.rs` | Modify | The region `falls-of-lana`. A test that no two boxes overlap. |
| 3 | `crates/beta-ingest/src/store.rs` | Modify | [Writes and uses `osm_object.region`](#importing-one-of-two-regions) |
| 4 | `crates/beta-ingest/src/link.rs` | Modify | `load_osm` asks for the region |
| 5 | `crates/beta-ingest/src/tree_store.rs` | Modify | [Replaces only the links of its region](#importing-one-of-two-regions) |
| 6 | `crates/beta-ingest/tests/regions.rs` | Create | The [cases for two regions](#test-cases) |
| 7 | `crates/beta-ingest/tests/common/mod.rs`, `import.rs`, `link.rs`, `load.rs`, `openbeta.rs`, `tree.rs` | Modify | The new columns, where a test writes a table itself |
| 8 | `crates/beta-server/tests/api.rs` | Modify | The same |

#### Step 2: Rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 9 | `crates/beta-core/src/html.rs`, `lib.rs` | Create, modify | [`plain_text`](#rules-in-beta-core), with unit tests |
| 10 | `crates/beta-core/src/photo.rs` | Modify | [`Photo` with a complete credit, `is_newer_than`](#rules-in-beta-core) |
| 11 | `crates/beta-core/src/topo.rs` | Modify | [`distance`](#rules-in-beta-core), with unit tests |
| 12 | `crates/beta-core/src/osm.rs`, `route.rs` | Modify | Topo lines in the order of their numbers. `Route::photos`. |
| 13 | `crates/beta-core/src/boundary.rs` | Modify | The export `lineDistance` |
| 14 | `crates/beta-core/tests/real_records.rs`, `random_text.rs` | Modify | The author is plain text. Random texts for `plain_text` and random numbers for `distance` never crash. |
| 15 | `fixtures/expected/line-distances.json`, `crates/beta-core/tests/expected.rs`, `app/wasm-tests/expected.test.mjs` | Create, modify | The same distances natively and as WASM |
| 16 | `app/package.json` | Modify | The command `import:commons`. The coverage rule stays: it already counts new files such as `html.rs`. |

#### Step 3: The import of photos

| # | File | Action | What |
|---|---|---|---|
| 17 | `crates/beta-ingest/migrations/0006_photos.sql` | Create | [`photo_link` and `commons_photo`](#the-tables) |
| 18 | `crates/beta-ingest/src/store.rs` | Modify | Replaces the `photo_link` rows of its region, after the IDs are known |
| 19 | `crates/beta-ingest/src/http.rs` | Modify | A body with several form fields, and the [User-Agent](#open-questions) |
| 20 | `crates/beta-ingest/src/commons.rs` | Create | [The requests, and reading the answers](#asking-commons) |
| 21 | `crates/beta-ingest/src/commons_store.rs` | Create | Writes `commons_photo` and the `import_run` |
| 22 | `crates/beta-ingest/src/report.rs` | Modify | The report of the photos |
| 23 | `crates/beta-ingest/src/main.rs`, `lib.rs` | Modify | The command `commons`, also with `--file` |
| 24 | `fixtures/commons/falls-of-lana.json`, `fixtures/osm/falls-of-lana.json` | Create | [Real records](#test-data) |
| 25 | `fixtures/README.md` | Modify | Describes them, with the credit of each photo |
| 26 | `crates/beta-ingest/tests/commons.rs` | Create | The [cases for photos](#test-cases) |

#### Step 4: The server sends photos

| # | File | Action | What |
|---|---|---|---|
| 27 | `crates/beta-db/src/load.rs` | Modify | `Loaded` gets `edited_at`, by source |
| 28 | `crates/beta-db/src/photo.rs`, `lib.rs` | Create, modify | [Loads photos and the climbs on them](#loading-photos) |
| 29 | `crates/beta-server/src/json.rs` | Modify | [`PhotoJson`](#the-json-format). The comment that topo lines are not sent goes away. |
| 30 | `crates/beta-server/src/credit.rs` | Modify | The address of a file page |
| 31 | `crates/beta-server/src/lib.rs` | Modify | `photos` for climbs and areas, and `/v1/photos/{file}` |
| 32 | `crates/beta-ingest/tests/load.rs` | Modify | Loading photos |
| 33 | `crates/beta-server/tests/api.rs` | Modify | The [cases for the server](#test-cases) |
| 34 | `fixtures/api/*.json`, `fixtures/api/photo.json` | Modify, create | "Long" and "Made-up Wall" get two made-up photos |

#### Step 5: Previews and viewer

| # | File | Action | What |
|---|---|---|---|
| 35 | `app/src/app/core/api-types.ts` | Modify | The new types |
| 36 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | `photo(file)` |
| 37 | `app/src/app/core/beta-core.ts`, `beta-core.spec.ts` | Modify | `lineDistance`. `null` if it is not loaded. |
| 38 | `app/src/app/shared/photo-lines.ts`, `photo-lines.spec.ts` | Create | [The lines and markers of a photo](#the-app), as SVG |
| 39 | `app/src/app/shared/photo-credit.ts`, `photo-credit.spec.ts` | Create | The credit |
| 40 | `app/src/app/shared/photo-preview.ts`, `photo-preview.spec.ts` | Create | Image, lines, warning and credit |
| 41 | `app/src/app/shared/climb-row.ts`, `climb-row.spec.ts` | Create | A climb in a list. Moves out of `area.html`, because the viewer needs the same row. |
| 42 | `app/src/app/pages/climb.ts`, `climb.html`, `climb.spec.ts`, `area.ts`, `area.html`, `area.scss`, `area.spec.ts` | Modify | The section "Photos" |
| 43 | `app/src/app/pages/view.ts`, `view.spec.ts` | Create | [The calculations for zooming and moving](#the-app), without Angular |
| 44 | `app/src/app/pages/photo.ts`, `photo.html`, `photo.scss`, `photo.spec.ts` | Create | The viewer, with the class `PhotoPage` |
| 45 | `app/src/app/app.routes.ts`, `app/src/styles.scss`, `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | The address `/photo`, the colors of lines, and the names of the markers |
| 46 | `app/e2e/server.ts` | Modify | Answers requests to `*.wikimedia.org` with a made-up image, and never lets one through |
| 47 | `app/e2e/photo.spec.ts` | Create | The [cases for the browser](#test-cases) |

#### Step 6: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 48 | [`README.md`](../../README.md) | Modify | The second region, `import:commons`, and photos in the Android check |
| 49 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, and the new command |
| 50 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3](../FEATURES.md#3-features): T1 works, and a tap chooses a line first. [§5](../FEATURES.md#5-core-data-model-sketch): the fields of `Photo`, the tables, the columns, and the decisions of this phase. [§6](../FEATURES.md#6-open-questions), question 5: the second test area. |
| 51 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 10 with a link, the box about a second region, and the [notes for later steps](#notes-for-later-steps) |
| 52 | [`phase-1a-osm-import.md`](phase-1a-osm-import.md#when-an-object-is-gone), [`phase-1c-read-api.md`](phase-1c-read-api.md#the-table-tree_link) | Modify | Links to this design at the parts about one region |
| 53 | [`phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md) | Modify | `Photo.author` is plain text, with a link |
| 54 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | [What the sources have](#what-the-sources-have), and the measurements on the phone |
| 55 | `.claude/rules/angular.md`, `.claude/rules/data-licensing.md` | Modify | The API sends the author as plain text, and only `beta-core` reads the HTML. Requests to Commons are only for images. |
| 56 | `.claude/rules/topo-path-format.md` | Modify | The rule for newer photos, and `distance` |
| 57 | [`.claude/agents/licensing-reviewer.md`](../../.claude/agents/licensing-reviewer.md) | Modify | Its check of attribution also covers the parts of a [photo credit](#the-credit) |

### Component details

#### The tables

```sql
-- 0005_regions.sql
ALTER TABLE osm_object ADD COLUMN region text;
UPDATE osm_object SET region = 'red-river-gorge';
ALTER TABLE osm_object ALTER COLUMN region SET NOT NULL;
CREATE INDEX osm_object_region ON osm_object (region);

-- Empty for the areas above a region, because several regions can share them.
ALTER TABLE tree_link ADD COLUMN region text;
UPDATE tree_link t SET region = 'red-river-gorge' WHERE NOT EXISTS (
    SELECT FROM source_link l
    JOIN openbeta_object o ON l.source = 'openbeta/' || o.kind || '/' || o.uuid
    WHERE l.id = t.child AND l.is_main AND o.kind = 'area' AND o.region IS NULL
);
CREATE INDEX tree_link_region ON tree_link (region);

-- 0006_photos.sql
CREATE TABLE photo_link (
    -- As beta-core writes it, without "File:".
    file   text NOT NULL,
    climb  uuid NOT NULL REFERENCES climbing_id,
    region text NOT NULL,
    PRIMARY KEY (file, climb)
);
CREATE INDEX photo_link_region ON photo_link (region);

CREATE TABLE commons_photo (
    -- The name that OSM uses.
    file          text PRIMARY KEY,
    -- The name on Commons, which differs if the file was renamed.
    title         text NOT NULL,
    uploaded_at   timestamptz NOT NULL,
    width         integer NOT NULL,
    height        integer NOT NULL,
    mime          text NOT NULL,
    -- [{ "width": 960, "height": 341, "url": "https://…" }], from small to large.
    images        jsonb NOT NULL,
    -- The fields for the credit, unchanged. They contain HTML.
    metadata      jsonb NOT NULL,
    synced_at     timestamptz NOT NULL,
    missing_since timestamptz
);

ALTER TABLE import_run DROP CONSTRAINT import_run_source_check;
ALTER TABLE import_run ADD CONSTRAINT import_run_source_check
    CHECK (source IN ('osm', 'openbeta', 'commons'));

COMMENT ON TABLE photo_link IS
    'Calculated from © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
COMMENT ON TABLE commons_photo IS
    'From Wikimedia Commons. Each photo has its own author and license, in the column metadata.';
```

#### Importing one of two regions

*   **`find_gone`:** the first condition becomes `region = $5 AND place && box`, and the second one `region = $5 AND synced_at = …`. In one import, both now see only objects of the region.
*   **`write_objects`** also sets `region`, for a new object and for a changed one.
*   **`load_links`** stays: it selects by the box and by the objects of the answer. The boxes don't overlap.
*   **`tree_store::write`** gets the region. A link has an empty region if its child is one of the areas above the region, and otherwise the name of the region.

    ```sql
    DELETE FROM tree_link WHERE region = $1;
    INSERT INTO tree_link (child, parent, wall_order, is_placed, region) …
    ON CONFLICT (child, parent) DO NOTHING;
    ```

    Only the links with an empty region may already be there. If the number of new rows is smaller than the number of links with a region, the import fails.

#### Rules in `beta-core`

```rust
// html.rs
/// The visible text of a short piece of HTML, such as an author on Commons.
pub fn plain_text(html: &str) -> String

// photo.rs
pub struct Photo {
    /// `version` is the time of the upload, and `original` has the HTML.
    pub info: SourceInfo,
    /// Plain text, never empty.
    pub author: String,
    /// `None` if there is none, or if it does not start with `https://` or `http://`.
    pub license_url: Option<String>,
    pub width: u32,
    pub height: u32,
}

impl Photo {
    /// The current version was uploaded after `edited_at`, so a line of that time may be
    /// in the wrong place. Both times are UTC, such as `2025-07-07T16:59:03Z`.
    pub fn is_newer_than(&self, edited_at: &str) -> bool
}

// topo.rs
/// The distance from a position to a line, in pixels of an image with this size.
/// `points` and the position are from 0 to 1. `None` without a point, or if a number
/// is not finite.
pub fn distance(points: &[(f64, f64)], at: (f64, f64), size: (f64, f64)) -> Option<f64>

// route.rs
impl Route {
    /// The files with a readable line, each once, in the order of the records and of the
    /// numbers in their tags.
    pub fn photos(&self) -> Vec<&str>
}
```

*   `info.license` is plain text too, although it had no HTML in the sample.
*   `is_newer_than` compares the texts, because both have the same form. Another form gives `true`: the warning is the safe side.
*   The export is `lineDistance(points: Float64Array, x, y, width, height): number | undefined`, with x and y of each point one after the other. An odd number of values gives `undefined`.

#### Asking Commons

```text
POST https://commons.wikimedia.org/w/api.php
action=query  format=json  formatversion=2  redirects=1
prop=imageinfo  iiprop=timestamp|size|mime|url|extmetadata  iiurlwidth=960
iiextmetadatafilter=Artist|Attribution|LicenseShortName|LicenseUrl|AttributionRequired
titles=File:…|File:…
```

*   One request after the other. All go through [`http::fetch`](../../crates/beta-ingest/src/http.rs), which tries again after a temporary error.
*   **From the answer back to the file:** `normalized` and then `redirects` say how a title was changed.
*   `extmetadata` can be an empty list, which counts as no fields. Each field is an object with `value`, which can be a text or a number.
*   `missing: true` marks a file as gone. A file without `imageinfo` counts as gone too.
*   An answer with `error`, or without one of the files that were asked for, stops the import. The database is then unchanged.
*   All answers are saved in one file, `target/commons/<region>-<seconds since 1970>.json`, with the time of the request, as for [OpenBeta](phase-1b-openbeta-import.md). `--file` imports it again.
*   `images` has the address and the size of each width: `thumburl`, `thumbwidth` and `thumbheight`. If the original is not wider than the requested width, it is the original with its own size.

#### Loading photos

```rust
pub struct LoadedPhoto {
    pub photo: Photo,
    /// The name on Commons.
    pub title: String,
    pub images: Vec<Image>,
}

/// By file. Leaves out photos that are gone, have no complete credit, or have a format that
/// browsers can't show.
pub async fn photos(db: &mut PgConnection, files: &[String]) -> Result<BTreeMap<String, LoadedPhoto>, Error>;

/// The climbs with a line on each file.
pub async fn climbs_on(db: &mut PgConnection, files: &[String]) -> Result<BTreeMap<String, Vec<Uuid>>, Error>;
```

For a page, the server loads the climb or the climbs of the area, takes their files, loads the photos and `climbs_on`, and then all these climbs with one call. The number of queries does not depend on the number of photos.

#### The JSON format

`route` and `area` get the field `photos`, a list of the format below. `/v1/photos/{file}` answers with `{ "photo": … }`. If the file is unknown, or its photo can't be shown, the answer is 404.

```json
{
  "file": "North Overhangs base.jpg",
  "source": "commons/North Overhangs base.jpg",
  "source_url": "https://commons.wikimedia.org/wiki/File:North_Overhangs_base.jpg",
  "author": "Adamfranco",
  "license": "CC BY-SA 4.0",
  "license_url": "https://creativecommons.org/licenses/by-sa/4.0",
  "uploaded_at": "2025-07-07T16:59:03Z",
  "synced_at": "2026-12-26T12:00:00Z",
  "width": 4554,
  "height": 1618,
  "images": [{ "width": 960, "height": 341, "url": "https://thumb.wikimedia.org/…" }],
  "lines": [
    {
      "climb": { "id": "…", "name": "The Box", "grade": {}, "has_other_grades": false, "safety": null,
                 "may_be_closed": false, "has_hazards": false },
      "source": "osm/way/1076870451",
      "is_older_than_photo": false,
      "points": [{ "x": 0.411, "y": 0.664, "marker": null, "is_dotted_after": false }]
    }
  ]
}
```

*   `grade` has the same format as in the lists of areas.
*   `marker` is a fixed text: `bolt`, `anchor`, `piton`, `sling`, `unfinished` or `other`.
*   `lines` are in the order of their first point from left to right.
*   The license of the whole answer stays ODbL. It covers the lines and not the image: the photo names its own license.
*   In the address, a file name is percent-encoded.

#### The app

```ts
// pages/view.ts: the image is at (x, y) and `scale` times as large as when it fits.
export interface View { readonly scale: number; readonly x: number; readonly y: number }
export function move(view: View, before: readonly Point[], after: readonly Point[], stage: Size, image: Size): View;
export function zoom(view: View, factor: number, at: Point, stage: Size, image: Size): View;
export function toPhoto(view: View, at: Point, image: Size): Point; // from 0 to 1
```

*   **`PhotoLines`** has a `viewBox` of the size of the photo. Lines have `vector-effect: non-scaling-stroke`, and the viewer sets a CSS variable with the scale, by which widths and circles are divided. It has `aria-hidden`, because the list says the same in words.
*   **`img`** has `crossorigin="anonymous"`, `referrerpolicy="no-referrer"`, `width`, `height` and the text "Photo with 7 climbs". If it fails: "This photo could not be loaded."
*   **The stage** has `touch-action: none` and pointer events with `setPointerCapture`. A tap is one finger that moved at most 8 pixels.
*   **The distance** in pixels of the screen comes from `lineDistance` with the size of the image on the screen at the current zoom.
*   **The viewer covers the whole window,** also the top bar and the footer. It moves the focus to its heading as the [other pages](phase-1d-area-and-climb-screens.md#shared-components) do. The heading is the name of the file, only for screen readers.
*   **The list below the photo** has at most 40% of the height and scrolls. The credit is always below it and never scrolls away.
*   **Choosing** changes `climb` in the address without a new entry in the history, so that going back from a climb shows the same choice.
*   Texts are in `labels.ts`, as for the other pages.

### Test data

| File | Content |
|---|---|
| `fixtures/osm/falls-of-lana.json` | The 7 climbs and the crag "The North Overhangs", fetched by ID as [`fixtures/README.md`](../../fixtures/README.md) describes |
| `fixtures/commons/falls-of-lana.json` | The answers for the 4 photos in three widths, one renamed file, one unknown file, and one photo with an empty list as `extmetadata`, which is made up from a real one |
| `fixtures/api/` | Two made-up photos with the author "Nobody & Sons" and addresses at `thumb.wikimedia.org` that don't exist. The first has the lines of two climbs that share a part, a dotted part and each marker. The second is newer than the last edit of its climb. |

No photo is committed. The browser tests answer with a made-up image.

### Test cases

**Rules** (step 2):

| Case | Expected |
|---|---|
| The four real forms of an author, from the sample | `Jvaclavik`, `OpenStreetMap user Blowfish84`, `Boolder Team`, `Supernova-implicate-awoke` |
| `A &amp; B`, `&#39;`, `&#x27;`, `&nbsp;`, `&unknown;`, `a < b`, an open tag at the end | Decoded; `&unknown;` stays; text without a tag stays; no crash |
| `<style>…</style>x`, `<script>…</script>x`, `<br>` between two words | `x`, `x`, a space |
| `Attribution` with text; empty; only tags | Used; `Artist` is used; `Artist` is used |
| No author; no license; `javascript:` as `LicenseUrl` | Rejected; rejected; no link |
| Photo newer, older, and as old as the last edit | `true`, `false`, `false` |
| Distance to a line: next to it, beyond its end, on it, with a wide image | In `line-distances.json`. The size of the image counts, not the numbers from 0 to 1. |
| Distance to one point; no points; not a number | The distance; `None`; `None` |
| Tags `wikimedia_commons:10:path`, `:2:path` and `:path` | Order: without a number, 2, 10 |

**Two regions** (step 1):

| Case | Expected |
|---|---|
| Import A, B, and A again without changes | The rows of `tree_link` and `osm_object` for B did not change |
| Both have data of the same time, and B is imported with a missing object | Only the object of B is gone |
| Areas above both | One row for USA, and each region has its own way down to it |
| Import B when A has no tree | Only B has a tree |
| The migration, with rows from before | The links of USA and Kentucky have no region, all others `red-river-gorge` |

**Photos** (steps 3 and 4):

| Case | Expected |
|---|---|
| The OSM records of Falls of Lana | 11 rows in `photo_link`, for 4 files |
| A climb loses its line in the next import | Its row is gone |
| The answer for the 4 photos | Stored, with their sizes. No address twice. |
| A renamed file; an unknown one; an empty list as `extmetadata` | Real name in `title`; `missing_since`; stored, in the report, and not sent by the server |
| An address on another host; an answer with `error`; a file is missing from the answer | The import fails, and the database is unchanged |
| A photo that was gone is there again | `missing_since` is empty |
| The API for a climb with two photos, for its area, and for the photo | As the files in `fixtures/api/` |
| `/v1/photos/` with an unknown file, one that is gone, and one without a credit | 404 |
| A climb whose OSM objects are all gone | Its line is not sent on the pages of other climbs |

**App** (step 5):

| Case | Expected |
|---|---|
| Climb page with photos; without | "Photos" with the own line highlighted; no section |
| Photo newer than the climb | The warning, in the preview of this climb and in the viewer |
| Credit | Three links. `Nobody & Sons` as text. |
| `view.ts`: two fingers, one finger, the limits 1 and 8, and the edges | The centre between the fingers stays on the same place of the photo. No empty space next to a photo that is larger than the stage. |

**Browser** (`photo.spec.ts`):

| Case | Expected |
|---|---|
| From "Long" to the viewer, and back | Its line is highlighted. Back shows the page of the climb. |
| A tap on a part with one line; on a shared part; next to all lines | One climb; both climbs; all climbs |
| Two fingers apart, then a tap on the same place of the photo | The same climb |
| A drag that starts on a line | Moves the photo and chooses nothing |
| Zoom to more than 2 | A request for the image with 3,840 pixels |
| With the keyboard only | Close, zoom, each climb, and moving with the arrow keys |
| Images fail | The message, and the climbs can be opened |
| Without `beta-core` | Lines are visible, and the list works |
| A window of 320 × 568 pixels, with 7 climbs | The credit is visible, and nothing is cut off. Everything to tap is at least 44 pixels high. |
| All requests of all tests | None reaches Wikimedia |

### Verification Plan

Start with the database of [Phase 1e](phase-1e-grade-system-and-units.md#verification-plan), without deleting it.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI. The build gives no warning about its size. |
| Size of the `.wasm` file | At most 5 KB larger than 68,166 bytes |
| `test:e2e` on Chromium 119 | Passes |
| The migration | Red River Gorge has the same areas and climbs in the API as before, with the same IDs |
| `import:osm` and `import:openbeta` for Falls of Lana | 31 climbs and 4 crags from OSM, 4 areas and 8 climbs from OpenBeta, 1 match. The tree has 11 areas and 38 climbs, of which 3 and 1 are not placed. |
| `import:commons -- falls-of-lana` | 4 files in 3 requests. All have a credit. |
| `import:commons -- red-river-gorge` | Says that no climb has a line, and sends no request |
| Import Red River Gorge again | Falls of Lana is unchanged |
| Start the app | "USA" with Kentucky and Vermont |
| "The Box" | Two photos: "The Box at Lana" and then "North Overhangs base", each with its line highlighted and the credit of Adamfranco |
| Tap on the common part of "The Box" and "The Box (Left)" on "North Overhangs base" | Both are offered |
| Time of the requests for `/v1/areas`, the crag and a photo, 20 times each, with a debug build | At most 200 ms in the median |
| On the phone, with mobile data: open "North Overhangs base" from a climb, zoom in to a single line, move, tap it, and open the climb | Smooth: at most 5% of the frames take longer than 33 ms, measured once with the remote debugger of Chrome. The gesture of the system goes back. |
| On the phone, in airplane mode, after the page was loaded | The message about the photo. The climbs can be opened as long as the app [keeps their answers](phase-1d-area-and-climb-screens.md#loading-errors-and-going-back). |
| The author looks at the four photos in bright daylight | The lines are visible |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the viewer and on a climb page with photos | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts can differ. The author explains every difference.

### Notes for later steps

File 51 adds these to the build plan:

| Step | Note |
|---|---|
| 11, region packs | Decide where copies of the photos come from and in which size. A pack must carry the credit. Resizing is a change that the credit must name. |
| 12, downloads | The viewer takes the addresses of images from the answer of the server. For a downloaded area, they must lead to files on the phone. |
| 14, filters | "Has topo" is in `photo_link` |
| 19 and 20, drawing | The viewer has the calculations for fingers and zoom (`view.ts`), and `distance` finds a line. A drawn line should also store the upload time of its photo, so that the warning becomes exact. |
| 23, several routes on a photo | Numbers and colors by grade go into `PhotoLines` |
| 28, dark mode | The colors of lines are chosen for photos and must not change with the mode |
| 34, multi-pitch topos | Lines of single pitches are not read yet |
| First release | The privacy policy must say that photos come from Wikimedia, which sees the IP address |
| Each new region | Run `import:commons` after `import:osm` |

## Open Questions

*   **What does the import tell Wikimedia about who we are?** Their [policy](https://foundation.wikimedia.org/wiki/Policy:Wikimedia_Foundation_User-Agent_Policy) asks programs for a way to contact the operator, and may block others without notice. Today we send only `beta-bank-ingest/<version>`, and the trial requests with such a name worked. The suggestion is to add the address of the public repository, which contains the name of the author's GitHub account. The author must decide before step 3.
