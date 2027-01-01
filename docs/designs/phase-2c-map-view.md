# Phase 2c: Map View

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2027-01-01
*   **Last updated:** 2027-01-01

--------------------------------------------------------------------------------

## Overview

This design adds a map of all crags and sectors, with roads, footpaths and the climber's own position. Inside a downloaded area it works without a network. It covers step 13 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise), which is [B2](../FEATURES.md#31-browse-and-discover), and the last missing part of [O1](../FEATURES.md#32-offline).

Each page of an area gets a link "Map". The map shows every crag that the app knows, and starts zoomed in on this area. A tap on a crag shows its name, and a second tap opens its page.

**What exists today:** the app shows areas, climbs and photos, from the server or from a [download](phase-2b-downloads.md). Every area and climb has a position, but the app only prints it as text. The server sends an area as a [pack](phase-2a-region-packs.md#the-format-of-a-pack), and copies of its photos as separate files. There are no map tiles anywhere.

To try it, with the database of [Phase 2b](phase-2b-downloads.md#verification-plan), from `app/`:

```sh
npm run db:start
npm run import:map -- red-river-gorge
npm run import:map -- falls-of-lana
npm run server                  # in one terminal
npm start                       # in another one
```

Open `http://localhost:4200`, go to "Red River Gorge", and tap "Map".

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack, inside, reader, `info` file, complete | As in [Phase 2b](phase-2b-downloads.md#overview) |
| Tile | A square piece of the map for one zoom level, as vector data: lines and names, and not a picture. The app draws it. |
| Zoom | 0 shows the whole world in one tile. Each level doubles the detail. Our most detailed tiles have zoom 15, and the app enlarges them up to zoom 18. |
| [PMTiles](https://docs.protomaps.com/pmtiles/) | A format that keeps many tiles in one file, with an index |
| Map file | A PMTiles file with all tiles of one region, from zoom 0 to 15 |
| [Protomaps](https://docs.protomaps.com/basemaps/downloads) | A project that makes a map of the whole world from OpenStreetMap (OSM) each day, as one PMTiles file of 141 GB |
| [MapLibre](https://maplibre.org/maplibre-gl-js/docs/) | The library that draws the map in the app |
| Crag | In this document: every area that has a point on the [map](#which-areas-are-points) |

Steps 1 to 6 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2027-01-01:**

*   **The tiles come from Protomaps, and our own server sends them.** This answers [open question 6](../FEATURES.md#6-open-questions). No provider sees what climbers look at, and there is no price for each user.
*   **A download contains the whole map file of its region.** All downloads in this region share the file.
*   **Each page of an area has a link to the map.** The map shows all crags, and starts zoomed in on this area.
*   **The map already shows the climber's own position,** although [B6](../FEATURES.md#31-browse-and-discover) ("Near me") is step 30. The rest of B6 stays there.

**Smaller decisions in this document:**

*   [The map shows areas and no single climbs](#which-areas-are-points).
*   [The map is always a part of a download](#downloads-with-a-map). It can't be left out.
*   [The position needs no new plugin](#the-own-position).
*   [The names on the map use the fonts of the phone](#drawing-the-map), so no fonts are in the app.
*   [A map file has at most 25 MB](#making-a-map-file).

## The Problem

The app says where a crag is only as two numbers. A climber can't see how crags lie next to each other, where the parking is, or which path leads to the wall. At the crag there is often no network, so the usual map apps show nothing either.

### What the map data has

Measured on 2027-01-01 with the Protomaps build of the same day:

*   **Footpaths, steps, tracks, parking, viewpoints, peaks and cliffs** of the gorge are in the tiles.
*   **All tiles of a region are small.** The cut has a margin of 0.1 degrees around the box of the [import](phase-1f-topo-viewer.md#two-regions), which is about 10 km:

| Region | Tiles | Size |
|---|---|---|
| Red River Gorge | 7,700 | 10.4 MB |
| Falls of Lana | 969 | 3.1 MB |
| For comparison: San Francisco Bay, 0.8 by 0.8 degrees, without a margin | 9,277 | 136 MB |

*   **No extra file is necessary for the surroundings.** The tiles of low zooms cover large parts of the world, so both map files show the whole east of the USA when the climber zooms out.

### What can go wrong

*   **The app requests tiles from `tile.openstreetmap.org`,** which [forbids this](../FEATURES.md#23-data-strategy) for offline use.
*   **A climber relies on the map at the crag, but it was never downloaded.**
*   **A point is in the wrong place,** for example in the middle of a whole region.
*   **The downloads from before this step stop working** because their description changes.
*   **The start of the app gets slower,** because the map library is larger than the whole app today.
*   **The position of the climber reaches someone else.**

## Goals

1.  **The map shows all crags of the database,** and starts with those of the chosen area on the screen.
2.  **In airplane mode, a complete download shows its map down to zoom 15,** with its crags and the own position.
3.  **The size of the map is in the question before the download.**
4.  **The app sends the position of the climber to nobody.** No request goes to a server other than ours.
5.  **Downloads from before this step keep working.** The app says that they have no map yet.
6.  **The start of the app gets at most 20 ms slower,** and the map library is loaded only for the map.
7.  **The attribution is always visible on the page of the map.**
8.  **The map appears at most 1.5 s after the tap,** from a download on the phone.

## Non-Goals

*   **"Near me", directions and the start at the own position** ([B6 and O6](../FEATURES.md#31-browse-and-discover), step 30).
*   **Single climbs on the map.** OpenBeta gives a climb the position of its crag, so most points would be in a wrong place.
*   **Outlines of areas.** The database has only [their centre](phase-1a-osm-import.md#non-goals).
*   **Contour lines, shading of hills and satellite images.** [Mapterhorn](https://mapterhorn.com/) has open heights in the same file format, so they can be added later.
*   **Search and filters on the map** ([step 14](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)) and **dark colors** ([step 28](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp)).
*   **Loading only the tiles that changed** ([O3](../FEATURES.md#32-offline), step 29).
*   **Maps for regions near large cities.** They need a smaller cut for each area, see [Alternative B](#alternative-b-a-cut-for-each-area).

## Technical Plan (Architecture)

```text
 Protomaps (once for each region)
        |  import:map cuts out the region
        v
 data/maps/<name>.pmtiles  +  table map_file
        |                          |
        |  /v1/maps/<name>         |  /v1/map: all crags and map files
        |                          |  /v1/packs/<id>: also names the map files of the area
        v                          v
 +---------------------------- App ------------------------------+
 | Page "Map" --> MapData: crags and files,                      |
 |    |           from Downloads first, then from the server     |
 |    +---------> MapView: MapLibre, points, own position        |
 |                   |  asks for each tile                       |
 |                   v                                           |
 |                MapTiles --> file on the phone, or else the    |
 |                             server, a few tiles at a time      |
 +---------------------------------------------------------------+
```

### Making a map file

`npm run import:map -- <region>` does this:

1.  **Find the newest build** in the [list of Protomaps](https://build-metadata.protomaps.dev/builds.json). Its version must start with `4.`, because the style in the app needs this [version of the tiles](https://docs.protomaps.com/basemaps/downloads).
2.  **Cut out the region** with the official tool, [`pmtiles extract`](https://docs.protomaps.com/pmtiles/cli#extract), in Docker. It loads only the needed parts of the large file: 6.9 MB for a cut of 6.6 MB. The Docker image is pinned by its SHA-256 value, as the one of the database.
3.  **Check the result:** it is a PMTiles file with vector tiles, zoom 0 to 15 and the expected box. It has at most 25 MB, because the phone [reads the whole file](#tiles-on-the-screen).
4.  **Name it after its content,** `<SHA-256>.pmtiles`, and move it to `data/maps/`. So a file never changes, as with the [copies of photos](phase-2a-region-packs.md#copies-of-the-photos).
5.  **Write its row** in the table `map_file`: the region, the name, the size, the box, and the time of the OSM data. Then delete the file that the row named before.

Protomaps asks not to use its builds [directly in an app](https://docs.protomaps.com/basemaps/downloads), and to copy them instead. This is what the import does. Running it again updates the map, and nothing does this by itself.

### Which areas are points

An area is a crag on the map if **at least one climb is sorted directly into it, and it has a position.** These are 252 of the 314 areas.

*   **Areas that only contain other areas have no point,** such as "Northern Gorge". Their position is only a centre.
*   **A climb that is [not sorted](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core) does not count.** Otherwise "Red River Gorge" and "Lake Dunmore/Falls of Lana" would be points in the middle of their regions, because such climbs are directly in them.
*   **The position is the one in the lists of areas today:** that of the first record that has one. For 93 areas both sources have a position. In 12 cases these are more than 200 m apart, and at most 685 m. The page of the area shows both.
*   **The rule is in `beta-pack`,** and the server and the reader call the same function. It also counts the climbs, so the rule for counting does not get a third version.

For each crag, the answer has the same fields as an entry in a list of areas, and **the IDs of all areas above it**. With these, the map finds the crags of the chosen area without another request.

### The requests

| Request | Answer |
|---|---|
| `GET /v1/map` | All crags, and all map files with their boxes |
| `GET /v1/maps/<name>` | A map file, or the parts that the header `Range` asks for. 404 if `map_file` does not have this name. |
| `GET /v1/packs/<id>` | As today, and also the map files of the area |

*   **A map file belongs to an area** if an object of something inside is in the box of the file. So Kentucky gets one file, and USA both.
*   **The format of a pack [stays 1](phase-2a-region-packs.md#if-the-app-and-the-server-have-different-versions):** an older reader ignores the new field, and misses no warning.
*   `/v1/map` is compressed like a pack, because the IDs repeat.
*   All crags in one answer are fine for some thousand of them. With more regions, the app would have to ask for a part of the map, see the [notes](#notes-for-later-steps).

### Where the crags come from

The page combines two sources, and draws what it has:

1.  **The crags of all downloads** are known at once. They are in the `info` files, so no pack has to be opened.
2.  **The crags of the server** are added when they arrive. A crag that is also in a download is taken from there, because its page [comes from there](phase-2b-downloads.md#where-an-answer-comes-from) too. Of several downloads, the newest counts.

*   **Without an answer of the server,** the map shows the crags of the downloads and says: "Can't reach the server. The map shows only your downloads."
*   **Without an answer and without downloads,** the page shows the usual error with "Try again".

**The first view** has all crags of the chosen area on the screen, but is not closer than zoom 15. If the area is not among the downloads, the map waits for the server. If the area has no crag, the map shows all crags.

### Tiles on the screen

MapLibre asks our code for each tile. The code looks for a file that has it, first on the phone and then on the server. All files have the same tiles where they overlap, except for their age.

*   **A file on the phone is read as a whole,** as a `Blob`, which took 33 ms for 6.6 MB. Reading only parts is not possible: Capacitor answers such a request with everything from the start of the part to the [end of the file](#what-we-have-already-tried).
*   **A file on the server is read in parts.** The library [`pmtiles`](https://docs.protomaps.com/pmtiles/maplibre) does this for both cases.
*   **Outside of all files the map is grey.** The margin of 10 km keeps the edge away from the crags.

### Drawing the map

*   **The style is the light one of [`@protomaps/basemaps`](https://docs.protomaps.com/basemaps/flavors),** with two changes. Cliffs get a line, which the style leaves out. Footpaths get a darker, dashed line, because they are hard to see in the original.
*   **Names are in English if OSM has an English name,** and otherwise as recorded. They are drawn with the [fonts of the phone](https://maplibre.org/maplibre-style-spec/glyphs/).
*   **The symbols of the style** are two small images in the app, 45 KB together. There is none for parking, so a "P" is drawn as text.
*   **Crags that are close together are one circle with their number.** A tap on it zooms in. From zoom 15 on, each crag has its own point.
*   **The map can't be rotated or tilted.** North is always up.

### What the climber sees

**On the page of an area:** a link "Map", below the warnings and above the download.

**The page "Map":**

```text
+----------------------------------+
| Beta Bank    Downloads  Settings |
| Map                              |
| +------------------------------+ |
| |                          [+] | |
| |     (4)                  [-] | |
| |           o Long Wall    [o] | |  <- own position
| |    (2)                       | |
| |  |---- 500 m ----|           | |
| +------------------------------+ |
| Long Wall                      > |  <- after a tap on a point
| 61 climbs                        |
| Map: © OpenStreetMap, Protomaps  |
| Data from © OpenStreetMap ...    |
+----------------------------------+
```

*   **A tap on a point** shows the crag in a list below the map, as in the lists of areas: its name, the number of climbs, and the mark for hazards. If several points are within 22 pixels of the tap, all are in the list. "The Box" and "Main Crag" have the same position, for example.
*   **A crag from a download also shows the [date of the download](phase-2b-downloads.md#what-the-climber-sees),** because its mark for hazards can be old.
*   **Another tap opens the page of the crag.** The back button leads to the same view of the map.
*   **The scale** uses metres or feet, as chosen in the [settings](phase-1e-grade-system-and-units.md#the-settings-page).
*   **For screen readers,** the map has the label "Map of the crags. All crags are also in the lists of areas." The points themselves can't be reached with the keyboard. The list below the map can, and is announced.
*   **If the phone can't draw the map,** the page says: "This device can't show the map."
*   **If a downloaded area has no map,** the page of the map says: "Your download of Kentucky has no map yet. Update it."

### The own position

The button with the dot asks for the position. Android then asks the climber for the permission, only once. The map moves to the position, shows a blue dot with a circle for its accuracy, and follows the climber until they move the map.

*   **No plugin is necessary.** The WebView has the [Geolocation API](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) of browsers, and Capacitor already shows the question of Android. Only the permissions are missing in the manifest. MapLibre has the [button and the dot](https://maplibre.org/maplibre-gl-js/docs/API/classes/GeolocateControl/). So the same code works in a browser.
*   **It works in airplane mode,** because GPS needs no network.
*   **The position stays on the phone.** It is never stored, and no request contains it. Our server can only see which tiles are loaded. Inside a download it does not see that either.
*   **The app stops asking for the position** when the climber leaves the page of the map.

| Problem | The app shows |
|---|---|
| The climber does not allow it | "Beta Bank may not use your location. You can allow it in the settings of your phone." |
| No position after 30 s: no view of the sky, the location of the phone is off, or only the approximate location is allowed | "Your position is not known yet. Check that the location of your phone is on, and that Beta Bank may use the precise location." It goes away when a position arrives. |
| The position is outside of all map files | The dot on the grey map, without a message |

### Downloads with a map

*   **The question** names the map: "Map and 4 photos, 10.2 MB. Nothing is saved yet." Kentucky, which had no question until now, gets one: "Map, 10.4 MB."
*   **The map is loaded before the photos,** because it is useful for the whole area.
*   **A download without its map is not complete:** "Download not complete: the map and 2 photos are missing". "Continue" loads the rest, as before.
*   **Downloads in the same region share the file.** The second one needs no map any more. The file is deleted with the last download that needs it.
*   **An update loads the map again only if it changed.** Because the name comes from the content, the app sees this without loading it.

```text
downloads/
├── images/<name>
├── maps/<name>              new: each map file once, for all downloads
└── <ID of the area>/
    ├── info-<time>.json     now also has the crags and the map files
    └── pack-<time>.json
```

**Downloads from before this step** have `info` files without crags. The app makes each one again from the stored pack, [without a network](phase-2b-downloads.md#notes-for-later-steps): it writes a new `info` file with the same date, and then deletes the old one. This happens once, after the start of the app, and no page waits for it. If it fails, the old file stays and keeps working. The old pack names no map file, so the page of the area says: "This download has no map yet.", with "Update".

### What we have already tried

On 2027-01-01, with the database of [Phase 2b](phase-2b-downloads.md#verification-plan), MapLibre 6.23.1, `pmtiles` 4.5.0 and `@protomaps/basemaps` 5.7.2:

| What | Result |
|---|---|
| Cutting out both regions with `pmtiles extract` in Docker, started by a script as in `db.mjs` | 8.6 s and 6.2 s. A build that does not exist gives exit code 1. |
| A page with both map files from another port, and our crags as points, in the current Chromium and in Chromium 119 | The first view is complete after 0.2 to 0.7 s. No request goes to another server. Requests for parts need no extra request for permission (CORS). |
| The map without fonts in the app | All names appear, in the browser and on Android |
| The map without the symbols of the style | Works, with warnings in the console. With the symbols there are none. |
| Chromium of the browser tests, without special options | Draws the map |
| The map library in a production build of our app | 993 KB in a file of its own, loaded only with its page. Its worker is another file with 507 KB. |
| **On the emulator** (Android API 37, WebView 145), inside our app: | |
| Writing 6.6 MB with the plugin for files | 0.4 s |
| Asking the local address for a part of a file | Status 206 and the right start, but all bytes up to the end of the file |
| Reading the whole file as a `Blob` | 33 to 36 ms |
| The map from this `Blob` | The first view after 0.7 s. 10 of 259 frames were slower than 33 ms while the map flew to another place, the slowest 50 ms. |
| The position, with permission; the same in airplane mode | After 5.0 s; after 4.6 s |
| The position without permission | An error at once, with code 1 |
| The position with the location of the phone off; with only the approximate location | A timeout, code 3, in both cases |
| `navigator.permissions.query` | Always says "prompt", also after the permission was given. So the app must not use it. |

**Not tried:**

*   **A real phone.** [Step 6](#order-of-work) does it, also GPS outside.
*   **A map file larger than 6.6 MB on a phone.** Step 6 uses 10.4 MB. The limit of 25 MB is an estimate.
*   **`import:map` on Linux.** Docker may create the file as another user there. The import must still be able to rename it, because it owns the folder.
*   **The approximate location on a real phone.** It can give a position from the network there, with a large circle.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | Which areas are crags, which map files belong to an area, and the header of a map file |
| Database | The import of a map file, and the three requests. `check:packs` compares the crags of the packs with those of the server. |
| Angular | The combined crags, the tiles, the downloads, and the page with a stand-in for MapLibre, because the test environment has no WebGL |
| Browser | The real map in Chromium with a small map file from `fixtures/map/`, online and from a download, and the position with a [made-up place](https://playwright.dev/docs/emulation#geolocation) |
| By hand | On the phone: GPS, airplane mode, two fingers, and the questions of Android |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| Protomaps stops its free builds | `import:map` finds no build | The stored files keep working. The [tool that makes them](https://docs.protomaps.com/basemaps/build) is open source, so we can build the tiles ourselves. |
| A new version of the tiles does not fit the style | The import accepts only version 4 | Update `@protomaps/basemaps` together with the import |
| The map is old: a path or a road has changed | The page shows the date of the map data | Run `import:map` again. Nobody is reminded. |
| A new region is too large for the phone | The import stops above 25 MB | A smaller box, or [Alternative B](#alternative-b-a-cut-for-each-area) |
| A climber downloads only one crag and gets 10.4 MB | The question shows the size | Accepted by the author |
| A climber follows a path that does not exist, or a point that is up to some hundred metres wrong | Not detected | The page of the area shows the positions of both sources |
| The download has an old ID of a crag, and the server a new one: two points | Not detected | Accepted: both lead to the right page. An update of the download ends it. |
| A new map file replaces one while someone looks at the map | Tiles are missing, and the map stays grey there | Accepted: opening the page again helps |
| Following the position uses much battery | Not detected | It ends when the page is left. The climber can turn it off with the same button. |
| The map library gets too large, or is not maintained any more | The size in the [Verification Plan](#verification-plan) | Only the file `map-view.ts` uses it |
| The phone has too little graphics memory and the map disappears | MapLibre reports the lost context | The library restores the map by itself. If it can't, the page says that the device can't show the map. |

## Alternatives Considered

### Alternative A: A commercial provider

*   **Pros**: Always up to date, and no files of our own.
*   **Cons**: A price once the app has users, and limits: [Stadia Maps](https://docs.stadiamaps.com/tutorials/offline-maps-with-flutter-maplibre-gl) allows 100 MB on each phone. [Thunderforest](https://www.thunderforest.com/terms/) allows offline use, but no copies on our server. The provider sees where climbers look.
*   **Reason for Rejection**: Rejected by the author.

### Alternative B: A cut for each area

*   **Pros**: With 5 km around each crag, about 1.5 MB for one crag, and 3.7 MB for all of Red River Gorge. It also works near large cities.
*   **Cons**: The server must read and write PMTiles files. Overlapping downloads store the same tiles twice.
*   **Reason for Rejection**: Rejected by the author for now. The pack names its map files, so the server can later name smaller ones without a change in the app.

### Alternative C: Our own tiles from OSM extracts

*   **Pros**: We choose what is in them, for example more kinds of paths.
*   **Cons**: A build step with much more memory and time for each region.
*   **Reason for Rejection**: Rejected by the author. The tiles of Protomaps have all that this step needs.

### Alternative D: The server sends single tiles

*   **Pros**: Each tile has a simple address, and the app needs no PMTiles library online.
*   **Cons**: The server needs a PMTiles library, and the app still needs its own for downloads.
*   **Reason for Rejection**: With the same file on the server and on the phone, the app has one way to read tiles.

### Alternative E: The plugin `@capacitor/geolocation`

*   **Pros**: It can tell apart why there is no position, and ask for the permission again.
*   **Cons**: One more plugin, and the button of MapLibre could not use it.
*   **Reason for Rejection**: The WebView can already do all that this step needs. Step 30 can add it.

### Alternative F: The crags are tiles too

*   **Pros**: Works for any number of crags.
*   **Cons**: The tiles would have to be made again after each import, and the crags of a pack would be there twice.
*   **Reason for Rejection**: 252 points are few.

## Detailed Implementation Plan

### Order of work

1.  **Map files on the server** (files 1 to 13). `check:rust` and `test:db` pass, and `import:map` works for both regions.
2.  **Crags and map files in the answers** (files 14 to 25). `check:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test` and `check:packs` pass.
3.  **Downloads with a map** (files 26 to 33). `lint`, `test`, `build` and `test:e2e` pass.
4.  **The page "Map"** (files 34 to 50). The same checks pass, also on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
5.  **The own position** (files 51 to 53). The same checks pass, and `android:apk`.
6.  **Phone and documentation** (files 54 to 62): the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them.

**New dependencies:**

| Package | Version | License | For |
|---|---|---|---|
| [`maplibre-gl`](https://www.npmjs.com/package/maplibre-gl) | `~6.23.1` | BSD-3-Clause | The map |
| [`pmtiles`](https://www.npmjs.com/package/pmtiles) | `~4.5.0` | BSD-3-Clause | Reading map files in the app |
| [`@protomaps/basemaps`](https://www.npmjs.com/package/@protomaps/basemaps) | `~5.7.2` | BSD-3-Clause | The style |
| [`tower-http`](https://crates.io/crates/tower-http), with only `fs` | `0.7` | MIT | Sending parts of a file |
| [`protomaps/go-pmtiles`](https://hub.docker.com/r/protomaps/go-pmtiles) | The digest [below](#the-import) | BSD-3-Clause | Cutting out a region. Not a part of the app or the server. |

`flate2`, which the server already uses, is also needed in `beta-ingest`. The license notices of all packages in the app are a [task before the first release](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features).

### Target Files to Create/Modify

#### Step 1: Map files on the server

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-ingest/migrations/0008_maps.sql` | Create | [The table `map_file`](#the-table) |
| 2 | `crates/beta-ingest/src/map.rs` | Create | [The import](#the-import): finds the build, runs the tool, checks the file and stores it |
| 3 | `crates/beta-ingest/src/region.rs` | Modify | `Region::map_box`: the box with a margin of 0.1 degrees |
| 4 | `crates/beta-ingest/src/main.rs`, `lib.rs`, `Cargo.toml` | Modify | The command `map <region> [--file <map file>]`. `--file` imports an existing file, without Docker. |
| 5 | `crates/beta-db/src/map.rs`, `lib.rs` | Create, modify | `map_files`: all rows. `is_map_file`: whether a row has this name. |
| 6 | `crates/beta-pack/src/map.rs`, `lib.rs` | Create, modify | `MapRow`, and the check of names |
| 7 | `crates/beta-server/src/maps.rs` | Create | `/v1/maps/{name}` |
| 8 | `crates/beta-server/src/lib.rs`, `main.rs`, `Cargo.toml` | Modify | The route, and the folder from `BETA_MAPS`. `check` asks for the newest table, which is now `map_file`. |
| 9 | `app/scripts/db.mjs`, `app/package.json` | Modify | `import:map`, and the variables `BETA_MAPS` and `BETA_PMTILES_IMAGE` |
| 10 | `fixtures/map/made-up-wall.pmtiles` | Create | [A small map file](#test-data) |
| 11 | `fixtures/README.md` | Modify | Its source and license |
| 12 | `crates/beta-ingest/tests/map.rs` | Create | The [cases of the import](#test-cases) |
| 13 | `crates/beta-server/tests/maps.rs` | Create | The cases of the request |

#### Step 2: Crags and map files in the answers

| # | File | Action | What |
|---|---|---|---|
| 14 | `crates/beta-pack/src/map.rs` | Modify | [`crags` and `maps_of`](#the-rules-in-beta-pack) |
| 15 | `crates/beta-pack/src/json.rs`, `answer.rs` | Modify | The answer of `/v1/map` |
| 16 | `crates/beta-pack/src/format.rs` | Modify | The field `maps` of a pack |
| 17 | `crates/beta-pack/src/reader.rs` | Modify | `contents` also has `crags` and `maps` |
| 18 | `crates/beta-db/src/tree.rs` | Modify | `whole_tree`: all links with the kind of the child |
| 19 | `crates/beta-db/src/pack.rs` | Modify | Fills `maps` |
| 20 | `crates/beta-server/src/maps.rs`, `packs.rs`, `lib.rs` | Modify | `/v1/map`. The function that compresses an answer is shared with packs. |
| 21 | `crates/beta-server/tests/maps.rs`, `packs.rs`, `shared/mod.rs` | Modify | The [cases](#test-cases), and `fixtures/api/map.json` |
| 22 | `fixtures/api/map.json`, `pack.json` | Create, modify | Written by the test of the server |
| 23 | `app/wasm-tests/pack.test.mjs` | Modify | The crags and map files of `pack.json` |
| 24 | `app/scripts/check-packs.mjs` | Modify | Compares the crags of each pack with those of `/v1/map` |
| 25 | `app/src/app/core/api-types.ts` | Modify | `MapAnswer`, `CragEntry` and `MapFile` |

#### Step 3: Downloads with a map

| # | File | Action | What |
|---|---|---|---|
| 26 | `app/src/app/core/downloads.ts`, `downloads.spec.ts` | Modify | [Map files, and version 2 of the `info` file](#the-downloads) |
| 27 | `app/src/app/core/device-files.ts`, `device-files.spec.ts` | Modify | `readBlob`, from the local address |
| 28 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | `mapFile`: loads a whole map file, with the limits of `image` |
| 29 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | The [texts](#downloads-with-a-map) with the map |
| 30 | `app/src/app/shared/download-area.ts`, `download-progress.ts`, `download-row.ts`, with their `.spec.ts` | Modify | Use these texts. The state "no map yet". |
| 31 | `app/src/app/testing.ts` | Modify | The stand-ins know map files |
| 32 | `app/e2e/server.ts`, `device.ts` | Modify | Send the map file from `fixtures/map/`, also in parts |
| 33 | `app/e2e/downloads.spec.ts` | Modify | The new texts and sizes |

#### Step 4: The page "Map"

| # | File | Action | What |
|---|---|---|---|
| 34 | `app/package.json`, `app/package-lock.json` | Modify | The three packages |
| 35 | `app/angular.json` | Modify | The worker and the styles of MapLibre go to `map/` |
| 36 | `app/public/map/light.json`, `light.png`, `light@2x.json`, `light@2x.png`, `LICENSE.txt` | Create | The [symbols](https://github.com/protomaps/basemaps-assets), with the MIT license of their [source](https://github.com/tangrams/icons/blob/master/LICENSE.md) |
| 37 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | `map()` and `mapFileUrl(name)` |
| 38 | `app/src/app/map/map-data.ts`, `map-data.spec.ts` | Create | [`MapData`](#the-services): the combined crags and files |
| 39 | `app/src/app/map/map-tiles.ts`, `map-tiles.spec.ts` | Create | [`MapTiles`](#the-services): the only file that uses `pmtiles` |
| 40 | `app/src/app/map/map-style.ts`, `map-style.spec.ts` | Create | [The style](#drawing-the-map) |
| 41 | `app/src/app/map/map-view.ts` | Create | [`MapView`](#the-services): the only file that uses `maplibre-gl` |
| 42 | `app/src/app/pages/map.ts`, `map.html`, `map.scss`, `map.spec.ts` | Create | [The page](#what-the-climber-sees) |
| 43 | `app/src/app/app.routes.ts` | Modify | `/map?area=<ID>` |
| 44 | `app/src/app/pages/area.html`, `area.spec.ts` | Modify | The link "Map" |
| 45 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Modify | `what` can be `'map'` |
| 46 | `app/src/app/testing.ts` | Modify | A stand-in for `MapView` |
| 47 | `app/eslint.config.js` | Modify | Each of the two libraries may be imported only in its own file |
| 48 | `app/e2e/map.spec.ts` | Create | The [cases for the browser](#test-cases) |
| 49 | `app/e2e/wasm-loads.spec.ts` | Modify | The start of the app does not load the map library |
| 50 | `app/e2e/server.ts` | Modify | Answers `/v1/map` with `fixtures/api/map.json` |

#### Step 5: The own position

| # | File | Action | What |
|---|---|---|---|
| 51 | `app/src/app/map/map-view.ts`, `app/src/app/pages/map.ts`, `map.html`, `map.spec.ts` | Modify | [The button and the messages](#the-own-position) |
| 52 | `app/android/app/src/main/AndroidManifest.xml` | Modify | [The permissions](#the-permissions) |
| 53 | `app/e2e/map.spec.ts` | Modify | The cases with a made-up place |

#### Step 6: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 54 | [`README.md`](../../README.md) | Modify | The status, `import:map`, the two requests, and the map in the check on Android |
| 55 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status and the command |
| 56 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§2.3](../FEATURES.md#23-data-strategy), point 7: Protomaps. [§3.1](../FEATURES.md#31-browse-and-discover) and [§3.2](../FEATURES.md#32-offline): B2 and O1 work. [§4](../FEATURES.md#4-architecture-overview): the map files. [Open question 6](../FEATURES.md#6-open-questions) is decided. |
| 57 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 13 with a link in place of its notes, no "decision needed" above it, and the [notes for later steps](#notes-for-later-steps) |
| 58 | [Phase 2a](phase-2a-region-packs.md#notes-for-later-steps) and [Phase 2b](phase-2b-downloads.md#notes-for-later-steps) | Modify | Links to this design in their notes for step 13 |
| 59 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements |
| 60 | `.claude/rules/angular.md` | Modify | Only `MapView` uses MapLibre, and only `MapTiles` uses `pmtiles`. Map files on the phone are read as a whole. The position is never stored or sent. |
| 61 | `.claude/rules/data-licensing.md` | Modify | Map files come only from `import:map`. Every map shows "© OpenStreetMap". |
| 62 | [`.claude/agents/licensing-reviewer.md`](../../.claude/agents/licensing-reviewer.md) | Modify | The same check for map files |

### Component details

#### The table

```sql
-- One map file for each region. The file is in the folder BETA_MAPS.
CREATE TABLE map_file (
    region      text PRIMARY KEY,
    -- The SHA-256 value of the content, with the ending .pmtiles.
    name        text NOT NULL UNIQUE,
    bytes       integer NOT NULL CHECK (bytes > 0),
    south       double precision NOT NULL,
    west        double precision NOT NULL,
    north       double precision NOT NULL,
    east        double precision NOT NULL,
    -- Of the OSM data in it.
    data_time   timestamptz NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now()
);
```

#### The import

```rust
// map.rs of beta-ingest
/// Above this, a phone may not be able to read the file as a whole.
const MAX_BYTES: u64 = 25_000_000;

/// What the import needs from the start of a PMTiles file.
pub struct Header { pub min_zoom: u8, pub max_zoom: u8, pub south: f64, pub west: f64, pub north: f64, pub east: f64, pub data_time: String }

/// Fails if this is not a PMTiles file of version 3 with compressed vector tiles.
pub fn read_header(file: &[u8]) -> Result<Header, Error>;
/// The address of the newest build with version 4, from the text of `builds.json`.
pub fn newest_build(builds: &str) -> Result<String, Error>;
/// Names the file after its content, moves it into the folder, writes the row, and deletes
/// the file that the row named before.
pub async fn store(pool: &PgPool, region: &Region, file: &Path, folder: &Path) -> Result<Stored, Error>;
```

*   **The [header](https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md) has 127 bytes:** the text `PMTiles` and the version 3 in bytes 0 to 7, the compression of the tiles in byte 98 (2 is gzip), the type in byte 99 (1 is vector), the zooms in bytes 100 and 101, and the box from byte 102 on, as four `i32` with 7 digits after the point, in the order west, south, east, north.
*   **`data_time`** is `planetiler:osm:osmosisreplicationtime` in the metadata of the file, which is JSON compressed with gzip. Bytes 24 to 39 of the header say where it is: its start and its length, as two `u64`.
*   **The tool:**

```sh
docker run --rm --volume <folder>:/out <BETA_PMTILES_IMAGE> \
  extract https://build.protomaps.com/<key> /out/<region>.part --bbox=<west>,<south>,<east>,<north>
```

*   `package.json` has the image in `config`, as that of the database: `protomaps/go-pmtiles@sha256:06574f01f55a78f78f887bc7ebf729a5c093c0d6e17d9876300cfcb0758b59d3`, which is version 1.31.2.
*   **Order:** the new file is in the folder before the row names it, and the old file is deleted last. If deleting fails, because the server reads the file on Windows, the import only reports it.
*   **A `.part` file from an import that was interrupted** is deleted at the next start.
*   The command checks zoom 0 to 15 and the box. `store` and `read_header` don't, so that the tests can use the [small file](#test-data).

#### Sending a map file

*   `/v1/maps/{name}` first asks the database for the name, as [`/v1/images/`](phase-2a-region-packs.md#the-requests). Any other name never reaches the file system. Then `ServeFile` of `tower-http` answers, with 206 for a part.
*   The answer has `Cache-Control: public, max-age=31536000, immutable`, because a file never changes, and the type `application/vnd.pmtiles`. It is not compressed: the tiles already are.
*   If the row exists and the file does not, the answer is 500, as for images.

#### The rules in `beta-pack`

```rust
// map.rs of beta-pack
/// A map file, in the answer of `/v1/map` and in a pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MapRow {
    pub name: String, pub bytes: u32,
    pub south: f64, pub west: f64, pub north: f64, pub east: f64,
    pub data_time: String,
}

/// Every area with a position and with a climb that is sorted directly into it. By ID.
pub fn crags<'a>(
    children: &BTreeMap<Uuid, Vec<Child>>,
    parents: &BTreeMap<Uuid, Vec<(Option<Uuid>, bool)>>,
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
) -> Vec<CragEntry<'a>>;

/// The files whose box has a position of an object of something inside.
pub fn maps_of(pack: &Pack, maps: &[MapRow]) -> Vec<MapRow>;

/// 64 hexadecimal digits in lower case, and `.pmtiles`.
pub fn is_map_name(name: &str) -> bool;

// json.rs
#[derive(Serialize)]
pub struct CragEntry<'a> {
    #[serde(flatten)]
    area: AreaEntry<'a>,
    /// All areas above, each once. Sorted.
    above: Vec<Uuid>,
}
```

*   **The server makes `children` and `parents` from `whole_tree`,** which is one query: 3,622 rows in about 1 ms. The reader already has both.
*   `climb_count` counts at any depth, and a climb in two areas once. `Reader::climb_counts` moves here, so that both use it.
*   `first_climbs` is always empty. It would need all climbs.
*   `is_placed` is that of the page of the area (`tree::above`).
*   Loops end, as everywhere in the tree: each area is visited once.
*   **In a pack,** `maps` is `Option<Vec<MapRow>>` with `#[serde(default)]`. `None` means that the pack is older than this step, and an empty list that there is no map file for the area. The reader drops files whose name is not valid, because the app uses it as the name of a file.
*   **`Contents`** gets `crags: Vec<CragEntry>` and `maps: Option<Vec<MapRow>>`.
*   The answer of `/v1/map` is `{ license, attribution, crags, maps }`.

#### The downloads

```ts
// downloads.ts
export interface Contents extends Answer {
  // …as before, and:
  /** Empty in an `info` file of version 1, until it is made again. */
  readonly crags: readonly CragEntry[];
  /** `null` if the pack is older than the maps. */
  readonly maps: readonly MapFile[] | null;
}
export interface Download {
  // …as before, but `missing` tells maps and photos apart:
  readonly missing: { readonly photos: number; readonly maps: number; readonly bytes: number };
  /** The pack does not say which map it needs. An update helps. */
  readonly isWithoutMap: boolean;
}
export class Downloads {
  /** The content of a map file on the phone. */
  openMap(name: string): Promise<Blob>;
  /** Those that are on the phone. */
  readonly mapFiles: Signal<readonly MapFile[]>;
}
```

*   **Images and map files are handled by the same code:** a list of files, each with its folder, name, size and the request for it. The size and the SHA-256 value are checked for both.
*   **`INFO_VERSION` is 2.** `readInfo` accepts 1 and 2. For version 1 it adds `crags: []` and `maps: null`.
*   **Making an `info` file again** happens in `load`, after the list is known and before the clean-up. For each download with version 1 and a pack that can be read: read the pack, ask the reader for `contents`, write `info-<time>.json` with a higher `<time>` and the same `downloaded_at` and `pack`, use it, and delete the old one. This is the order of an [update](phase-2b-downloads.md#files-on-the-phone), so at each moment one whole `info` file is there.
*   `start` and `remove` already wait for all of `load`.
*   **The clean-up** also covers `maps/`. Its rule stays: if an `info` file can't be read, nothing is removed.
*   `Activity` has `photos` and `maps` in place of `count`.

#### The services

```ts
// map-data.ts
export interface Crag extends CragEntry {
  /** The date of the download it is from, or `null` if it is from the server. */
  readonly downloadedAt: string | null;
}
@Service() export class MapData {
  /** Call it in an injection context. */
  load(): {
    readonly crags: Signal<readonly Crag[]>;
    /** Those on the phone first. */
    readonly files: Signal<readonly MapSource[]>;
    readonly resource: HttpResourceRef<MapAnswer | undefined>;
  };
}
export interface MapSource extends MapFile { readonly isOnPhone: boolean }

// map-tiles.ts
@Service() export class MapTiles {
  /** Keeps the files that are already open. */
  use(files: readonly MapSource[]): void;
  /** `undefined` if no file has it. A file that fails is skipped. */
  tile(zoom: number, x: number, y: number): Promise<ArrayBuffer | undefined>;
  /** Closes all files. */
  clear(): void;
}

// map-view.ts
export interface View { readonly latitude: number; readonly longitude: number; readonly zoom: number }
export interface MapViewOptions {
  readonly container: HTMLElement;
  /** A place, or the crags that must be on the screen. */
  readonly start: View | readonly Crag[];
  readonly unit: 'm' | 'ft';
  readonly tile: MapTiles['tile'];
  readonly chosen: (ids: readonly string[]) => void;
  readonly moved: (view: View) => void;
  readonly failed: (problem: 'no map' | 'not allowed' | 'no position') => void;
  readonly located: () => void;
}
/** Loads MapLibre and draws the map. Tests provide a fake one. */
export const MAP_VIEW: InjectionToken<(options: MapViewOptions) => Promise<MapViewApi>>;
export interface MapViewApi {
  setCrags(crags: readonly Crag[]): void;
  /** New files are there, so tiles that were missing can be loaded. */
  reloadTiles(): void;
  remove(): void;
}
```

*   **`MapTiles`** gives `pmtiles` a source of its own for a file on the phone, which cuts parts out of the `Blob`. For the server it uses `FetchSource`. Only files whose box touches the tile are asked. Below zoom 8, each file has tiles that reach far beyond its box, so there every file is asked until one has the tile.
*   **MapLibre gets the tiles through `addProtocol`,** with addresses such as `beta://12/1096/1580`. A missing tile is an empty `ArrayBuffer`, which draws nothing.
*   **The worker:** `setWorkerUrl` with `map/maplibre-gl-worker.mjs`, from `document.baseURI`, as for the WASM packages. The styles of MapLibre have 71 KB, more than the limit for a component. So `map-view.ts` adds them as a `<link>` when it starts.
*   **Options of the map:** `attributionControl: false`, because the page has the attribution below the map, `dragRotate: false`, `pitchWithRotate: false`, `maxZoom: 18`, and no rotation with two fingers or the keyboard.
*   **Points:** a source of the type `geojson` with `cluster: true`, `clusterRadius: 40` and `clusterMaxZoom: 14`.
*   **All buttons on the map are at least 44 pixels** wide and high. The ones of MapLibre have 29, so `map.scss` changes them.
*   **The back button:** after each movement, the page writes the view into its address, as `/map?area=<ID>&view=37.70030,-83.70030,14.2`, with `Location.replaceState` and the state that is already there. If the address has a valid `view`, the map starts with it. The link on the page of an area has none.
*   **The page waits for** the list of downloads (`listState`), and for the server only if the chosen area is not among the downloads.

#### The permissions

```xml
<uses-permission android:name="android.permission.ACCESS_COARSE_LOCATION" />
<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
<!-- Without these, Google Play hides the app on devices without GPS. -->
<uses-feature android:name="android.hardware.location" android:required="false" />
<uses-feature android:name="android.hardware.location.gps" android:required="false" />
```

The `GeolocateControl` of MapLibre gets `enableHighAccuracy: true`, `timeout: 30000`, and `trackUserLocation: true`. Code 1 of its event `error` means "not allowed", and all others "no position". `located` is called for each position.

### Test data

`fixtures/map/made-up-wall.pmtiles` is a real cut around 37.7003, -83.7003, where the made-up crags of [`fixtures/api/`](../../fixtures/README.md) are: 0.01 degrees to each side, and only zoom 12 to 15. A similar cut nearby had 123 KB. It is OSM data under the [ODbL](https://opendatacommons.org/licenses/odbl/1-0/). The low zooms are left out because each of their tiles has 50 to 180 KB.

`fixtures/api/map.json` and `pack.json` name this file. The test of the server imports it with `store`.

### Test cases

**The import and the server** (step 1):

| Case | Expected |
|---|---|
| The header of the small file | Zoom 12 to 15, its box, and the time of its data |
| A file that is empty, ends early, has another first text, version 2, or pictures as tiles | An error, and no crash |
| `builds.json` with the versions 4.15.2, 5.0.0 and 4.9.0 | The newest build with version 4, by its date |
| `builds.json` without a version 4; with another format | An error that says so |
| A region without a map; the same file again; another file | A row and a file; nothing changes; the new row, and only the new file |
| `/v1/maps/<name>` | 200, all bytes, and `immutable` |
| The same with `Range: bytes=0-126`; with a range after the end | 206 and 127 bytes; 416 |
| A name without a row; `../` in the name; a row without a file | 404; 404; 500 |
| The server with a database without `map_file` | It says that the database is older than the server |

**Crags and packs** (step 2):

| Case | Expected |
|---|---|
| An area with a climb that is sorted into it; only with climbs that are not sorted; only with areas | A crag; none; none |
| A crag without a position | None |
| A crag in two areas | Once, with both in `above` |
| A climb in two areas of the same crag | Counted once |
| A loop in the tree | It ends |
| The crags of `pack.json` | The same as in `map.json`, for the areas inside |
| A pack of an area in one box; in two; in none | One map file; both; an empty list |
| A pack without `maps` | `null`, and all other answers as before |
| A map file with the name `../x.pmtiles` in a pack | Left out |
| A pack with a field that the reader does not know | Is read. The existing test for this stays, and shows that older versions of the app can read new packs. |

**Downloads** (step 3):

| Case | Expected |
|---|---|
| A new download with a map and 2 photos | The question "Map and 2 photos, …". The map is requested first. |
| A second download in the same region | The question has no map |
| The map gives 404; another size; another SHA-256 value | The photos are stored, and the map is missing |
| Two downloads share the map, and one is deleted; then the other one | The file stays; it is gone |
| An update with a new map file | The new one is loaded, and the old one deleted |
| The app starts with an `info` file of version 1 | It is made again, with the same date. No request is sent. `isWithoutMap`. |
| The same, but the pack can't be read; the new file can't be written | The old file stays and answers; the same |
| The app ends after the new `info` file, before the old one is deleted | The next start uses the new one |
| `maps` is an empty list | Complete, and not `isWithoutMap` |

**The page** (step 4):

| Case | Expected |
|---|---|
| A crag in a download and on the server; in two downloads | The one of the download; of the newest |
| The server answers later | The crags of the downloads are there first, and the view does not jump |
| No server, with downloads; without | The text about the downloads; the error with "Try again" |
| An area without crags; an unknown area | All crags on the screen |
| A tile that is in a file on the phone and in one on the server | No request |
| A tile that no file has; a file that can't be read | Empty; the next file is asked |
| One, two and no points near the tap | One row; two rows; no rows |
| A crag from a download, and one from the server | With the date; without |
| `view` in the address is not valid | As without it |
| MapLibre can't be loaded, or there is no WebGL | "This device can't show the map." |

**The position** (step 5):

| Case | Expected |
|---|---|
| Not allowed; timeout; then a position | The two [texts](#the-own-position); the text goes away |
| The page is left while the map follows | `clearWatch` is called |

**Browser** (steps 4 and 5, `app/e2e/map.spec.ts`):

| Case | Expected |
|---|---|
| From the page of "Long Wall" to the map, and a tap on the point in the middle | The row "Made-up Wall", and then its page |
| Back from there | The same view, compared by the address |
| Download the region, stop the server, load the app again, and open the map | The map and the crags are there. No request reaches the server. |
| All requests of the page | Only to the app and the server |
| A window of 320 × 568 pixels | The map has at least 240 pixels in height. All buttons are at least 44 pixels. The attribution is visible without scrolling sideways. |
| With the made-up place 37.7003, -83.7003, and the permission; without it | The dot is on the map; the text |

To see that tiles are really drawn, the test reads the number of drawn objects from the layers of the map. Pictures are not compared, because fonts differ between computers.

### Verification Plan

Start with the database of [Phase 2b](phase-2b-downloads.md#verification-plan), and make a [backup](../../README.md#the-database) first.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| `test:e2e` on Chromium 119 | Passes |
| `import:map` for both regions | 10.4 MB and 3.1 MB, each in less than 1 minute |
| `check:packs` | No difference, also for the crags |
| `/v1/map` | 252 crags and 2 map files. With a debug build, the median of 20 requests is at most 300 ms. |
| Size of the package `beta-pack` | At most 15 KB more than 538,661 bytes |
| JavaScript that the start of the app loads | At most 5 KB more than before this phase, not compressed |
| Size of the APK, after a clean build | At most 1.5 MB more |
| Start of the app on the phone, `adb shell am start -W`, 5 times, before this phase and at its end, with the downloads of Kentucky and Vermont | The median of `TotalTime` is at most 20 ms longer |
| **On the phone,** install the new version over the old one, with downloads from before | They still open in airplane mode. Their pages say "This download has no map yet." |
| Update Kentucky and Vermont | The questions "Map, 10.4 MB" and "Map, 3.1 MB" |
| Airplane mode, start the app again, and open the map from "Red River Gorge" | The map with all its crags after at most 1.5 s. Zoomed in on a crag, footpaths and cliffs are visible. |
| Zoom and move with two fingers for 10 s, with the developer tools | At most 5% of the frames are slower than 33 ms |
| Zoom out to the USA, and then in on Vermont | Both regions are there |
| Tap a crag, open it, and go back | The same view |
| The own position, outside, in airplane mode | The dot is where the author stands. Note the time and the accuracy. |
| "Don't allow", and the location of the phone off | The two texts |
| Delete Kentucky | `maps/` has only the file of Vermont |
| Watch all requests of the app while the map is used | Only our server |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the page of the map | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts and sizes can differ. The author explains every difference.

### Notes for later steps

File 57 adds these to the build plan:

| Step | Note |
|---|---|
| Each new region | Run `import:map`, and check the size. Above 25 MB, it needs a smaller box or a [cut for each area](#alternative-b-a-cut-for-each-area). |
| 14, search | Filters can also apply to the map. The crags don't have grades yet. |
| 15, offline audit | The map without a network, outside of all downloads |
| 25, accounts | The released app loads map files over HTTPS. The server should limit these requests. Map files can move to object storage, which can send parts too. Update the maps with a timer. |
| 25 and later | With some thousand crags, `/v1/map` should answer only for a part of the map. Measure it with each new region. |
| 28, dark mode | `@protomaps/basemaps` has a dark style |
| First release | The privacy policy must say that the position stays on the phone. Google Play asks about the location permission. |
| 29, deltas | A new map file is loaded as a whole |
| 30, near me | The button for the position exists. Parking and paths are in the map. |
| iOS | Needs a text that explains the use of the location (`NSLocationWhenInUseUsageDescription`). Check whether parts of local files can be read there. |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
