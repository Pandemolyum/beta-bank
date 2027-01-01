# Phase 1f: Topo Viewer

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-26
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

This design adds photos of the rock to the app, with the climbs drawn on them as lines. It covers step 10 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path), the topo viewer ([T1](../FEATURES.md#33-topos-and-drawing-on-the-phone)).

The page of a climb and the page of its area get a preview of each photo. A tap opens the viewer, a page with one large photo: two fingers zoom, and a tap on a line shows which climb it is, with a link to its page.

The lines are already in the database, because they are tags of the climbs in OpenStreetMap (OSM). The photos are on Wikimedia Commons. A new import reads their credits and image addresses, and the app loads the images directly from Commons.

Red River Gorge has no photo in OSM. So this phase also adds a **second region**, Falls of Lana in Vermont. To run it, from `app/`, with Red River Gorge already imported as in [Phase 1c](phase-1c-read-api.md#overview):

```sh
npm run db:start
npm run import:osm -- falls-of-lana
npm run import:openbeta -- falls-of-lana
npm run import:commons -- falls-of-lana
npm run server          # in one terminal
npm start               # in another one, for the browser
```

**What exists today:** two imports write climbs and areas from OSM and OpenBeta into a database. One climb can have a record from each source. A server sends them to the app. The rules are in the Rust crate `beta-core`, which runs on the server and, as WebAssembly (WASM), also in the app.

**Words in this document:**

| Word | Meaning |
|---|---|
| Line | The course of a climb on a photo. It is stored in a tag such as `wikimedia_commons:path`, which [Phase 0b](phase-0b-data-types-grades-topo.md#topo-lines) reads. |
| File | A photo on Commons, by its name without `File:`, as `beta-core` writes it |
| Credit | What the license of a photo asks us to show, see [The credit](#the-credit). It is complete if the author and the name of the license are known. |
| Marker | A letter at a point of a line, such as `B` for a bolt |
| Box | The range of coordinates that the import of a region asks for |
| Tree, placed, gone | As in [Phase 1c](phase-1c-read-api.md#overview). A climb or area that is not placed is listed in a section of its own, so it can still be reached. |

Steps 0 to 6 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-26:**

*   **The test area is Falls of Lana, Vermont.** This phase changes the database so that it can hold two regions. The app then starts at "USA", with a choice of Kentucky and Vermont, and no longer at Red River Gorge.
*   **The app loads the photos directly from Commons.** Step 11 decides again for region packs, the downloads for offline use, because they need copies. It [did](phase-2a-region-packs.md#copies-of-the-photos): packs use copies on our server, and the pages online still load from Commons.
*   **Topos appear on the page of the climb and on the page of its area.**
*   **If a photo is newer than the last edit of the climb in OSM, its line is shown with a warning.**

**Decided by the author after the review, on the same day:**

*   **On the page of an area, the photos are below the lists.**
*   **A tap on a line chooses its climb and does not open it.** This changes T1.
*   **Photos and zooming are tried on the phone before anything is built.**
*   **The import tells Commons the address of our GitHub repository,** as a way to contact us.

## The Problem

A text such as "left crack, 5.9" does not show a climber where a climb goes on the rock, or which climb they stand in front of. A photo with lines does. The viewer comes before drawing, so that our format fits [the existing one](PLAN-OVERVIEW.md#why-this-order). In North America it helps with few climbs until users draw their own topos.

### What the sources have

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-26 with [Overpass](https://overpass-api.de/) for every object in the world with the tags `climbing` and `wikimedia_commons:path`, and with the Commons API for a random sample of 400 of its photos.

**All lines in the world:**

| What | Result |
|---|---|
| Climbs with a line | 7,308. North America has 12. |
| Lines | 7,890, on 2,005 photos |
| Unreadable lines, or lines without a photo | 0 |
| Points in a line | 4 in the median, at most 19. 23 lines have a single point. |
| Climbs on one photo | 3 in the median, 10 or fewer on 95% of the photos, at most 40 |
| Climbs that share an exact part of their line with another climb on the same photo | 1,750 (24%) |
| Photos of one climb | 1 in the median, at most 5 |
| Photos of one crag, for 994 crags | 1 in the median, 6 or fewer for 95%, at most 14 |
| Markers | 4,822 bolts, 1,735 anchors, 45 unfinished, 31 slings, 16 pitons. No unknown letter. |

**400 photos:**

| What | Result |
|---|---|
| Format | 399 JPEG, 1 PNG |
| Width | 1,024 to 5,712 pixels, 3,216 in the median. 240 are not wider than 3,840. |
| License | 180 CC0, 122 CC BY-SA 4.0, 89 CC BY 4.0, 5 older CC BY or CC BY-SA, 4 none |
| Has the field `Attribution`, which replaces the author | 117 |
| HTML in the author and in `Attribution` | Only links, and `&amp;` inside their addresses |
| No credit at all | 4, all uploaded in the last 8 days. Commons then sends `extmetadata` as an empty **list** and not as an object. |
| Replaced by another version | 1, on the day of its upload, before its climbs were last edited |
| Lines on a photo that is newer than the last edit of the climb | 0 of 1,616 |

**Falls of Lana** has the only crag in North America with several lines: "The North Overhangs", with 7 climbs, 11 lines and 4 photos. All four are CC BY-SA 4.0. OpenBeta has 8 climbs at Falls of Lana.

### What can go wrong

*   **A climber follows a line in the wrong place.** The photo was replaced, or the app mixes up two climbs that share a part of their line.
*   **A photo is shown without its credit,** or data without its attribution. That breaks their licenses.
*   **The author is HTML,** which could run code if it were inserted into a page.
*   **A photo can't be loaded,** because it was deleted on Commons, or because Commons refuses the size. It serves only [certain widths](https://www.mediawiki.org/wiki/Common_thumbnail_sizes) and answers with HTTP 400 for others.
*   **The import of one region damages the other.** Today, each import replaces the whole [area tree](phase-1c-read-api.md#the-table-tree_link). Two regions with data of the same time could also mark each other's objects as [gone](phase-1a-osm-import.md#when-an-object-is-gone).
*   **The lines hide the rock,** or are not visible on it.
*   **A photo has the wrong size for a phone.** "North Overhangs base" has 4,554 × 1,618 pixels, and is only 146 pixels high on a screen that is 412 pixels wide. Upright photos are large: 6.2 MB in the median at a width of 3,840 pixels.

## Goals

1.  **Every climb with a readable line shows the photo of that line,** with its own line highlighted, if the photo has a complete credit and is not gone. The page of an area shows the photos of the climbs that are directly in it.
2.  **From every line in the viewer, its climb can be opened.** If several lines are near the tap, the viewer offers all of them.
3.  **Every photo has its credit wherever it is shown,** and every page with lines has the attribution of the data. A photo without a complete credit is never shown.
4.  **No HTML of a source is inserted into a page.**
5.  **A line on a photo that is newer than the last edit of the climb has a warning,** in the previews and in the viewer. On the page of a climb, this applies only to its own line.
6.  **The import of one region never changes the other one.** After both, all climbs of both regions can be reached from the start page.
7.  **If a photo can't be loaded, the page says so,** and the climbs on it can still be opened.
8.  **Everything in the viewer also works without gestures:** with buttons, with the keyboard, and with a screen reader. The [accessibility goals of Phase 1d](phase-1d-area-and-climb-screens.md#goals) apply too.

## Non-Goals

*   **Offline photos** and copies on our server ([steps 11 and 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)).
*   **Drawing or changing lines,** smooth curves in place of straight parts, numbers on the lines, and colors by grade ([steps 20 to 23](PLAN-OVERVIEW.md#phase-4-drawing-topos-on-the-phone-the-main-differentiator)).
*   **Photos without a line,** such as a photo of a whole crag.
*   **Lines of single pitches** ([T9](../FEATURES.md#33-topos-and-drawing-on-the-phone)). A line is read only from the objects of the climb, and not from the pitches in its relation. Falls of Lana has no lines of single pitches.
*   **A mark for climbs with a topo in lists,** and a filter for it ([B4](../FEATURES.md#31-browse-and-discover), step 14).
*   **A region without OpenBeta data.** It still has no tree.

## Technical Plan (Architecture)

```text
 Overpass --> import:osm ------> osm_object  (tags with the lines)
                   |
                   +-----------> photo_link  (which climb is on which file)
                                      |
 Commons ---> import:commons <--------+ which files
    |              |
    |              +-----------> commons_photo (credit, sizes, addresses)
    |                                 |
    |                            beta-server: /v1/routes, /v1/areas, /v1/photos
    |                                 |  credit, lines, image addresses
    |  images                         v
    +--------------------------> app: previews and viewer <--> beta-core (WASM):
                                                               distance to a line
```

### Two regions

*   **`osm_object` gets the column `region`,** the region whose import wrote the object last. An import looks for objects that are gone only among those of its own region, as the import of [OpenBeta](phase-1b-openbeta-import.md) already does. The matching with OpenBeta also loads only objects of its region.
*   **`tree_link` gets the column `region`.** An import replaces only the links of its region.
*   **The links of the areas above a region are shared:** their `region` is empty. USA is above both regions. An import replaces the shared links of the areas above its own region, so a change in OpenBeta is taken over.
*   **A migration fills both columns for Red River Gorge.** Any import applies it, and its climbs keep their IDs.

The new region is ["Lake Dunmore/Falls of Lana"](https://openbeta.io/area/db550d35-0ffd-5fd4-8b27-a8e0907e8d79) in OpenBeta, below USA, Vermont and "2. Central Vermont". The build plan asks for [checks before a second region](PLAN-OVERVIEW.md#phase-1-read-only-data-path). Their results are:

| Check | Result |
|---|---|
| The boxes don't overlap | Right. A new test checks it for all regions. |
| 300 m for joining areas | Not used there, so untested |
| 1,000 m for matching the sources | Fits the only climb in both sources: "The Box", 150 m apart |
| The OpenBeta area covers the same ground as the box | All its crags are inside the box |
| Names with separate accents | None in 46 names |
| Lists that convert a grade although one in the chosen system is recorded | Can't happen there: all recorded grades are YDS or V scale |
| Time for counting all climbs at the start | In the [Verification Plan](#verification-plan). The region adds 38 climbs to 3,318. |

### Which photos a climb has

A climb in OSM has pairs of tags. The number says which line belongs to which photo:

```text
wikimedia_commons        = File:The_Box_at_Lana.jpg
wikimedia_commons:path   = 0.595,0.817|0.496,0.305|0.414,0.157|…|0.536,0.049A
wikimedia_commons:2      = File:North_Overhangs_base.jpg
wikimedia_commons:2:path = 0.411,0.664|0.431,0.384|…|0.415,0.008S
```

*   A climb is on a photo if one of its current OSM records has a readable line and the tag with its file. The import of OSM stores this in the table `photo_link`, because the name of a file has [several forms](../../crates/beta-core/src/photo.rs) that SQL can't compare.
*   **A climb whose OSM objects are all gone has no photos,** also not on its own page.
*   **The order of the photos** is that of the numbers: first the pair without a number, then 2, up to 10 and more. As text, `:10` and `:2` would come before the first one.
*   **The page of an area** has the photos of the climbs that are directly in it, each once, in the order of its lists.

### The import of photos

`npm run import:commons -- <region>` asks the [Commons API](https://commons.wikimedia.org/w/api.php) about each file in `photo_link` that belongs to the region.

*   **Up to 50 files in each request, and three requests for them,** one for each width: 960, 1920 and 3840 pixels. An answer has only one address for each file.
*   **We never build an address ourselves,** because the form of the addresses changes. Today, images come from two hosts.
*   **If the original is not wider than a width,** the API gives the address of the original. Each address is stored once, with its real width.
*   **Renamed files are found** through the redirect on Commons. We keep the name that OSM uses. A link with this name leads to the right page too.
*   **What is stored:** `Artist`, `Attribution`, `LicenseShortName` and `LicenseUrl`, unchanged, and the size, the time of the upload and the addresses. Every address must start with `https://` and have a host that ends with `.wikimedia.org`. Otherwise the import stops, because Commons has changed something that we rely on.
*   **A file that is gone** is marked with `missing_since` and not deleted, as in the other tables. A file that Commons never had is only in the report.
*   **The report** counts the files, and lists those that are gone, unknown, or without a complete credit.

**Run it after each import of OSM.** It is a separate command, because a failure of Commons must not stop the import of climbs. The report of `import:osm` shows the command if the region has lines. Commons can send no credit for a new upload. Such a photo appears after the first import in which its credit is complete.

### The credit

The rule is in `beta-core`:

| Part | From | If it is missing |
|---|---|---|
| Name of the photo | The name of the file, with a link to its page on Commons | Can't be missing |
| Author | `Attribution` if it has text, otherwise `Artist`, as plain text | The photo is stored and in the report, but the server does not send it |
| License | `LicenseShortName` | As for the author |
| Link to the license | `LicenseUrl`, if it is a web address | The license is shown without a link |

**Plain text** means: tags are removed, and `<br>` becomes a space. `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;` and numeric entities are decoded. Other entities stay as they are. Repeated spaces become one. No library is used, because 400 real photos have only links and `&amp;`, and the result is never used as HTML. An author that is an HTML list, such as `<li>Anna</li><li>Ben</li>`, becomes `AnnaBen`. The author of this design accepted that on 2026-12-27, because no photo in the sample has one.

The app shows, with two links:

> ["North Overhangs base.jpg"](https://commons.wikimedia.org/wiki/File:North_Overhangs_base.jpg) by Adamfranco, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0), via Wikimedia Commons. May be resized.

The lines are a separate layer over the image and are never merged into one file. They stay under the ODbL, and the photo under its own license. So a page with a photo has both the credit and the [attribution of the data](phase-1c-read-api.md#attribution).

### When a line may be in the wrong place

A line can't say [which version of the photo](../../.claude/rules/topo-path-format.md) it was drawn on. But OSM knows when the object with the line was last edited, and Commons when the current version was uploaded. **If the upload is later, the line gets a warning.**

This rule misses a replaced photo if someone edited the climb later for another reason. In the sample, it gives no warning. So false warnings are probably rare. The sample has no case that would show that the rule finds a replaced photo.

### The previews

Both pages get a section "Photos". On the page of a climb, it comes after the warnings. On the page of an area, it comes after the lists of areas and climbs. Each photo has:

*   **the image,** 960 pixels wide, over the full width of the page, with all its lines. It is a link to the viewer. On the page of a climb, its own line is highlighted.
*   **the warning,** if it is needed. On the page of a climb: "This photo is newer than the last edit of this climb. The line may be in the wrong place." On the page of an area: "This photo is newer than some of its lines. They may be in the wrong place."
*   **the credit.**

The space for the image is reserved, so nothing moves when it arrives, and it is loaded only when it comes [near the screen](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/img#loading). If it can't be loaded, "This photo could not be loaded." is in its place, and the link still works.

### The viewer

The address is `/photo?file=<name>&climb=<id>`. The name is not a part of the path, because many web servers treat a path that ends in `.jpg` as a file.

```text
+----------------------------------+
| [Close]                [−]  [+]  |
|                                  |
|      photo with all lines        |   two fingers: zoom
|      one is highlighted          |   one finger:  move
|                                  |   tap:         choose
+----------------------------------+
| "North Overhangs base.jpg" by …  |   credit, always visible
+----------------------------------+
| The Box          5.9  > [Show]   |   the chosen climbs,
| The Box (Left)   5.9+ > [Show]   |   this part scrolls
| [All 7 climbs on this photo]     |
| Markers: S sling. Not confirmed  |
| Data from © OpenStreetMap …      |
+----------------------------------+
```

*   **A tap chooses, and does not open.** It highlights the lines near the tap and lists their climbs below the photo. 24% of the climbs share a part of their line with another one, so opening one at once could open the wrong one.
*   **Which climbs are near:** all with a line at most 24 pixels from the tap, but only if they are at most 8 pixels farther than the nearest one. A tap that is more than 24 pixels from every line removes the choice.
*   **Without a choice,** the list has all climbs of the photo. If the viewer was opened from a climb, that one is chosen. The button "All 7 climbs on this photo" removes the choice.
*   **Each row** is the same as in the list of an area, and opens the page of the climb. Next to it, the button "Show" chooses only this climb, so nobody has to tap a line. Going back from a climb shows the same choice.
*   **The warning** of the page of an area is above the list, and each affected row has the mark "Line may be wrong".
*   **Zoom** goes from the whole photo to 8 times that size, around the fingers. Moving stops at the edge of the photo. The buttons `+` and `−` zoom by 1.5 around the centre, and the arrow keys move.
*   **The image** starts with the 960 pixels of the preview, which the browser already has. Then the viewer takes the smallest image that is as wide as the screen needs, and checks this again after each gesture. The old image stays until the new one is there, and also if the new one fails.
*   **Lines** have the same width at each zoom, and a dark edge, so that they are visible on light and dark rock. A highlighted one is yellow and twice as wide, the others are white. Parts that the tag marks as dotted are dotted, for example where the rock hides the climb. **Added on 2026-12-27:** white lines are 2.5 pixels wide. Highlighted lines are drawn last. Otherwise the line of another climb covers the part that both share.
*   **Markers** are small circles with their letter. Below the photo, the page explains those that are on it: B bolt, A anchor, P piton, S sling, U unfinished. "Not confirmed" is next to them, because nobody can [confirm](../FEATURES.md#5-core-data-model-sketch) such safety facts yet. An unknown marker is a circle without a letter. A line with a single point is a larger circle. **Added on 2026-12-27:** all markers are above all lines, so that no line hides a bolt or an anchor.
*   **Close, Escape and the back button** go to the page before. If the viewer is the first page, Close opens the start page.
*   **Errors:** if no image can be loaded, "This photo could not be loaded." is in its place, and the list works. An unknown photo and a server that does not answer look as on the [other pages](phase-1d-area-and-climb-screens.md#loading-errors-and-going-back).
*   **A screen reader** gets the number of climbs as the text of the image, and the list. The lines are hidden from it, because the list says the same in words.

**The distance from a point to a line is in `beta-core`,** as the [rule for topos](../../.claude/rules/topo-path-format.md) asks. How far a finger may miss, 24 and 8 pixels, is a matter of the touch screen and is in the app. If `beta-core` is not loaded, the lines are still visible, because the server sends their points. A tap on them does nothing, and the list still works.

### What we have already tried

On 2026-12-26:

| What | Result |
|---|---|
| All lines of the world and 400 photos | The numbers [above](#what-the-sources-have) |
| The 11 real lines over their 4 photos, in Chromium | Checked by eye: the lines follow the climbs. White lines with a dark edge are visible on dark and light rock. |
| Widths 330, 500, 960, 1280, 1920 and 3840 | HTTP 200. 1000 gives HTTP 400. |
| Size of 20 upright photos at 960, 1920 and 3840 | 0.67, 2.4 and 6.2 MB in the median. The largest has 23 MB. |
| Headers of the images | `Access-Control-Allow-Origin: *`, and cookies. With `crossorigin="anonymous"`, a browser neither sends nor stores them. |
| Three addresses of file pages with the [encoding](#the-json-format) of this design | HTTP 200, also with `š`, `&` and brackets |
| Zooming with two fingers in Chromium 161. It uses pointer events and CSS, and no library. | Fingers from 40 to 200 pixels apart give exactly 5 times, around their centre. The line keeps its 3 pixels. |
| A `<dialog>` over the whole window of 320 × 568 pixels | Tab stays inside, and Escape can be handled. jsdom has no `showModal`. |
| Both imports for Falls of Lana, with the code of today, in a separate database | OSM: 70 objects, 31 climbs, 4 crags. OpenBeta: 4 areas, 8 climbs. Nothing unreadable. |
| The tree there | 11 areas and 38 climbs. "The North Overhangs" is inside the OpenBeta crag "Box, The" and has all 7 climbs with lines. 3 crags and 1 climb without a name are not placed. |
| The two [migrations](#the-tables) on a copy of the real database, in an earlier form with two more columns | They run. 1,804 objects and 3,620 links belong to Red River Gorge. Only the links of USA and Kentucky are shared. |

**Not tried, so [step 0](#order-of-work) does it first:** loading images from Commons inside the Android app, and how smooth zooming is on the phone.

**Tried on 2026-12-27 in step 0,** on a Pixel 9 Pro: images from Commons load in the app, and zooming is smooth, also with the original of 3,024 × 4,032 pixels ([measurements](../research/osm-openbeta-data-coverage.md#the-app)). So 3840 stays the largest width.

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
| A photo was replaced before an import, and its line is in the wrong place | The upload is newer than the last edit | The warning. It misses the case with a later edit. Accepted by the author. |
| A photo is replaced between two imports | Not detected until the next import | The new photo is shown with the old lines, the old credit and no warning. Accepted: 1 of 400 photos was ever replaced. Regular imports come with the first deployment. |
| A photo is deleted between two imports | The image can't be loaded | The page says so, and the climbs can still be opened |
| A mapper drew the line wrongly | Not detected | The link to the source on the page of the climb. Corrections are [C2](../FEATURES.md#35-community-and-contribution). |
| Commons removes a width or changes its addresses | The image can't be loaded | Change the widths in the code if needed, and import again |
| Commons blocks our import | An error of the import | We send a way to contact us, and few requests. The stored photos stay. |
| Wikimedia sees the IP address of each climber | Certain | Accepted by the author. The app sends no cookies and no address of the page. The privacy policy of the first release must say it: a [note](#notes-for-later-steps). |
| Zooming is not smooth, or uses too much data | [Step 0](#order-of-work), before building | 1920 becomes the largest size |
| The HTML of an author has a form that we did not see | The report lists photos whose credit is empty. A wrong text is not detected. | The app shows text and never HTML, so no code can run |
| An area that is no longer above any region keeps its shared link | An empty area in the list | Delete the link by hand. It needs a change of `region.rs` first, so somebody is already looking at it. |

## Alternatives Considered

### Alternative A: Our server keeps copies of the photos

*   **Pros**: A photo that is deleted on Commons stays in the app, and Wikimedia does not see the climbers. Commons itself [recommends](https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia) copies.
*   **Cons**: Storage, backups and resizing.
*   **Reason for Rejection**: Step 11 decides on the sizes and the format for region packs. Copies made now would probably be made again. The app only knows addresses from the server, so a later change does not affect it. Since [Phase 2a](phase-2a-region-packs.md#copies-of-the-photos), the server has copies for packs.

### Alternative B: The app builds the image address from the name of the file

[`Special:FilePath`](https://commons.wikimedia.org/wiki/Special:FilePath) leads to an image by its name.

*   **Pros**: No addresses in the database.
*   **Cons**: One more request for each image, and it does not say how large the original is.
*   **Reason for Rejection**: The credit must be imported anyway, and the addresses come with it.

### Alternative C: Search the tags when a page is opened

*   **Pros**: No table `photo_link`.
*   **Cons**: The same file can be written with spaces or `_`, and with a lowercase first letter. SQL would need its own version of a rule of `beta-core`.
*   **Reason for Rejection**: Two versions of a rule can differ. The import already reads every line.

### Alternative D: A library for zooming, or the zoom of the browser

*   **Pros**: Less code.
*   **Cons**: A library is one more dependency for about 60 lines of code. The zoom of the browser also enlarges the buttons and the list.
*   **Reason for Rejection**: The [trial](#what-we-have-already-tried) works without one, and drawing on the photo (step 20) needs control over each finger.

### Alternative E: A canvas in place of SVG

*   **Pros**: Fast with thousands of shapes.
*   **Cons**: Tests can't find single lines in it, and it is blurred unless it is drawn again for each zoom.
*   **Reason for Rejection**: Today a photo has at most 40 climbs, so the speed of a canvas is not needed.

### Alternative F: Another test area

Red River Gorge with our own photos, or a region with many topos, such as one in Czechia.

*   **Pros**: No second region; or many real photos for tests.
*   **Cons**: Our own photos and lines must be published on Commons and in OSM first. Czechia has no OpenBeta data, and such a region has no tree.
*   **Reason for Rejection**: Falls of Lana has everything today. Crowded photos and crags with many photos are only tested with made-up data as a result.

### Alternative G: Remember since when each line is unchanged

*   **Pros**: An edit of a grade would no longer hide that a photo was replaced.
*   **Cons**: `photo_link` could no longer be made again from the other tables.
*   **Reason for Rejection**: 1 of 400 photos was ever replaced. Lines that are drawn in the app will know their photo exactly (step 20).

## Detailed Implementation Plan

### Order of work

0.  **Trial on the phone, not committed.** A page with one wide and one upright photo from Commons, "North Overhangs base" and "Otter, a.k.a. The Crack", with their lines in the final style and zooming with two fingers, at 1920 and at 3840 pixels, inside the Android app. Show the author the result:
    *   No photo loads in the app: stop, because the main decision of this design does not work.
    *   3840 is not smooth: leave out this width everywhere below.
    *   1920 is not smooth either: ask the author.
1.  **Two regions** (files 1 to 7). `check:rust` and `test:db` pass. Both regions are imported, and the app shows both.
2.  **Rules in `beta-core`** (files 8 to 14). `check:rust`, `coverage:rust`, `wasm`, `test:wasm` and `lint` pass.
3.  **The import of photos** (files 15 to 27). `check:rust` and `test:db` pass. Then import the OSM answer of step 1 again with `--file`, because it fills `photo_link`, and run `import:commons`.
4.  **The server sends photos** (files 28 to 36). `check:rust`, `test:db` and `test` pass.
5.  **Previews and viewer** (files 37 to 51). `lint`, `test`, `build` and `test:e2e` pass, also `test:e2e` on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
6.  **Phone and documentation** (files 52 to 61): the [Verification Plan](#verification-plan).

Commit after each of the steps 1 to 6. Step 1 does not depend on the others, so it can also be a pull request of its own. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them. No step adds a dependency.

### Target Files to Create/Modify

#### Step 1: Two regions

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-ingest/migrations/0005_regions.sql` | Create | [The two columns](#the-tables) |
| 2 | `crates/beta-ingest/src/region.rs` | Modify | [The second region](#the-second-region). A test that no two boxes overlap. |
| 3 | `crates/beta-ingest/src/store.rs` | Modify | [Writes and uses `osm_object.region`](#importing-one-of-two-regions) |
| 4 | `crates/beta-ingest/src/link.rs` | Modify | `load_osm` also asks for the region |
| 5 | `crates/beta-ingest/src/tree_store.rs` | Modify | [Replaces only its own and the shared links](#importing-one-of-two-regions) |
| 6 | `crates/beta-ingest/tests/common/mod.rs` | Modify | Variants of `imported`, `openbeta_imported` and `openbeta_at` with a region, and [answers for the second region](#test-data) |
| 7 | `crates/beta-ingest/tests/regions.rs` | Create | The [cases for two regions](#test-cases) |

#### Step 2: Rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 8 | `crates/beta-core/src/html.rs`, `lib.rs` | Create, modify | [`plain_text`](#rules-in-beta-core), with unit tests |
| 9 | `crates/beta-core/src/photo.rs` | Modify | [`Photo` with a complete credit, `is_newer_than`](#rules-in-beta-core) |
| 10 | `crates/beta-core/src/topo.rs` | Modify | [`distance`](#rules-in-beta-core), with unit tests |
| 11 | `crates/beta-core/src/osm.rs`, `route.rs` | Modify | Topo lines in the order of their numbers. `Route::photos`. |
| 12 | `crates/beta-core/src/boundary.rs` | Modify | The export `lineDistance` |
| 13 | `crates/beta-core/tests/real_records.rs`, `random_text.rs` | Modify | The author is plain text. Random texts for `plain_text` and random numbers for `distance` never crash. |
| 14 | `fixtures/expected/line-distances.json`, `crates/beta-core/tests/expected.rs`, `app/wasm-tests/expected.test.mjs` | Create, modify | The same [distances](#test-data) natively and as WASM |

#### Step 3: The import of photos

| # | File | Action | What |
|---|---|---|---|
| 15 | `crates/beta-ingest/migrations/0006_photos.sql` | Create | [`photo_link` and `commons_photo`](#the-tables) |
| 16 | `crates/beta-ingest/src/store.rs` | Modify | Replaces the `photo_link` rows of its region, after the IDs are known |
| 17 | `crates/beta-ingest/src/http.rs` | Modify | A body with several form fields, and a [User-Agent](#asking-commons) for each source |
| 18 | `crates/beta-ingest/src/commons.rs` | Create | [The requests, and reading the answers](#asking-commons) |
| 19 | `crates/beta-ingest/src/commons_store.rs` | Create | Reads the files, and writes `commons_photo` and the `import_run` |
| 20 | `crates/beta-ingest/src/openbeta_store.rs` | Modify | `utc_text` becomes `pub(crate)`, because `commons_store.rs` needs it |
| 21 | `crates/beta-ingest/src/report.rs` | Modify | The report of the photos. That of `import:osm` ends with the command for the photos if the region has lines. |
| 22 | `crates/beta-ingest/src/main.rs`, `lib.rs` | Modify | [The command `commons`](#asking-commons) |
| 23 | `app/package.json` | Modify | The command `import:commons` |
| 24 | `fixtures/commons/falls-of-lana.json`, `fixtures/osm/falls-of-lana.json` | Create | [Real records](#test-data) |
| 25 | `fixtures/README.md` | Modify | Describes them, with the credit of each photo |
| 26 | `crates/beta-ingest/tests/common/mod.rs`, `import.rs`, `link.rs`, `openbeta.rs`, `tree.rs` | Modify | `photo_link` in each `TRUNCATE` of `climbing_id`. Without it, PostgreSQL refuses them. Both new tables in `TABLES`, so that "the database is unchanged" checks them too. |
| 27 | `crates/beta-ingest/tests/commons.rs` | Create | The [cases for photos](#test-cases) |

#### Step 4: The server sends photos

| # | File | Action | What |
|---|---|---|---|
| 28 | `crates/beta-db/src/load.rs` | Modify | [`Loaded`](../../crates/beta-db/src/load.rs) gets `edited_at`, by source |
| 29 | `crates/beta-db/src/photo.rs`, `lib.rs` | Create, modify | [Loads photos and the climbs on them](#loading-photos) |
| 30 | `crates/beta-server/src/json.rs` | Modify | [`PhotoJson` and `ClimbSummary`](#the-json-format). The comment that topo lines are not sent goes away. |
| 31 | `crates/beta-server/src/credit.rs` | Modify | The [address of a file page](#the-json-format), with tests |
| 32 | `crates/beta-server/src/lib.rs` | Modify | `photos` for climbs and areas, and `/v1/photos/{file}`. `check` also reads the two new tables. |
| 33 | `crates/beta-server/src/main.rs` | Modify | The message for a missing table: "The database is older than this server. Run one import." |
| 34 | `crates/beta-ingest/tests/load.rs` | Modify | Loading photos |
| 35 | `crates/beta-server/tests/api.rs` | Modify | The [cases for the server](#test-cases), and the check at the start |
| 36 | `fixtures/api/*.json`, `fixtures/api/photo.json`, `fixtures/README.md` | Modify, create | [Two made-up photos](#test-data), and `photo.json` in the table of files |

#### Step 5: Previews and viewer

| # | File | Action | What |
|---|---|---|---|
| 37 | `app/src/app/core/api-types.ts` | Modify | `Photo`, `PhotoLine`, `ClimbSummary`, and `ClimbEntry` as its extension |
| 38 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | `photo(file)` |
| 39 | `app/src/app/core/beta-core.ts`, `beta-core.spec.ts` | Modify | `lineDistance`. `null` if it is not loaded. |
| 40 | `app/src/app/testing.ts` | Modify | `fakeBetaCore` gets `lineDistance`, with results that a test can set. A stand-in for `showModal` and `close` of a dialog, which jsdom does not have. |
| 41 | `app/src/app/shared/photo-lines.ts`, `photo-lines.spec.ts` | Create | [Lines and markers](#the-app) |
| 42 | `app/src/app/shared/photo-credit.ts`, `photo-credit.spec.ts` | Create | [The credit](#the-app) |
| 43 | `app/src/app/shared/photo-preview.ts`, `photo-preview.spec.ts` | Create | [Image, lines, warning and credit](#the-app) |
| 44 | `app/src/app/shared/climb-row.ts`, `climb-row.spec.ts` | Create | [A climb in a list](#the-app). Moves out of `area.html`. |
| 45 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Modify | Also for a photo |
| 46 | `app/src/app/pages/climb.ts`, `climb.html`, `climb.spec.ts`, `area.ts`, `area.html`, `area.scss`, `area.spec.ts` | Modify | The section "Photos", and the climb row |
| 47 | `app/src/app/pages/view.ts`, `view.spec.ts` | Create | [The calculations for zooming and moving](#the-app), without Angular |
| 48 | `app/src/app/pages/photo.ts`, `photo.html`, `photo.scss`, `photo.spec.ts` | Create | The viewer, with the class `PhotoPage` |
| 49 | `app/src/app/app.routes.ts`, `app/src/styles.scss`, `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | The address `/photo`, the colors and widths of lines as variables, and the names of the markers |
| 50 | `app/e2e/server.ts` | Modify | Answers requests to `*.wikimedia.org` with a made-up image, and never lets one through |
| 51 | `app/e2e/photo.spec.ts` | Create | The [cases for the browser](#test-cases) |

#### Step 6: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 52 | [`README.md`](../../README.md) | Modify | The second region, `import:commons`, and photos in the Android check |
| 53 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, and the new command |
| 54 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3](../FEATURES.md#3-features): T1 works, and a tap chooses a line. [§5](../FEATURES.md#5-core-data-model-sketch): the fields of `Photo`, the tables, the columns, and the decisions of this phase. [§6](../FEATURES.md#6-open-questions), question 5: the second test area. |
| 55 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 10 with a link, the box about a second region, and the [notes for later steps](#notes-for-later-steps) |
| 56 | [`phase-1a-osm-import.md`](phase-1a-osm-import.md#when-an-object-is-gone), [`phase-1c-read-api.md`](phase-1c-read-api.md#the-json-format) | Modify | Links to this design at the parts about one region, and at "Topo lines are not sent" |
| 57 | [`phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md) | Modify | `Photo.author` is plain text, with a link |
| 58 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | [What the sources have](#what-the-sources-have), and the measurements on the phone |
| 59 | `.claude/rules/angular.md`, `.claude/rules/data-licensing.md` | Modify | The API sends the author as plain text, and only `beta-core` reads the HTML. The app sends requests to Commons only for images. |
| 60 | `.claude/rules/rust-core.md`, `.claude/rules/topo-path-format.md` | Modify | `lineDistance` is a second exception, for touch input. The rule for newer photos, `distance`, and the paths `app/src/app/**/photo*` and `app/src/app/pages/view*`. |
| 61 | [`.claude/agents/licensing-reviewer.md`](../../.claude/agents/licensing-reviewer.md), [`wasm-boundary-reviewer.md`](../../.claude/agents/wasm-boundary-reviewer.md) | Modify | The parts of a [photo credit](#the-credit). One call of `lineDistance` for each line and tap is accepted. |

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
    uploaded_at   timestamptz NOT NULL,
    width         integer NOT NULL,
    height        integer NOT NULL,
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

`openbeta_object` already has the column `region`, which is empty for the areas above a region.

#### The second region

```rust
pub const REGIONS: [Region; 2] = [
    // Red River Gorge stays the first one: the tests use REGIONS[0].
    Region { name: "red-river-gorge", /* unchanged */ },
    Region {
        name: "falls-of-lana",
        south: 43.89,
        west: -73.09,
        north: 43.92,
        east: -73.04,
        openbeta_path: &[
            // USA, Vermont, 2. Central Vermont, Lake Dunmore/Falls of Lana
            "1db1e8ba-a40e-587c-88a4-64f5ea814b8e",
            "f0144402-e84e-5e32-88ee-648033ed0e77",
            "4b266931-f754-5834-9d11-813d23362a3e",
            "db550d35-0ffd-5fd4-8b27-a8e0907e8d79",
        ],
    },
];
```

#### Importing one of two regions

*   **`find_gone`** asks for `region = $1 AND missing_since IS NULL`, as the one in `openbeta_store.rs`. The conditions on the box and on the last answer only stood in for the missing column. Objects without a position are still not gone.
*   **`write_objects`** sets `region` for every object in the answer, also if its version did not change.
*   **`load_osm`** in `link.rs` keeps `synced_at` and adds the region.
*   **`load_links`** stays: it selects by the box and by the objects of the answer. The boxes don't overlap.
*   **`tree_store::write`** gets the region. In place of `DELETE FROM tree_link`:

    ```sql
    -- $2: the main IDs of the areas above this region
    DELETE FROM tree_link WHERE region = $1 OR (region IS NULL AND child = ANY($2));
    ```

    Then it inserts as today. A link has an empty region if its child is one of the areas above the region, and otherwise the name of the region. A conflict with a link of another region is an error, and the import stops.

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
    /// `None` if it does not start with `https://` or `http://`.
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

*   **`plain_text`:** a tag starts with `<` and then a letter, `/` or `!`, and ends with the next `>`. Without a `>`, the rest of the text is left out. A number that is no character, such as `&#0;`, stays as it is.
*   `info.license` is plain text too, although it had no HTML in the sample.
*   `is_newer_than` compares the texts, because both have the same form.
*   The export is `lineDistance(points: Float64Array, x, y, width, height): number | undefined`, with x and y of each point one after the other. An odd number of values gives `undefined`.

#### Asking Commons

The command runs in this order:

1.  Connect, apply the migrations, and read the files of the region from `photo_link`. If there are none: "No climb in this region has a line on a photo. If that is wrong, run import:osm first." Then stop with exit code 0, without an `import_run`.
2.  Leave out names with one of the characters `# < > [ ] | { }`, which Commons forbids. They are in the report.
3.  Ask Commons. The connection is closed during this time, because the download blocks.
4.  Save all answers in `target/commons/<region>-<seconds since 1970>.json`.
5.  Read the answers completely, and then write in one transaction: the lock and the check of the age that the other imports use, `commons_photo`, and the `import_run` with the time of the first request.

```text
POST https://commons.wikimedia.org/w/api.php
User-Agent: beta-bank-ingest/<version> (https://github.com/Pandemolyum/beta-bank)

action=query  format=json  formatversion=2  redirects=1
prop=imageinfo  iiprop=timestamp|size|url|extmetadata
iiurlwidth=960          then the same with 1920 and 3840
iiextmetadatafilter=Artist|Attribution|LicenseShortName|LicenseUrl
titles=File:…|File:…
```

```json
{ "fetched_at": 1798275194, "requests": [{ "width": 960, "files": ["…"], "answer": "…" }] }
```

*   One request after the other, through [`http::fetch`](../../crates/beta-ingest/src/http.rs), which tries again after a temporary error. The other sources get the same User-Agent as today.
*   **From the answer back to the file:** `normalized` and then `redirects` say how a title was changed.
*   `extmetadata` can be an empty list, which counts as no fields. Each field is an object with `value`. A number becomes a text.
*   **Commons does not have the file** if the answer says `missing` or `invalid`. If the file has a row, `missing_since` is set. Otherwise no row is written. The report lists it in both cases.
*   **The import stops,** and the database is unchanged, if an answer has `error` or `continue`, does not mention a file that was asked for, or has a file without `imageinfo` that is not `missing` or `invalid`.
*   **`images`** has `thumburl`, `thumbwidth` and `thumbheight` of each width. If the original is not wider than the requested width, `thumburl` is its address, and it is stored once with its own size.
*   **`--file`** uses the files that were asked for then. **`--accept-missing` is refused:** there is no limit for photos that are gone, because nothing is deleted and the next import brings them back.

```rust
// commons.rs
pub struct CommonsAnswer {
    pub fetched_at: u64,
    pub photos: Vec<StoredPhoto>,
    /// Commons does not have them.
    pub missing: Vec<String>,
}
pub struct StoredPhoto { pub file: String, pub photo: CommonsFile, pub images: Vec<Image> }
pub fn read(file: &str) -> Result<CommonsAnswer, Error>;

// commons_store.rs
pub async fn files(pool: &PgPool, region: &Region) -> Result<Vec<String>, Error>;
pub async fn import(pool: &PgPool, region: &Region, answer: &CommonsAnswer) -> Result<PhotoReport, Error>;
```

#### Loading photos

```rust
pub struct Image { pub width: u32, pub height: u32, pub url: String }
pub struct LoadedPhoto { pub photo: Photo, pub images: Vec<Image> }

/// By file. Leaves out photos that are gone or have no complete credit.
pub async fn photos(db: &mut PgConnection, files: &[String]) -> Result<BTreeMap<String, LoadedPhoto>, Error>;

/// The climbs with a line on each file.
pub async fn climbs_on(db: &mut PgConnection, files: &[String]) -> Result<BTreeMap<String, Vec<Uuid>>, Error>;
```

*   `images` is read with `jsonb_to_recordset(images) AS i (width integer, height integer, url text)`, so `beta-db` needs no new dependency.
*   `info.source` has the name that OSM uses, also for a renamed file.
*   For a page, the server loads the climb or the climbs of the area, takes their files, loads the photos and `climbs_on`, and then all these climbs with one call. The number of queries does not depend on the number of photos.
*   **A climb with `missing_since` gives no files,** because all its objects are gone.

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
                 "styles": ["trad", "top_rope"], "may_be_closed": false, "has_hazards": false },
      "source": "osm/way/1076870451",
      "tag": "wikimedia_commons:2:path",
      "is_older_than_photo": false,
      "points": [{ "x": 0.411, "y": 0.664, "marker": null, "is_dotted_after": false }]
    }
  ]
}
```

*   **`climb` is a `ClimbSummary`.** An entry in the list of an area has the same fields, and also `other_names`, `wall_order` and `is_placed`. Its JSON does not change.
*   **`is_older_than_photo`** compares the upload with the last edit of the OSM object in `source`. Edits of other objects of the same climb don't count.
*   `marker` is a fixed text: `bolt`, `anchor`, `piton`, `sling`, `unfinished` or `other`.
*   `lines` are in the order of their first point from left to right. `source` and `tag` together identify a line.
*   The license of the whole answer stays ODbL. It covers the lines and not the image: the photo names its own license.
*   **`source_url`:** spaces become `_`. Of the bytes in UTF-8, only ASCII letters, digits, `-`, `_`, `.` and `~` stay, and all others are percent-encoded.

#### The app

```ts
// pages/view.ts
export interface Point { readonly x: number; readonly y: number }
export interface Size { readonly width: number; readonly height: number }
/** x and y: the top left corner of the image, in CSS pixels from that of the stage. */
export interface View { readonly scale: number; readonly x: number; readonly y: number }

// `image` is the size at scale 1, where the photo just fits into the stage.
export function fit(photo: Size, stage: Size): Size;
export function move(view: View, before: readonly Point[], after: readonly Point[], stage: Size, image: Size): View;
export function zoom(view: View, factor: number, at: Point, stage: Size, image: Size): View;
export function toPhoto(view: View, at: Point, image: Size): Point; // from 0 to 1
export function chooseImage(images: readonly Image[], view: View, image: Size, pixelRatio: number): Image;
```

| Component | Inputs |
|---|---|
| `PhotoLines` | `photo`, `chosen` (IDs of climbs), `shownWidth` (pixels of the screen, with the zoom), `scale` |
| `PhotoPreview` | `photo`, `climb` (an ID, or `null` on the page of an area) |
| `PhotoCredit` | `photo` |
| `ClimbRow` | `climb`: a `ClimbSummary` |

*   **The stage** is the part of the viewer with the photo. It has `touch-action: none`, pointer events with `setPointerCapture`, and can have the focus. The arrow keys work there and move by 48 pixels. A tap is one finger that moved at most 8 pixels. **Added on 2026-12-27:** each movement is calculated from the start of the gesture and not from the last movement. Otherwise a wide photo, which is centred as long as it is less high than the stage, moves away from the fingers.
*   **A photo that is smaller than the stage** in one direction is centred in it.
*   **`PhotoLines`** has a `viewBox` of the size of the photo. `vector-effect: non-scaling-stroke` keeps the width of a line independent of the `viewBox`, but not of the CSS zoom, so the width is divided by `scale`. The radius of a circle is a number of pixels on the screen, multiplied by the width of the photo and divided by `shownWidth`.
*   **`img`** has `crossorigin="anonymous"`, `referrerpolicy="no-referrer"`, `width`, `height` and the `alt` text "Photo with 7 climbs".
*   **`chooseImage`** gives the smallest image that is at least as wide as `image.width × scale × pixelRatio`, or else the largest one.
*   **`lineDistance`** gets the size of the image on the screen at the current zoom, so its result is in pixels of the screen.
*   **The viewer is a native `<dialog>`,** opened with `showModal`. It covers the whole window, keeps Tab inside, and the event `cancel` of Escape does the same as Close. Its heading is the name of the file, only for screen readers, and gets the focus as on the [other pages](phase-1d-area-and-climb-screens.md#shared-components).
*   **The photo has at least half of the height.** The credit is below it and does not scroll. The rest scrolls and ends with [`Attribution`](../../app/src/app/shared/attribution.ts).
*   **Links in the credit** have the class `touch-link`. The warning of a preview uses `app-mark` and not `app-warnings`, because tests count the warnings of a page.
*   **`climb` in the address** has the IDs of all chosen climbs, separated by commas. Without a choice it is left out. IDs that are not on the photo are ignored. A new choice replaces the address, without a new entry in the history.
*   **Close** goes back if the router had a page before, and otherwise to `/`. The link to the viewer says so in the state of the history, because this state is still right after going back from a climb.
*   **Added on 2026-12-27:** `app/src/app/shared/element-size.ts` gives the size of an element. The previews and the stage both need it.
*   The list has no line about converted grades, unlike a [list of an area](phase-1e-grade-system-and-units.md#which-grade-is-shown): `≈` marks them, and the recorded grade is on the page of the climb.

### Test data

| File | Content |
|---|---|
| `fixtures/osm/falls-of-lana.json` | The 7 climbs and the crag "The North Overhangs", fetched by ID as [`fixtures/README.md`](../../fixtures/README.md) describes |
| `fixtures/commons/falls-of-lana.json` | A saved file with the answers for the 4 photos in three widths. Three made-up pages are added: a renamed file, an unknown one, and one with an empty list as `extmetadata`. |
| `fixtures/expected/line-distances.json` | Entries such as `{ "points": [[0.1, 0.2], [0.3, 0.4]], "at": [0.2, 0.2], "size": [400, 300], "distance": 24.0 }`. A result may differ by 0.000001. |
| `fixtures/api/` | Two made-up photos with the author "Nobody & Sons" and addresses at `thumb.wikimedia.org` that don't exist. "Long" is on both, so the page of its area, "Made-up Wall", shows the same two. The first has the lines of "Long" and another climb, which share a part, a dotted part and each marker. The second is newer than the last edit of "Long". |
| Second region, in `tests/common/mod.rs` | Made from `import.json` and `openbeta.json` by code: other OSM numbers and UUIDs, positions in the box of Falls of Lana, and its `openbeta_path` |

No photo is committed. The browser tests answer with a made-up image.

### Test cases

**Two regions** (step 1):

| Case | Expected |
|---|---|
| Import A, B, and A again without changes | The rows of `tree_link` and `osm_object` for B did not change |
| Both have data of the same time, and B is imported with a missing object | Only the object of B is gone |
| Areas above both | One row for USA, and from there a path leads down to each region |
| An area above B gets another parent in OpenBeta | The old link is gone, and those of A did not change |
| Import B when A has no tree | Only B has a tree |
| The migration, with rows from before, as in `tests/openbeta.rs` with `run_to` | The links of USA and Kentucky have no region, all others `red-river-gorge` |

**Rules** (step 2). The first four texts are real authors:

| Input of `plain_text` | Expected |
|---|---|
| `<a href="//commons.wikimedia.org/wiki/User:Jvaclavik" title="User:Jvaclavik">Jvaclavik</a>` | `Jvaclavik` |
| `OpenStreetMap user <a class="external text" href="https://commons.wikimedia.org/wiki/User:Blowfish84">Blowfish84</a>` | `OpenStreetMap user Blowfish84` |
| `Boolder Team` | `Boolder Team` |
| `<a href="//commons.wikimedia.org/w/index.php?title=User:Adamfranco&amp;action=edit&amp;redlink=1" class="new">Adamfranco</a>` | `Adamfranco` |
| `A &amp; B`; `&#39;` and `&#x27;`; `a&nbsp;b`; `&unknown;`; `&#0;` | `A & B`; `'`; `a b`; `&unknown;`; `&#0;` |
| `a<br>b`; `a < b`; `x <a href=`; an empty text; `<i></i>` | `a b`; `a < b`; `x`; empty; empty |

| Case | Expected |
|---|---|
| `Attribution` with text; empty; only tags | Used; `Artist` is used; `Artist` is used |
| No author; no license; `javascript:` as `LicenseUrl` | Rejected; rejected; no link |
| Photo newer, older, and as old as the last edit | `true`, `false`, `false` |
| Distance to a line: near its middle, beyond its end, on it, and the same points on an image of another size | In `line-distances.json`. The last one gives another distance. |
| Distance to one point; no points; not a number | The distance; `None`; `None` |
| Tags `wikimedia_commons:10:path`, `:2:path` and `:path` | Order: without a number, 2, 10 |

**Photos** (steps 3 and 4):

| Case | Expected |
|---|---|
| The OSM records of Falls of Lana | 11 rows in `photo_link`, for 4 files |
| A climb loses its line in the next import | Its row is gone |
| The answer for the 4 photos | Stored, with their sizes. No address twice. |
| A renamed file | Stored with the name that OSM uses |
| A file that is unknown now and was stored before; one that was never stored | `missing_since`; no row. Both are in the report. |
| A photo that was gone is there again | `missing_since` is empty |
| An empty list as `extmetadata` | Stored, in the report, and not sent by the server |
| An address on another host; `error`; `continue`; an answer that does not mention one of the files | The import stops, and the database is unchanged |
| A name with a forbidden character | Not asked for, and in the report |
| A region without lines | The message, exit code 0, no request and no `import_run` |
| The API for a climb with two photos, for its area, and for the photo | As the files in `fixtures/api/` |
| `/v1/photos/` with an unknown file, one that is gone, and one without a credit | 404 |
| A climb whose OSM objects are all gone | No photos on its own page, and its line is in no answer |
| The address of a page for `Roviště - El Krakonoš.jpg` and `What? 100%.jpg` | `File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A1.jpg` and `File:What%3F_100%25.jpg` |
| The server starts on a database without the two tables | It stops with the message about an import |

**App** (step 5):

| Case | Expected |
|---|---|
| Climb page with photos; without | "Photos" with the own line highlighted; no section |
| Area page with photos | "Photos" after the lists |
| Photo newer than the climb | The warning on the page of this climb, on that of its area, and in the viewer with the mark in its row. Not on the page of another climb on the photo. |
| Credit; without `license_url` | Two links, and `Nobody & Sons` as text; one link |
| `view.ts`: two fingers, one finger, the limits 1 and 8, the edges, and a photo smaller than the stage | The centre between the fingers stays on the same place of the photo. No empty space next to a photo that is larger than the stage. Centred. |
| `chooseImage`: between two widths; wider than all | The larger of the two; the largest |

**Browser** (`photo.spec.ts`). Each test starts at `/`, because the test server has no page at `/photo`:

| Case | Expected |
|---|---|
| From "Long" to the viewer, and back | Its line is highlighted. Back shows the page of the climb. |
| A tap on a part with one line; on a shared part; more than 24 pixels from every line | One climb; both climbs; no line is highlighted, and the list has all climbs |
| Choose two climbs, open one, and go back | Both are chosen again |
| Tap a line, zoom in with two fingers, and tap the same place of the photo | Both taps choose the same climb |
| A drag that starts on a line | Moves the photo and chooses nothing |
| Zoom in with a pixel ratio of 2 and a window of 412 pixels | A request for a larger image, only after the gesture |
| With the keyboard only | Close, zoom, "Show", each climb, and moving with the arrow keys. Tab stays inside. Escape closes. |
| All images fail; only the larger one fails | The message, and the climbs can be opened; the smaller one stays, without a message |
| Without `beta-core` | Lines are visible, and the list works |
| A window of 320 × 568 pixels, with 7 climbs | The credit is visible. No text is cut off at the side. Every link and button is at least 44 pixels high. |
| All requests of all tests | None reaches Wikimedia |

### Verification Plan

Start with the database of [Phase 1e](phase-1e-grade-system-and-units.md#verification-plan), without deleting it.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI. The build gives no warning about its size. |
| Size of the `.wasm` file | At most 5 KB larger than 68,166 bytes |
| `test:e2e` on Chromium 119 | Passes |
| The migration | Red River Gorge has the same areas and climbs in the API as before, with the same IDs |
| `import:osm` and `import:openbeta` for Falls of Lana | 31 climbs and 4 crags from OSM, 4 areas and 8 climbs from OpenBeta, 1 match. The tree has 11 areas and 38 climbs. 3 of the areas and 1 of the climbs are not placed. |
| `import:commons -- falls-of-lana` | 4 files in 3 requests. All have a complete credit. |
| `import:commons -- red-river-gorge` | Says that no climb has a line, and sends no request |
| Import Red River Gorge again | Falls of Lana is unchanged |
| Start the app | "USA" with Kentucky and Vermont |
| "The Box" | Two photos: "The Box at Lana" and then "North Overhangs base", each with its line highlighted and the credit of Adamfranco |
| Tap on the common part of "The Box" and "The Box (Left)" on "North Overhangs base" | Both are offered |
| Time of the requests for `/v1/areas`, the crag and a photo, 20 times each, with a debug build | At most 200 ms in the median |
| On the phone, with mobile data: open "North Overhangs base" from a climb, zoom in to a single line, move, tap it, and open the climb | Smooth: at most 5% of the frames take longer than 33 ms, measured once with the remote debugger of Chrome. The back gesture of Android leads from the climb to the viewer, and then to the page before it. |
| On the phone: open the page of a climb whose photo was never loaded, without scrolling to it. Switch on airplane mode, then open the viewer | The message about the photo. The list works. |
| The author looks at the four photos in bright daylight | The lines are visible |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the viewer and on a climb page with photos | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts can differ. The author explains every difference.

**Result on 2026-12-27:** everything is as expected, with these differences:

*   **Red River Gorge in the API:** 3,621 of the 3,623 answers of Phase 1e are the same, apart from the new field `photos`. The other two are the page of USA, which now also has Vermont, and the start, which is now USA.
*   **Airplane mode:** the check was done in another order. The photos are near the top of the page of a climb, so they are loaded at once. The page was therefore opened in airplane mode, with the server over the USB cable.
*   **Frames on the phone:** 0 of 443 were slower than 33 ms ([measurements](../research/osm-openbeta-data-coverage.md#the-app)).
*   **The `.wasm` file** has 69,219 bytes, 1,053 more than before.
*   **The two agents** found nothing that blocks. Their open point about HTML lists is [accepted](#the-credit).

### Notes for later steps

File 55 adds these to the build plan:

| Step | Note |
|---|---|
| 11, region packs | Decide where copies of the photos come from and in which size. A pack must carry the credit. Decided in [Phase 2a](phase-2a-region-packs.md#copies-of-the-photos). |
| 12, downloads | The viewer takes the addresses of images from the answer of the server. For a downloaded area, they must lead to files on the phone. Done in [Phase 2b](phase-2b-downloads.md#where-an-answer-comes-from): the reader puts the address of the folder on the phone before their names. |
| 14, filters | "Has topo" needs `photo_link` and `commons_photo`: a photo that can't be shown does not count |
| 19 and 20, drawing | `view.ts` has the calculations for fingers and zoom, and `distance` finds a line. A drawn line should also store the upload time of its photo, so that the warning becomes exact. |
| 23, several routes on a photo | Numbers and colors by grade go into `PhotoLines` |
| 28, dark mode | The colors of lines are chosen for photos and must not change with the mode |
| 34, multi-pitch topos | Lines of single pitches are not read yet |
| First release | The privacy policy must say that photos come from Wikimedia, which sees the IP address |
| Each new region | Run `import:commons` after `import:osm`. If the new region has Font, French or UIAA grades, the check about converted lists is still open. |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
