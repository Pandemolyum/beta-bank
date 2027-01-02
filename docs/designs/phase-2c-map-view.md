# Phase 2c: Map View

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2027-01-01
*   **Last updated:** 2027-01-02

--------------------------------------------------------------------------------

## Overview

This design adds a map of the crags, with roads, footpaths and the climber's position. Inside a downloaded area it works without a network. It covers step 13 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise), which is [B2](../FEATURES.md#31-browse-and-discover), and the last missing part of [O1](../FEATURES.md#32-offline).

The page of each area gets a link "Map". The map shows all crags that the app knows, and starts zoomed in on this area. A tap on a crag shows it in a list below the map, and a tap on its entry there opens its page.

**What exists today:** the app is an Angular app in the WebView of [Capacitor](https://capacitorjs.com/docs), and also runs as a page in a browser. It shows areas, climbs and photos, from our server or from a [download](phase-2b-downloads.md) on the phone. Today every area and climb in the database has a position, but the app only prints it as text. There are no map tiles anywhere.

The server and the imports are written in Rust. `beta-ingest` imports the data into a PostgreSQL database, `beta-db` reads it from there, and `beta-server` sends it. The crate `beta-pack` makes the answers. It runs on the server, and also in the app as a WebAssembly (WASM) package, which reads downloads. So a rule in `beta-pack` exists only once.

To try it after this phase, with the database of [Phase 2b](phase-2b-downloads.md#verification-plan), from `app/`. The import needs Docker and a network:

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
| Region | What one import covers: Red River Gorge, which is in Kentucky, or Falls of Lana, which is in Vermont. Its box is in [`region.rs`](../../crates/beta-ingest/src/region.rs). |
| Source | OpenStreetMap (OSM) or OpenBeta. An area has one record for each object of a source that describes it. |
| Pack, inside, reader | As in [Phase 2a](phase-2a-region-packs.md#overview): the data of an area as one file, everything in this area, and the code that reads the file |
| `info` file | The [description of a download](phase-2b-downloads.md#files-on-the-phone) on the phone |
| Question | Before a download loads large files, the app shows their size and asks the climber. "Cancel" changes nothing. |
| Complete | All images **and maps** of a download are on the phone. In Phase 2b, only the images counted. |
| Crag | In this document: every area that has a point on the [map](#which-areas-are-points), whatever kind the sources say it is |
| Tile | A square piece of the map for one zoom level, as vector data: lines and names, and not a picture. The app draws it. |
| Zoom | 0 shows the whole world in one tile. Each level doubles the detail. Our most detailed tiles have zoom 15, and the app enlarges them up to zoom 18. |
| [PMTiles](https://docs.protomaps.com/pmtiles/) | A format that keeps many tiles in one file, with an index |
| Map file | A PMTiles file with all tiles of one region, from zoom 0 to 15 |
| [Protomaps](https://docs.protomaps.com/basemaps/downloads) | A project that makes a map of the whole world from OSM each day, as one PMTiles file of 141 GB |
| [MapLibre](https://maplibre.org/maplibre-gl-js/docs/) | The library that draws the map in the app |

Steps 1 to 6 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2027-01-01:**

*   **The tiles come from Protomaps, and our own server sends them.** This answers [open question 6](../FEATURES.md#6-open-questions). No provider sees what climbers look at, and there is no fee for each user.
*   **A download contains the whole map file of its region,** a rectangle with a margin. All downloads in this region share the file.
*   **The page of each area has a link to the map.** The map shows all crags that the app knows, and starts zoomed in on this area.
*   **The map already shows the climber's position,** although [B6](../FEATURES.md#31-browse-and-discover) ("Near me") is step 30. The rest of B6 stays there.
*   **A newer map is a part of each update,** and its size is in the question. The old map stays, and is used, until the new one is complete.
*   **The map says so if the sources disagree about the position of a crag,** from 200 m on.
*   **The map shows a hazard that the server knows and the download does not,** as a new one. This is an exception to the rule of Phase 2b that a downloaded area comes only from its download.

**Smaller decisions in this document:**

*   [The map shows areas and no single climbs](#which-areas-are-points).
*   [The map can't be left out of a download](#downloads-with-a-map), so that "complete" always means that the map works at the crag.
*   [The position needs no new plugin](#the-position-of-the-climber).
*   [The names on the map use the fonts of the phone](#drawing-the-map), so no fonts are in the app.
*   [A map file has at most 25 MB](#making-a-map-file).
*   [Downloads from before this step are not converted](#downloads-with-a-map).

## The Problem

The app says where a crag is only as two numbers. A climber can't see how crags lie next to each other, where the parking is, or which path leads to the wall. At the crag there is often no network, so the usual map apps show nothing either.

### What the map data has

Measured on 2027-01-01 with the Protomaps build of the same day:

*   **Footpaths, steps, tracks, parking, viewpoints, peaks and cliffs** of the gorge are in the tiles.
*   **The map files of our two regions are small.** Near a large city they would not be, as the last row shows. Each cut is the box of the region with a margin of 0.1 degrees on each side: 11 km to the north and south, and 8 to 9 km to the east and west.

| Region | Tiles | Size |
|---|---|---|
| Red River Gorge | 7,700 | 10.4 MB |
| Falls of Lana | 969 | 3.1 MB |
| For comparison: San Francisco Bay, 0.8 by 0.8 degrees, without a margin | 9,277 | 136 MB |

*   **No extra file is necessary for the surroundings.** The tiles of low zooms cover large parts of the world, so both map files show the whole east of the USA when the climber zooms out.

### What can go wrong

*   **The app requests tiles from `tile.openstreetmap.org`,** which [forbids this](../FEATURES.md#23-data-strategy) for offline use.
*   **A climber relies on the map at the crag, but it is not on the phone.**
*   **An update takes away a map that worked.**
*   **A point is in the wrong place,** for example in the middle of a whole region.
*   **The downloads from before this step stop working.**
*   **The start of the app gets slower,** because the map library is larger than the whole app today.
*   **The position of the climber reaches someone else.**

## Goals

1.  **With a network, the map shows all crags of the database; without one, those of the downloads.** It starts with those of the chosen area on the screen.
2.  **In airplane mode, a complete download shows its map down to zoom 15,** with its crags and the position of the climber.
3.  **The size of the map is in the question before the download.**
4.  **No request contains the position of the climber, and the page of the map sends requests only to our server.** Outside of a download, our server can see [which tiles are loaded](#the-position-of-the-climber).
5.  **Downloads from before this step keep working.** The app says that they have no map yet.
6.  **An update never takes away a map that worked.**
7.  **The start of the app gets at most 20 ms slower,** and the map library is loaded only for the map.
8.  **The attribution of the map is always visible on the map.**
9.  **The map appears at most 1.5 s after the tap,** from a download on the phone.

## Non-Goals

*   **"Near me", directions and the start at the climber's position** ([B6](../FEATURES.md#31-browse-and-discover) and [O6](../FEATURES.md#32-offline), step 30).
*   **Single climbs on the map.** OpenBeta gives a climb the position of its crag, so most points would be in a wrong place.
*   **Outlines of areas.** The database has only [their centre](phase-1a-osm-import.md#non-goals).
*   **Contour lines, shading of hills and satellite images.** [Mapterhorn](https://mapterhorn.com/) has open heights in the same file format, so they can be added later.
*   **Search and filters on the map** ([step 14](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)) and **dark colors** ([step 28](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp)).
*   **Loading only the tiles that changed** ([O3](../FEATURES.md#32-offline), step 29).
*   **Maps for regions near large cities.** They need a smaller cut, see [Alternative B](#alternative-b-a-cut-for-each-area).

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
 +---------------------------- App -----------------------------+
 | Page "Map" --> MapData: crags and files,                     |
 |    |           from Downloads first, then from the server    |
 |    +---------> MapView: MapLibre, points, position           |
 |                   |  asks for each tile                      |
 |                   v                                          |
 |                MapTiles --> file on the phone, or else       |
 |                             parts of the file on the server  |
 +--------------------------------------------------------------+
```

### Making a map file

`npm run import:map -- <region>` does this:

1.  **Find the newest build** in the [list of Protomaps](https://build-metadata.protomaps.dev/builds.json). Its version must start with `4.`, because the style in the app needs this [version of the tiles](https://docs.protomaps.com/basemaps/downloads).
2.  **Cut out the region** with the official tool, [`pmtiles extract`](https://docs.protomaps.com/pmtiles/cli#extract), in Docker. It loads only the needed parts of the large file. The Docker image is pinned by its SHA-256 value, as the one of the database.
3.  **Check the result** with the same tool: `verify` must succeed, and `show` must say that it has vector tiles, zoom 0 to 15 and the expected box. The file has at most 25 MB, because the phone [reads it as a whole](#tiles-on-the-screen).
4.  **Name it** after the region, the time of its OSM data, and its content: `red-river-gorge_20270101040000_<SHA-256>.pmtiles`. So a file never changes, and the name alone says [which of two maps is newer](#downloads-with-a-map). Copy it to `data/maps/`.
5.  **Write its row** in the table `map_file`.

*   Protomaps asks not to use its builds [directly in an app](https://docs.protomaps.com/basemaps/downloads), and to copy them instead. This is what the import does.
*   **Running it again updates the map.** There is no automatic update.
*   **Old files stay in the folder,** about 10 MB for each import. So pages and downloads that are open during an import still find their file. Step 25 deletes them, together with the [copies of photos](phase-2a-region-packs.md#copies-of-the-photos) that nothing uses any more.

**The license:** the tiles are made from OSM under the [ODbL](https://opendatacommons.org/licenses/odbl/1-0/). According to the [list of Protomaps](https://github.com/protomaps/basemaps/blob/main/LICENSE_DATA.md), they also contain Natural Earth, which is in the public domain, and the ground cover of [ESA WorldCover](https://esa-worldcover.org/en/data-access) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The map credits OSM, Protomaps and ESA WorldCover.

### Which areas are points

An area is a crag on the map if **at least one climb is sorted directly into it, and it has a position.** These are 252 of the 314 areas. Of the other 62, 29 only contain other areas or climbs that are not sorted, and 33 are empty.

*   **Areas that only contain other areas have no point,** such as "Northern Gorge". Their position is only a centre.
*   **A climb that is [not sorted into an area yet](phase-1d-area-and-climb-screens.md#the-area-page) does not count.** In the code it is "not placed". Otherwise "Red River Gorge" and "Lake Dunmore/Falls of Lana" would be points in the middle of their regions, because such climbs are directly in them.
*   **The position is the one in the lists of areas today:** that of the first record that has one, in the order of the page of the area.
*   **If the records of a crag disagree by more than 200 m, the map says so.** 90 crags have a position in both sources. For 11 of them the distance is larger than 200 m, and at most 685 m. The rule is in `beta-core`. How exact the position of the other 162 crags is, nobody knows, and the page says that points can be wrong.
*   **The rule for crags is in `beta-pack`,** and the server and the reader call the same function. It also counts the climbs. That rule [exists twice today](phase-2a-region-packs.md#one-version-of-each-rule), and does not get a third version.

For each crag, the answer has the fields of an [area in a list](phase-1c-read-api.md#the-json-format), the distance if its records disagree, and **the IDs of all areas above it**. With these, the map finds the crags of the chosen area without another request.

### The requests

| Request | Answer |
|---|---|
| `GET /v1/map` | All crags, and the current map file of each region with its box |
| `GET /v1/maps/<name>` | A map file, or the part that the header `Range` asks for |
| `GET /v1/packs/<id>` | As today, and also the map files of the area |

*   **A pack names the map file of each region that it contains.** The database already knows the region of every area. So Kentucky gets one file, and USA gets both.
*   **The format of a pack [stays 1](phase-2a-region-packs.md#if-the-app-and-the-server-have-different-versions):** an older reader ignores the new field, and misses no hazard or closure.
*   `/v1/map` is compressed like a pack, because the IDs repeat.
*   **A map file has no credit of its own that could end,** as the one of a photo can. So the server only checks the form of the name, and does not ask the database.

### Where the crags come from

The page combines two sources, and draws what it has:

1.  **The crags of all downloads** are known at once. They are in the `info` files, so no pack has to be opened.
2.  **The crags of the server** are added when they arrive. A crag that is also in a download is taken from there, because its page [comes from there](phase-2b-downloads.md#where-an-answer-comes-from) too. Of several downloads, the newest counts.

**New hazards are the exception:** if the server has a hazard for a crag and the download has none, the entry of the crag says "New hazard since your download. Update it."

**The first view** has all crags of the chosen area on the screen, but is not closer than zoom 15. A crag belongs to the chosen area if it is this area, or if this area is above it.

| Case | What the page does |
|---|---|
| A crag of a download belongs to the chosen area | It starts at once. The crags of the server are added later, and the view stays. |
| None does | It shows "Loading…", and waits for the answer of the server, at most 10 s as every page |
| The server answers, and no crag belongs to the area | It shows all crags, and says "This area has no crags on the map." |
| No answer, and there are crags from downloads | It shows those, and says "Can't reach the server. The map shows only your downloads." |
| No answer, and there are none | The usual error with "Try again" |
| The address names no area | It shows all crags |

### Tiles on the screen

MapLibre asks our code for each tile. The code looks for a file that has it, first on the phone and then on the server.

*   **A file on the phone is read as a whole,** as a `Blob`, which took 33 to 36 ms for 6.6 MB. Reading parts is not possible through the [local address](phase-2b-downloads.md#overview) of the file: Capacitor sends everything from the start of the part to the [end of the file](#what-we-have-already-tried). The plugin for files could read parts, but only as Base64, and not in the browser tests.
*   **A file on the server is read in parts,** with requests of the service `Server`, as all others.
*   The library [`pmtiles`](https://docs.protomaps.com/pmtiles/maplibre) finds the tiles in both cases.
*   **Outside of the box of all files, the map is grey from about zoom 8 on.** The margin keeps the edge away from the crags: today none is outside. `check:packs` reports a crag that is.

### Drawing the map

*   **The style is the light one of [`@protomaps/basemaps`](https://docs.protomaps.com/basemaps/flavors),** with two additions. Cliffs get a line, which the style leaves out. Footpaths get a dark, dashed line, because they are hard to see in the original. Private or forbidden paths are grey, as far as the tiles know them. In the gorge, none of 801 pieces of paths has such a mark.
*   **Names are in English if OSM has an English name,** and otherwise as recorded. They are drawn with the [fonts of the phone](https://maplibre.org/maplibre-style-spec/glyphs/).
*   **The symbols of the style** are two small images in the app, 45 KB together. There is none for parking, so a "P" is drawn as text.
*   **Crags that are close together are one circle that shows how many they are.** A tap on it zooms in. From zoom 15 on, each crag has its own point.
*   **The map can't be rotated or tilted.** North is always up.
*   The [table of colors and sizes](#the-look-of-the-map) is in the implementation plan.

### What the climber sees

**On the page of an area:** a link "Map", below the [warnings](phase-1d-area-and-climb-screens.md#the-area-page) and above the download.

**The page "Map":**

```text
+----------------------------------+
| Beta Bank    Downloads  Settings |
| Map                              |
| +------------------------------+ |
| |                          [+] | |
| |     (4)                  [-] | |
| |           o              [o] | |  <- position of the climber
| |    (2)  Long Wall            | |
| |  |---- 500 m ----|           | |
| | © OpenStreetMap contributors,| |
| | Protomaps, ESA WorldCover.   | |
| | 1 Jan 2027                   | |
| +------------------------------+ |
| Long Wall                      > |  <- after a tap on a point
| 61 climbs                        |
| Points and paths can be wrong,   |
| closed or missing.               |
| Map: © OpenStreetMap ...         |
| Data from © OpenStreetMap ...    |
+----------------------------------+
```

*   **A tap on a point** shows the crag in a list below the map, as in the lists of areas: its name, the number of climbs, and the [mark for hazards](phase-1d-area-and-climb-screens.md#the-area-page). If several points are within 22 pixels of the tap, all are in the list. The areas "The Box" and "Main Crag" have the same position, for example.
*   **The entry also says what makes it less certain:**
    *   "The sources disagree by 685 m about this position."
    *   "New hazard since your download. Update it.", with a link to the downloads.
    *   For a crag from a download, its [date, with the warning from day 30 on](phase-2b-downloads.md#what-the-climber-sees).
*   **A tap on an entry opens the page of the crag.** The back button leads to the same view of the map.
*   **The attribution is on the map itself,** with the date of the map data. If several files are used, this is the oldest date. The links to the sources and licenses are below the map, where they are large enough for a finger.
*   **The scale** uses metres or feet, as chosen in the [settings](phase-1e-grade-system-and-units.md#the-settings-page), and metres without a choice.
*   **For screen readers,** the map has the label "Map of the crags. All crags are also in the lists of areas." The points can't be reached with the keyboard, but the lists of areas have the same crags. Once a tap has filled the list below the map, it is announced and can be reached with the keyboard.

**Messages about the map itself,** above it:

| Case | Text |
|---|---|
| In the Android app, the chosen area is in no download | "This map needs a network. Download this area to use it offline." |
| The chosen area is in a download from before this step | "Your download of Kentucky has no map yet. Update it.", with a link to the downloads |
| There is no map file for the chosen area | "There is no map for this area yet." |
| The phone can't draw the map | "This device can't show the map." |

### The position of the climber

The button with the dot asks for the position. The first time, Android asks the climber for the permission. The map moves to the position, shows a blue dot with a circle for its accuracy, and follows the climber until they move the map.

*   **No plugin is necessary.** The WebView has the [Geolocation API](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) of browsers, and Capacitor already shows the question of Android. Only the permissions are missing in the manifest. MapLibre has the [button and the dot](https://maplibre.org/maplibre-gl-js/docs/API/classes/GeolocateControl/). So the same code works in a browser.
*   **It works in airplane mode,** because GPS needs no network.
*   **No request contains the position, and the app does not store it.** Our server can see which tiles are loaded, and so roughly where the climber is while the map follows them. Inside a download it does not see that either.
*   **The app stops asking for the position** when the climber leaves the page of the map. In the background it gets none, because the permission is only for the time while the app is used.

| Problem | The app shows |
|---|---|
| The climber does not allow it | "Beta Bank may not use your location. You can allow it in the settings of your phone." The button stays usable, so that a new try works after that. |
| No position after 30 s: no view of the sky, the location of the phone is off, or only the approximate location is allowed | "Your position is not known yet. Check that the location of your phone is on, and that Beta Bank may use the precise location." It goes away when a position arrives. |
| The position is outside of all map files | The dot on the grey map, without a message |

### Downloads with a map

*   **The question names the map.** For Vermont: "Map and 4 photos, 10.2 MB. Nothing is saved yet." Kentucky has no photos, so it had no question until now. It gets one: "Map, 10.4 MB."
*   **The map is loaded before the photos,** because it is useful for the whole area.
*   **If there is no map file for the area,** the page of the area says "There is no map for this area yet.", and the download is complete without one.

**Which map a download needs** follows from the names of the files. Each name has the region and the time of the data, so the app compares them without opening anything:

1.  **A download lacks its map** if the phone has no map of this region that is as new as the one that its pack names, or newer.
2.  **The app always draws the newest map of a region that is on the phone.**
3.  **The clean-up keeps the newest map of each region that a download names,** and deletes the others.

| Case | Result |
|---|---|
| Update after a new `import:map` | The question has the size of the new map. "Cancel" changes nothing. |
| The network or the app ends while the new map is loaded | "Download not complete: the new map is missing." The old one is still drawn. "Continue" loads the new one. |
| The new map is stored | The old one is deleted |
| Two downloads in one region, and only one is updated | Both use the new map. The old map is deleted. |
| The newer of the two downloads is deleted | The newer map stays, because the other one still needs a map of this region |
| The last download of a region is deleted | Its map is deleted too |

```text
downloads/
├── images/<name>
├── maps/<name>              new: for all downloads of a region
└── <ID of the area>/
    ├── info-<time>.json     now also has the crags and the map files
    └── pack-<time>.json
```

**Downloads from before this step are not converted.** The `info` file keeps its version, and the two new fields are optional. Without them, the download works as before, and the page of its area says "This download has no map yet.", with "Update". Until then, its crags are not on the map without a network. The [note in Phase 2b](phase-2b-downloads.md#notes-for-later-steps) about making `info` files again is for a change that an old file can't express.

### What we have already tried

On 2027-01-01, with the database of [Phase 2b](phase-2b-downloads.md#verification-plan), MapLibre 6.23.1, `pmtiles` 4.5.0 and `@protomaps/basemaps` 5.7.2. Most trials used a cut of Red River Gorge with 6.6 MB, without the margin.

**On the computer:**

| What | Result |
|---|---|
| Cutting out both regions with `pmtiles extract` in Docker, started by a script as `db.mjs` does for the database | 8.6 s and 6.2 s. A build that does not exist gives exit code 1. |
| `pmtiles show --header-json` and `--metadata`, and `verify` | Print the type, the zooms, the box and the time of the OSM data. `verify` fails for a file that was cut off. |
| A page with both map files from another port, and our crags as points, in the current Chromium and in Chromium 119 | The first view is complete after 0.2 to 0.7 s. No request goes to another server. |
| A request for a part with `XMLHttpRequest`, in Chromium 119, from another port | Status 206 with the right length, and no extra request for permission (CORS) |
| The map without fonts in the app | All names appear, here and on the emulator |
| Our lines for footpaths and cliffs, and the symbols of the style | Both lines are clearly visible from zoom 12 on. Without the symbols, the console has warnings; with them, none. |
| Chromium of the browser tests, without special options | Draws the map |
| The map library in a production build of our app | 993 KB in a file of its own, loaded only with its page. Its worker is another file with 507 KB. |
| The query for all links of the tree, 3,622 rows | 1.2 ms |

**On the emulator** (Android API 37, WebView 145), inside our app:

| What | Result |
|---|---|
| Writing 6.6 MB with the plugin for files | 0.4 s |
| Asking the local address for a part of a file | Status 206 and the right start, but all bytes up to the end of the file |
| Reading the whole file as a `Blob` | 33 to 36 ms |
| The map from this `Blob` | The first view after 0.7 s. 10 of 259 frames were slower than 33 ms while the map flew to another place, the slowest 50 ms. |
| The position, with permission; the same in airplane mode | After 5.0 s; after 4.6 s |
| The position without permission | An error at once, with code 1. MapLibre then switches its button off (read in its source). |
| The position with the location of the phone off; with only the approximate location | A timeout, code 3, in both cases |
| `navigator.permissions.query` | Always says "prompt", also after the permission was given. So the app must not use it. |

**Tried with the finished app** on a Pixel 11 Pro, with these [results](../research/osm-openbeta-data-coverage.md#maps):

*   **The map and GPS work,** also in airplane mode. Outside, the dot appeared after about 10 s, with a circle of about 75 m.
*   **A map file of 24.7 MB works,** so the limit stays at 25 MB.
*   **The approximate location gives no position,** as on the emulator.

**Not tried:**

*   **`import:map` on Linux.** Docker may create the file as another user there. We expect that the import can still read and delete it, because it owns the folder.
*   **The dot on a detailed map.** The GPS check was outside of both regions, where the map has no paths to compare with.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | Which areas are crags, when positions disagree, and the names of map files |
| Database | Storing a map file, and the three requests. `check:packs` compares the crags of the packs with those of the server. |
| Angular | The combined crags, the tiles, the downloads, the style, and the page with a stand-in for MapLibre, because the test environment has no WebGL |
| Browser | The real map in Chromium with a small map file from `fixtures/map/`, online and from a download, and the position with a [made-up place](https://playwright.dev/docs/emulation#geolocation) |
| By hand | On the phone: GPS, airplane mode, two fingers, and the questions of Android |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A climber declines an update because of its map, and so also declines new hazards that were already loaded. This is more common than with photos, because each `import:map` gives a new map. | The map shows a new hazard if there is a network | Accepted by the author: "Cancel" changes nothing, and the text says that the update is not saved |
| The position of the climber reaches someone else | The check of all requests in the [Verification Plan](#verification-plan) | No request contains it, and it is never stored. Online, our server can see which tiles are loaded. Step 25 decides what the server logs. |
| Protomaps stops its free builds | `import:map` finds no build | The stored files keep working. The [tool that makes them](https://docs.protomaps.com/basemaps/build) is open source, so we can build the tiles ourselves. |
| A new version of the tiles does not fit the style | The import accepts only version 4 | Update `@protomaps/basemaps` together with the import. Maps that are already on phones are a [note for the first release](#notes-for-later-steps). |
| The map is old: a path or a road has changed, or is closed | The date is on the map | The page says that paths can be wrong, closed or missing. Run `import:map` again. Nobody is reminded. |
| A point is in the wrong place, and the climber walks there | Partly: where the records disagree | The entry of the crag says so. The page says that points can be wrong. |
| `/v1/map` gets too large with more regions | Its time and size are measured with each new region | Fine for a few thousand crags. After that, the app must ask for a part of the map. |
| A new region is too large for the phone | The import stops above 25 MB | A smaller box, or [Alternative B](#alternative-b-a-cut-for-each-area) |
| A climber downloads only one crag and gets 10.4 MB | The question shows the size | Accepted by the author: all downloads in the region share the file |
| A region is imported without `import:map` | `check:packs` reports its crags | The app says that there is no map for this area |
| The traffic for maps costs money once the server is public | Not detected | A download of the map happens once for each region and version. Step 25 limits the requests. |
| The download has an [old ID](phase-1b-openbeta-import.md#how-ids-stay-the-same) of a crag, and the server a new one: two points | Not detected | Accepted: both lead to the right page. An update of the download ends it. |
| A restored backup names a map file that is not in the folder | The map is grey, and `/v1/maps/` gives 404 | Run `import:map` after `db:restore`, as `import:commons` |
| Following the position uses much battery | Not detected | It ends when the page is left. The climber can turn it off with the same button. |
| The map library is not maintained any more | Its releases | Only the file `map-view.ts` uses it |
| The phone has too little graphics memory, and the map disappears | MapLibre reports the lost context | The library restores the map by itself. If it can't, the page says that the device can't show the map. |

## Alternatives Considered

### Alternative A: A commercial provider

*   **Pros**: Always up to date, and no files of our own.
*   **Cons**: A price once the app has users, and limits: [Stadia Maps](https://docs.stadiamaps.com/tutorials/offline-maps-with-flutter-maplibre-gl) allows 100 MB on each phone. [Thunderforest](https://www.thunderforest.com/terms/) allows offline use, but no copies on our server.
*   **Reason for Rejection**: Rejected by the author: a provider would see where climbers look, the price would grow with the number of users, and the terms limit offline use.

### Alternative B: A cut for each area

*   **Pros**: With 5 km around each crag, about 1.5 MB for one crag. It also works near large cities.
*   **Cons**: The server must read and write PMTiles files. Overlapping downloads store the same tiles twice.
*   **Reason for Rejection**: Rejected by the author for now: the files of today's regions are small enough, and sharing them is simpler. The pack names its map files, so the server can later name smaller ones.

### Alternative C: One file for each region, in the shape of its crags

*   **Pros**: Measured for Red River Gorge: 5.1 MB with 10 km around each crag, and 3.7 MB with 5 km. The tool can already do it.
*   **Cons**: The map must be made again when crags are added at the edge. Parts of the drive to the crags have only coarse tiles.
*   **Reason for Rejection**: Rejected by the author: the rectangle also covers crags that are added later. Only the import would have to change.

### Alternative D: Our own tiles from OSM extracts

*   **Pros**: We choose what is in them, for example more kinds of paths.
*   **Cons**: Another build step for each region. We did not measure it.
*   **Reason for Rejection**: Rejected by the author: the tiles of Protomaps have all that this step needs.

### Alternative E: The server sends single tiles

*   **Pros**: Each tile has a simple address, and the app needs no PMTiles library online.
*   **Cons**: The server needs a PMTiles library, and the app still needs its own for downloads.
*   **Reason for Rejection**: With the same file on the server and on the phone, the app has one way to read tiles.

### Alternative F: The plugin `@capacitor/geolocation`

*   **Pros**: It can tell apart why there is no position, and ask for the permission again.
*   **Cons**: One more plugin, and the button of MapLibre could not use it.
*   **Reason for Rejection**: The WebView can already do all that this step needs. Step 30 can add it.

### Alternative G: Another map library

*   **Pros**: [Leaflet](https://leafletjs.com/) is much smaller than MapLibre, and needs no WebGL.
*   **Cons**: It is made for pictures as tiles. Vector tiles need an addition that draws without smooth zooming, and names that overlap would be our problem.
*   **Reason for Rejection**: MapLibre draws the style of Protomaps as it is. It is loaded only with the map, so its size does not slow the start.

### Alternative H: The ready-made protocol of `pmtiles` for MapLibre

*   **Pros**: No code of our own between the two libraries.
*   **Cons**: It reads one file for each source of the map. We have several files, on the phone and on the server, and its requests would not go through the service `Server`.
*   **Reason for Rejection**: Choosing the file for each tile is the main task of `MapTiles`, and it needs little code.

### Alternative I: An update does not ask about a newer map, and the app offers it separately

*   **Pros**: New hazards are stored at once, without 10 MB.
*   **Cons**: Climbers may keep an old map for a long time.
*   **Reason for Rejection**: Rejected by the author: after an update, a download should be completely up to date.

## Detailed Implementation Plan

### Order of work

**Before step 1:** the phone must have the app from the end of Phase 2b, with the downloads of Kentucky and Vermont. Step 4 installs the new version over it. Don't install anything else on it before.

1.  **Map files on the server** (files 1 to 18). `check:rust` and `test:db` pass, and `import:map` works for both regions.
2.  **Crags and map files in the answers** (files 19 to 32). `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test` and `check:packs` pass.
3.  **Downloads with a map** (files 33 to 41). `lint`, `test`, `build` and `test:e2e` pass.
4.  **The page "Map"** (files 42 to 60). The same checks pass, also on [Chromium 119](../../README.md#check-the-app-on-an-old-browser). Then open the map on the phone, and try [a file of 25 MB](#a-trial-with-a-large-map-file).
5.  **The position of the climber** (files 61 to 63). The same checks pass, and `android:apk`. This step can be left out without a change to the others.
6.  **Phone and documentation** (files 64 to 73): the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them.

**New dependencies:**

| Package | Version | License | For |
|---|---|---|---|
| [`maplibre-gl`](https://www.npmjs.com/package/maplibre-gl) | `~6.23.1` | BSD-3-Clause | The map |
| [`pmtiles`](https://www.npmjs.com/package/pmtiles) | `~4.5.0` | BSD-3-Clause | Reading map files in the app |
| [`@protomaps/basemaps`](https://www.npmjs.com/package/@protomaps/basemaps) | `~5.7.2` | BSD-3-Clause | The style |
| [`tower-http`](https://crates.io/crates/tower-http), with only `fs` | `0.7` | MIT | Sending parts of a file |
| [`protomaps/go-pmtiles`](https://hub.docker.com/r/protomaps/go-pmtiles) | The digest [below](#the-import) | BSD-3-Clause | Cutting out a region. Not a part of the app or the server. |

The license notices of all packages in the app are a [task before the first release](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features).

### Target Files to Create/Modify

#### Step 1: Map files on the server

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-ingest/migrations/0008_maps.sql` | Create | [The table `map_file`](#the-table) |
| 2 | `crates/beta-ingest/src/map.rs` | Create | [The import](#the-import) |
| 3 | `crates/beta-ingest/src/copies.rs` | Modify | The functions that make the SHA-256 value, compare the length, and write a file through `.part` are shared with `map.rs` |
| 4 | `crates/beta-ingest/src/http.rs` | Modify | `fetch_text`: a GET for a text, with `USER_AGENT` and `DELAYS`. `fetch` can only send a POST. |
| 5 | `crates/beta-ingest/src/region.rs` | Modify | `Region::map_box`: the box with a margin of 0.1 degrees |
| 6 | `crates/beta-ingest/src/main.rs`, `lib.rs` | Modify | The command `map <region>`. It refuses `--file` and `--accept-missing`. |
| 7 | `crates/beta-pack/src/map.rs`, `lib.rs` | Create, modify | [`MapRow` and `is_map_name`](#the-rules-in-beta-pack) |
| 8 | `crates/beta-db/src/map.rs`, `lib.rs` | Create, modify | `map_files(regions)`: the rows of these regions, or all, by name |
| 9 | `crates/beta-server/src/maps.rs` | Create | [`/v1/maps/{name}`](#sending-a-map-file) |
| 10 | `crates/beta-server/src/lib.rs`, `main.rs` | Modify | The route, and the folder from `BETA_MAPS`. The signature is `router(pool, PhotoFolder, MapFolder)`: each folder has its own type, because the handlers get them by type. `check`, which runs at the start of the server, also asks for the table `map_file`, in the same query. |
| 11 | `crates/beta-server/src/packs.rs` | Modify | `image` uses `PhotoFolder` |
| 12 | `crates/beta-server/Cargo.toml`, `Cargo.lock` | Modify | `tower-http` |
| 13 | `app/scripts/db.mjs`, `app/package.json` | Modify | `import:map`, the variables `BETA_MAPS` and `BETA_PMTILES_IMAGE`, and the message after `db:restore` also names `import:map` |
| 14 | `fixtures/map/made-up-wall.pmtiles` | Create | [A small map file](#test-data) |
| 15 | `fixtures/README.md` | Modify | Its source, license and command |
| 16 | `crates/beta-ingest/tests/map.rs`, `tests/common/mod.rs`, `tests/import.rs` | Create, modify | The [cases of the import](#test-cases), `map_file` in `TABLES`, and the test that tables name their license |
| 17 | `crates/beta-server/tests/maps.rs`, `tests/shared/mod.rs`, `tests/packs.rs` | Create, modify | The cases of the request. `request_with` gets both folders and a list of headers. |
| 18 | `crates/beta-server/tests/api.rs` | Modify | `the_start_checks_the_tree` gets a stop at version 7, where the error names `map_file` |

#### Step 2: Crags and map files in the answers

| # | File | Action | What |
|---|---|---|---|
| 19 | `crates/beta-core/src/area.rs` | Modify | [`Area::places_apart`](#the-rules-in-beta-pack), with tests |
| 20 | `crates/beta-pack/src/map.rs` | Modify | [`crags`](#the-rules-in-beta-pack) |
| 21 | `crates/beta-pack/src/json.rs`, `answer.rs` | Modify | `CragEntry`, and the answer of `/v1/map`. `area_entry` gets `is_placed` in place of a `Child`. |
| 22 | `crates/beta-pack/src/format.rs` | Modify | The field `maps` of a pack. `Pack::sort` sorts it by name. |
| 23 | `crates/beta-pack/src/reader.rs` | Modify | `contents` also has `crags` and `maps` |
| 24 | `crates/beta-db/src/tree.rs` | Modify | `whole_tree`: all links with the kind of the child |
| 25 | `crates/beta-db/src/pack.rs` | Modify | Fills `maps`, with the regions of the tree links inside |
| 26 | `crates/beta-server/src/maps.rs`, `packs.rs`, `lib.rs` | Modify | `/v1/map`. The function that compresses an answer is shared with packs. |
| 27 | `crates/beta-server/tests/api.rs`, `maps.rs`, `packs.rs`, `shared/mod.rs` | Modify | The [cases](#test-cases). `whole_answers_are_those_of_the_files` stores the small map file, and writes `map.json` and `pack.json`. It sorts `crags` and each `above` again after `with_numbers`, because the real IDs differ in each run. |
| 28 | `fixtures/api/map.json`, `pack.json` | Create, modify | Written by this test |
| 29 | `app/wasm-tests/pack.test.mjs` | Modify | The crags and map files of `pack.json` |
| 30 | `app/scripts/check-packs.mjs` | Modify | Compares the crags of each pack with those of `/v1/map`, and reports crags that are outside of the boxes of all map files |
| 31 | `app/src/app/core/api-types.ts` | Modify | [`MapAnswer`, `CragEntry` and `MapFile`](#the-downloads) |
| 32 | `app/src/app/core/downloads.ts`, `app/src/app/testing.ts` | Modify | Only the two new fields of `Contents`, so that the types fit |

#### Step 3: Downloads with a map

| # | File | Action | What |
|---|---|---|---|
| 33 | `app/src/app/core/downloads.ts`, `downloads.spec.ts` | Modify | [Map files](#the-downloads) |
| 34 | `app/src/app/core/map-name.ts`, `map-name.spec.ts` | Create | Reads the region and the time from the name of a map file |
| 35 | `app/src/app/core/device-files.ts`, `device-files.spec.ts` | Modify | `readBlob`, from the local address, with the limit of `readText` |
| 36 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | `mapFile`: loads a whole map file as `image` does. It fails if no data arrives for 30 s, and has no limit for the whole. |
| 37 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | The [texts](#the-downloads) with the map |
| 38 | `app/src/app/shared/download-area.ts`, `download-progress.ts`, `download-row.ts`, with their `.spec.ts` | Modify | Use these texts. "This download has no map yet." and "There is no map for this area yet." The size in the row includes the map. |
| 39 | `app/src/app/pages/downloads.spec.ts`, `app/src/app/testing.ts` | Modify | The new type of `missing`, and stand-ins that know map files |
| 40 | `app/e2e/server.ts`, `device.ts` | Modify | Send the map file from `fixtures/map/`, also in parts |
| 41 | `app/e2e/downloads.spec.ts` | Modify | The new texts and sizes |

#### Step 4: The page "Map"

| # | File | Action | What |
|---|---|---|---|
| 42 | `app/package.json`, `app/package-lock.json` | Modify | The three new npm packages |
| 43 | `app/angular.json` | Modify | The worker and the CSS file of MapLibre go to `map/` |
| 44 | `app/public/map/light.json`, `light.png`, `light@2x.json`, `light@2x.png`, `LICENSE.txt` | Create | The [symbols](https://github.com/protomaps/basemaps-assets), with the MIT license of their [source](https://github.com/tangrams/icons/blob/master/LICENSE.md) |
| 45 | `app/.prettierignore` | Modify | `/public/map/`, because these files are not ours |
| 46 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | [`map()` and `mapPart`](#the-services) |
| 47 | `app/src/app/map/map-data.ts`, `map-data.spec.ts` | Create | [`MapData`](#the-services): the combined crags and files |
| 48 | `app/src/app/map/map-tiles.ts`, `map-tiles.spec.ts` | Create | [`MapTiles`](#the-services): the only file that uses `pmtiles` |
| 49 | `app/src/app/map/map-style.ts`, `map-style.spec.ts` | Create | [The look of the map](#the-look-of-the-map): the only file that uses `@protomaps/basemaps` |
| 50 | `app/src/app/map/map-view.ts` | Create | [`MAP_VIEW`](#the-services): the only file that uses `maplibre-gl` |
| 51 | `app/src/app/shared/crag-row.ts`, `crag-row.spec.ts` | Create | The entry of a crag: `AreaRow`, and below it what makes it less certain. It uses `DownloadNote` for the date. |
| 52 | `app/src/app/pages/map.ts`, `map.html`, `map.scss`, `map.spec.ts` | Create | [The page](#what-the-climber-sees) |
| 53 | `app/src/app/app.routes.ts` | Modify | `/map?area=<ID>` |
| 54 | `app/src/app/pages/area.html`, `area.spec.ts` | Modify | The link "Map", with the ID from the answer |
| 55 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Modify | `what` can be `'map'`, which behaves as `'start'`: without a network, it says only "Can't reach the server". The page does not draw its heading "Map" while `LoadState` shows a problem, because that has its own. |
| 56 | `app/src/app/testing.ts` | Modify | A stand-in for `MAP_VIEW` |
| 57 | `app/eslint.config.js` | Modify | The list `OWNERS` also has the three npm packages, each with its only file, also for `import()`. A later block replaces a rule of an earlier one, so the block of each owner must still forbid all other packages. |
| 58 | `app/e2e/map.spec.ts` | Create | The [cases for the browser](#test-cases) |
| 59 | `app/e2e/wasm-loads.spec.ts` | Modify | The start of the app does not load the map library |
| 60 | `app/e2e/server.ts` | Modify | Answers `/v1/map` with `fixtures/api/map.json` |

#### Step 5: The position of the climber

| # | File | Action | What |
|---|---|---|---|
| 61 | `app/src/app/map/map-view.ts`, `app/src/app/pages/map.ts`, `map.html`, `map.spec.ts` | Modify | [The button and the messages](#the-position-of-the-climber) |
| 62 | `app/android/app/src/main/AndroidManifest.xml` | Modify | [The permissions](#the-permissions) |
| 63 | `app/e2e/map.spec.ts` | Modify | The cases with a made-up place |

#### Step 6: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 64 | [`README.md`](../../README.md) | Modify | The status, `import:map`, the two requests, maps after a restore, and the map in the check on Android |
| 65 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status and the command |
| 66 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§2.3](../FEATURES.md#23-data-strategy), point 7: Protomaps and the licenses of the tiles. [§3.1](../FEATURES.md#31-browse-and-discover) and [§3.2](../FEATURES.md#32-offline): B2 and O1 work, and the position of B6 is in the MVP. [§4](../FEATURES.md#4-architecture-overview): the map files. [Open question 6](../FEATURES.md#6-open-questions) is decided. |
| 67 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 13 with a link in place of its notes, no "decision needed" above it, and the [notes for later steps](#notes-for-later-steps) |
| 68 | [Phase 2a](phase-2a-region-packs.md#notes-for-later-steps) and [Phase 2b](phase-2b-downloads.md#notes-for-later-steps) | Modify | Links to this design in their notes for step 13 |
| 69 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements |
| 70 | [`.claude/rules/angular.md`](../../.claude/rules/angular.md) | Modify | Who owns the three packages. Map files on the phone are read as a whole. The position is never stored or sent. |
| 71 | [`.claude/rules/rust-core.md`](../../.claude/rules/rust-core.md) | Modify | The rule for crags, and the new place of counting climbs |
| 72 | [`.claude/rules/data-licensing.md`](../../.claude/rules/data-licensing.md) | Modify | Map files come only from `import:map`. Every map shows "© OpenStreetMap contributors, Protomaps, ESA WorldCover". |
| 73 | [`.claude/agents/licensing-reviewer.md`](../../.claude/agents/licensing-reviewer.md) | Modify | Checks the rules of file 72 |

### Component details

#### The table

```sql
-- The current map file of each region. The file is in the folder BETA_MAPS.
CREATE TABLE map_file (
    region      text PRIMARY KEY,
    -- The region, the time of the data and the SHA-256 value of the content.
    name        text NOT NULL,
    bytes       integer NOT NULL CHECK (bytes > 0),
    south       double precision NOT NULL,
    west        double precision NOT NULL,
    north       double precision NOT NULL,
    east        double precision NOT NULL,
    -- Of the OSM data in it.
    data_time   timestamptz NOT NULL,
    -- The Protomaps build that it was cut from, such as 20270101.pmtiles.
    build       text NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now()
);

COMMENT ON TABLE map_file IS
    'Cuts of Protomaps builds. Contains information from OpenStreetMap, © OpenStreetMap contributors, ODbL 1.0, and ESA WorldCover, CC BY 4.0.';
```

#### The import

```rust
// map.rs of beta-ingest
/// Above this, a phone may not be able to read the file as a whole.
const MAX_BYTES: u64 = 25_000_000;

/// What `pmtiles show` says about a file, and the build that it is from.
pub struct MapInfo { pub area: MapBox, pub data_time: String, pub build: String }

/// The newest build with version 4, from the text of `builds.json`, such as `20270101.pmtiles`.
pub fn newest_build(builds: &str) -> Result<String, Error>;
/// From the answers of `show --header-json` and `show --metadata`. Fails if these are not
/// vector tiles with zoom 0 to 15 and this box.
pub fn read_info(header: &str, metadata: &str, region: &Region, build: &str) -> Result<MapInfo, Error>;
/// Copies the file into the folder under its name, and writes the row.
pub async fn store(pool: &PgPool, region: &Region, file: &Path, info: &MapInfo, folder: &Path) -> Result<Stored, Error>;
```

**The tool:**

```sh
docker run --rm --volume <folder>:/out <BETA_PMTILES_IMAGE> \
  extract https://build.protomaps.com/<build> /out/<region>.part --bbox=<west>,<south>,<east>,<north>
# and then, with the same start:
  verify /out/<region>.part
  show /out/<region>.part --header-json
  show /out/<region>.part --metadata
```

*   `package.json` has the image in `config`, as that of the database: `protomaps/go-pmtiles@sha256:06574f01f55a78f78f887bc7ebf729a5c093c0d6e17d9876300cfcb0758b59d3`, which is version 1.31.2.
*   **The box** may differ by 0.000001 degrees, because the tool rounds it.
*   **`data_time`** is `planetiler:osm:osmosisreplicationtime` in the metadata, such as `2027-01-01T04:00:00Z`. In the name of the file it has only its 14 digits, in UTC.
*   **The command checks the size,** the output of the tool, and deletes `<region>.part` at the end, also after an error. A `.part` file from an import that was interrupted is overwritten when the import runs again.
*   **`store` only copies:** it writes `<name>.part` and renames it, as for photos. If the file is already there with the same length, it stays. If only the row is there, the file is written again. The file comes before the row, so a row never names a file that was not complete.

#### Sending a map file

*   `/v1/maps/{name}` gives 404 if [`is_map_name`](#the-rules-in-beta-pack) says no, so no other name reaches the file system. Then `ServeFile` of `tower-http` answers: 200, 206 for a part, 416 for a part that does not exist, and 404 if there is no file. The handler turns this 404 into `Error::NotFound`, so that it has the JSON of all errors.
*   The answer has `Cache-Control: public, max-age=31536000, immutable`, because a file never changes, and the type `application/vnd.pmtiles`. The handler sets both. The file is not compressed: the tiles already are.

#### The rules in `beta-pack`

```rust
// area.rs of beta-core
/// From this distance on, the records of an area disagree about its position.
const APART_METRES: f64 = 200.0;
impl Area {
    /// The largest distance in metres between the positions of two records. `None` if it is
    /// not more than `APART_METRES`.
    pub fn places_apart(&self) -> Option<f64>;
}

// map.rs of beta-pack
/// A map file, in the answer of `/v1/map` and in a pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MapRow {
    pub name: String, pub bytes: u32,
    pub south: f64, pub west: f64, pub north: f64, pub east: f64,
    pub data_time: String,
}

/// Every area with a position and with a climb that is sorted directly into it. By ID.
/// `areas` has only those that can be a crag. The reader gives those inside the pack.
pub fn crags<'a>(
    children: &BTreeMap<Uuid, Vec<Child>>,
    parents: &BTreeMap<Uuid, Vec<(Option<Uuid>, bool)>>,
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
) -> Vec<CragEntry<'a>>;

/// A region in lower case, 14 digits, and 64 hexadecimal digits in lower case, with `_`
/// between them, and `.pmtiles` at the end. A region has only letters, digits and `-`.
pub fn is_map_name(name: &str) -> bool;

// json.rs
#[derive(Serialize)]
pub struct CragEntry<'a> {
    #[serde(flatten)]
    area: AreaEntry<'a>,
    /// `Area::places_apart`, in whole metres.
    places_apart: Option<u32>,
    /// All areas above, each once and without itself. Sorted.
    above: Vec<Uuid>,
}
```

*   **`children` and `parents`** are the links of the tree from both directions, as the [reader](../../crates/beta-pack/src/reader.rs) already has them. In `parents`, the `bool` says if the area is placed there. The server makes both from `whole_tree`, which is one query.
*   `climb_count` counts at any depth, and a climb in two areas once. `Reader::climb_counts` moves here, so that both use it.
*   `first_climbs` is always empty. It would need all climbs.
*   `is_placed` is that of the page of the area (`tree::above`), and `false` without a link.
*   Loops end, as everywhere in the tree: each area is visited once.
*   `places_apart` uses `osm_join::metres`.
*   The check of 64 digits is shared with `is_image_name`.
*   **In a pack,** `maps` is `Option<Vec<MapRow>>` with `#[serde(default)]`. `None` (`null` in JSON) means that the pack is older than this step. An empty list means that no region of the area has a map file. The reader drops files whose name is not valid, because the app uses it as the name of a file.
*   **`Contents`** gets `crags: Vec<CragEntry>` and `maps: Option<Vec<MapRow>>`.
*   The answer of `/v1/map` is `{ license, attribution, crags, maps }`, with `maps` by name.

#### The downloads

```ts
// api-types.ts
export interface MapFile {
  readonly name: string;
  readonly bytes: number;
  readonly south: number; readonly west: number; readonly north: number; readonly east: number;
  readonly data_time: string;
}
export interface CragEntry extends AreaEntry {
  readonly place: Place;
  readonly places_apart: number | null;
  readonly above: readonly string[];
}

// map-name.ts
/** From `<region>_<time>_<SHA-256>.pmtiles`. `undefined` for any other text. */
export function readMapName(name: string): { readonly region: string; readonly time: string } | undefined;

// downloads.ts
export interface Contents extends Answer {
  // …as before, and two fields that an `info` file from before this step does not have:
  readonly crags?: readonly CragEntry[];
  /** `null` if the pack is older than the maps. */
  readonly maps?: readonly MapFile[] | null;
}
export interface Download {
  // …as before, but `missing` tells maps and photos apart:
  readonly missing: {
    readonly photos: number;
    readonly maps: number;
    /** For each missing map, an older one of its region is on the phone. */
    readonly hasOlderMaps: boolean;
    readonly bytes: number;
  };
  /** `null` if the download does not know. An update helps. */
  readonly mapCount: number | null;
}
export class Downloads {
  /** The names of the newest map of each region on the phone. */
  readonly maps: Signal<readonly string[]>;
  /** The content of one of them. */
  openMap(name: string): Promise<Blob>;
}
```

*   **Images and map files are loaded and checked by the same code:** a list of files, each with its folder, name, size, SHA-256 value and request. For an image, the whole name is the SHA-256 value, and for a map the last part.
*   **Comparing maps:** the time in a name has 14 digits, so two of them can be compared as texts. With the same time, the map that the pack names counts as there only if the phone has a map of this time.
*   **Order in an update:** it does not change. The new pack is stored after the question, and then the files are loaded. The [three rules](#downloads-with-a-map) alone keep the old map.
*   **The clean-up** also covers `maps/`. As before, nothing is removed if an `info` file can't be read, or if the folder `maps/` could not be listed.
*   **`PACK_FORMAT` and `INFO_VERSION` stay 1.** `readInfo` does not check the new fields.
*   **Sizes:** `totalBytes` counts each map on the phone once. The size is that in an `info` file that names it. If none names it any more, because the newer download was deleted, the size of the map that the other download names is used instead. The row of a download has the sizes of its pack, images and maps, without what is missing.
*   **`Activity`** has `photos` and `maps` in place of `count`.

**The texts:**

| Case | Question | Not complete |
|---|---|---|
| 1 map, and 0, 1 or 4 photos | "Map, …"; "Map and 1 photo, …"; "Map and 4 photos, …" | "the map is missing"; "the map and 1 photo are missing"; "the map and 4 photos are missing" |
| 2 maps, and 0 or 4 photos | "2 maps, …"; "2 maps and 4 photos, …" | "2 maps are missing"; "2 maps and 4 photos are missing" |
| Only photos | As today | As today |
| An older map is on the phone | As above | "the new map is missing", and in place of "2 maps": "2 new maps" |

#### The services

```ts
// server.ts of the app
/** All crags and map files. Call it in an injection context. */
map(): HttpResourceRef<MapAnswer | undefined>;
/** A part of a map file. Fails after 10 s. */
mapPart(name: string, offset: number, length: number): Promise<ArrayBuffer>;

// map-data.ts
export interface Crag extends CragEntry {
  /** The date of the download it is from, or `null` if it is from the server. */
  readonly downloadedAt: string | null;
  /** The server has a hazard for it, and the download has none. */
  readonly hasNewHazard: boolean;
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
export type MapSource =
  | { readonly isOnPhone: true; readonly name: string }
  | { readonly isOnPhone: false; readonly file: MapFile };

// map-tiles.ts
@Service() export class MapTiles {
  /** Keeps the files that are already open. */
  use(files: readonly MapSource[]): void;
  /** `undefined` if no file has it. Fails if only the network is missing. */
  tile(zoom: number, x: number, y: number, cancelled?: AbortSignal): Promise<ArrayBuffer | undefined>;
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
  readonly chosen: (ids: readonly string[]) => void;
  /** Not called while the map follows the climber. */
  readonly moved: (view: View) => void;
  readonly failed: (problem: 'not drawn' | 'not allowed' | 'no position') => void;
  readonly located: () => void;
}
export interface MapViewApi {
  setCrags(crags: readonly Crag[]): void;
  /** Loads the tiles again, because there are new files or a network. */
  reloadTiles(): void;
  remove(): void;
}
/** Loads MapLibre and draws the map. Tests provide a fake one. */
export const MAP_VIEW: InjectionToken<(options: MapViewOptions) => Promise<MapViewApi>>;
```

*   **`MapTiles`** gives `pmtiles` a source of its own: an object that returns the bytes from a start with a length. For the phone it cuts them out of the `Blob`, and for the server it calls `Server.mapPart`.
*   **Which files are asked:** from zoom 8 on, only those whose box touches the tile. Below zoom 8, the tiles of a file reach far beyond its box, so every file is asked until one has the tile. The box of a file on the phone comes from its own header, because an `info` file may name another version.
*   **A file on the phone that can't be read is skipped,** with a message in the console. Then the server is asked.
*   **MapLibre gets the tiles through `addProtocol`,** with addresses such as `beta://12/1096/1580`. A tile that no file has is an empty `ArrayBuffer`, which draws nothing. If the network is missing, the promise fails, and the page calls `reloadTiles` with the event `online` of the browser.
*   **The worker:** `setWorkerUrl` with `map/maplibre-gl-worker.mjs`, from `document.baseURI`, as for the WASM packages. The CSS file of MapLibre has 71 KB, more than the limit for a component. So `map-view.ts` adds it as a `<link>` when it starts.
*   **Options of the map:** `attributionControl: false`, `dragRotate: false`, `pitchWithRotate: false` and `maxZoom: 18`. Rotation with two fingers and the keyboard is off. The page draws the attribution itself, as an element on the lower edge of the map.
*   **The back button:** after each movement, the page writes the view into the state of the history entry, with `Location.replaceState`, the same address and the state that is already there. If the state has a view, the map starts with it. The address never contains a position.
*   **Waiting for downloads:** the page waits until `listState` is not `'reading'`, at most 3 s, and only if `Downloads.isAvailable`. In a browser it does not wait. `'failed'` counts as no downloads.
*   **"In a download"** means that `contents.ids` of a readable download has the chosen area, and not that the area itself was downloaded.
*   **For the browser tests,** `map-view.ts` writes two attributes on the container after each event `idle`, until both are above 0: `data-tiles` with the number of drawn objects from our tiles (`queryRenderedFeatures` without the layers of the crags), and `data-points` with the number of points and groups on the screen.

#### The look of the map

The colors are constants in `map-style.ts` and no CSS variables, because the style of a map can't read those. The two lines were tried with our data.

| What | From the tiles | Look |
|---|---|---|
| Everything else | `layers('base', namedFlavor('light'), { lang: 'en' })` | Unchanged. The symbols come from `map/light`. |
| Cliffs, from zoom 12 on | Layer `earth`, `kind` is `cliff` | A line in `#6b4f3a`, 0.8 pixels wide at zoom 12 and 2.5 at zoom 16 |
| Footpaths, from zoom 12 on | Layer `roads`, `kind` is `path` | A dashed line (2, 1.5) in `#8a3b12`, 1 pixel wide at zoom 12 and 2.2 at zoom 16. `#8c8c8c` if `access` is `no` or `private`. |
| Parking, from zoom 14 on | Layer `pois`, `kind` is `parking` | "P" in `#1f4e9c`, 13 pixels, with a white edge |
| Crags | Our crags, type `geojson` with `cluster: true`, `clusterRadius: 40` and `clusterMaxZoom: 14` | A circle in `#14213d` with a white edge of 2 pixels: 8 pixels in radius, and 14 for a group with its number in white |
| Names of crags | The same | Below the point, 13 pixels, black with a white edge. MapLibre leaves out names that would overlap. |

*   Cliffs and footpaths are below the first layer with names.
*   **The page:** the map is 65% of the height of the screen (`65dvh`), and at least 240 pixels. The first view keeps 40 pixels of distance to the edges.
*   **All buttons on the map are at least 44 pixels** wide and high. The ones of MapLibre have 29, so `map.scss` changes them.

#### The permissions

```xml
<uses-permission android:name="android.permission.ACCESS_COARSE_LOCATION" />
<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
<!-- Without these, Google Play hides the app on devices without GPS. -->
<uses-feature android:name="android.hardware.location" android:required="false" />
<uses-feature android:name="android.hardware.location.gps" android:required="false" />
```

*   The `GeolocateControl` of MapLibre gets `enableHighAccuracy: true`, `timeout: 30000`, and `trackUserLocation: true`. Code 1 of its event `error` means "not allowed", and all others "no position". `located` is called for each position.
*   **After code 1, the control switches its button off for good.** So `map-view.ts` then removes it and adds a new one.

#### A trial with a large map file

Step 4 tries the limit of 25 MB on the phone. Cut a larger box with `pmtiles extract` until the file has 24 to 25 MB, for example around Lexington, Kentucky. Store it with the plugin for files, read it as a `Blob`, and draw it, all in the developer tools of the app. If one of these fails, lower `MAX_BYTES` to the largest size that works, and change the numbers in this document. Delete the file from the phone after that.

### Test data

`fixtures/map/made-up-wall.pmtiles` is a real cut of the map, with 0.01 degrees to each side of 37.7003, -83.7003, the position of the made-up crag "Made-up Wall" in [`fixtures/api/`](../../fixtures/README.md). It has only zoom 12 to 15, because each tile of the low zooms has 50 to 180 KB. It has 66,515 bytes with the build of 2027-01-01, and is made with this command:

```sh
docker run --rm --volume <folder>:/out <BETA_PMTILES_IMAGE> \
  extract https://build.protomaps.com/20270101.pmtiles /out/made-up-wall.pmtiles \
  --bbox=-83.7103,37.6903,-83.6903,37.7103 --minzoom=12
```

It is under the [licenses of the tiles](#making-a-map-file). Protomaps keeps a build for about a week, so use a newer one if this one is gone.

*   The tests call `store` with a `MapInfo` that they make themselves. The command could not import this file, because its zooms start at 12.
*   `fixtures/api/map.json` and `pack.json` have this file under the name that `store` gives it.
*   "Long Wall" contains only "Made-up Wall" and has no climbs of its own. So it has no point, unlike the real "Long Wall" in the drawing above.
*   "Far Wall" is 14 km away, outside of this file. So the browser tests open the map from "Long Wall" and not from the region.

### Test cases

**The import and the server** (step 1):

| Case | Expected |
|---|---|
| `builds.json` with the versions 4.15.2, 5.0.0 and 4.9.0 | The newest build with version 4, by its date |
| `builds.json` without a version 4; with another format | An error that says so |
| The output of `show` for a real file; with pictures as tiles; with zoom 12 to 15; with another box; without the time | The values; an error for each of the others |
| A file above 25 MB | An error that names the limit |
| `store` for a region without a map; the same file again; the same, but the file is gone; another file | A row and a file; nothing changes; the file is there again; a new row, and both files |
| The input of `store` | It is still there |
| `is_map_name` with a valid name; with `../`, capital letters, 63 digits, 13 digits, no region, another ending | `true`; `false` for each |
| `/v1/maps/<name>` | 200, all bytes, and `immutable` |
| The same with `Range: bytes=0-126`; with a range after the end | 206 and 127 bytes; 416 |
| A name that is not valid; a valid one without a file | 404 as JSON for both |
| The server with a database of version 7 | The error names `map_file` |
| `map` with `--file`; with `--accept-missing` | The usage |

**Crags and packs** (step 2):

| Case | Expected |
|---|---|
| Two records 199 m, and 201 m apart; one record; three records | `None`; 201; `None`; the largest distance |
| An area with a climb that is sorted into it; only with climbs that are not sorted; only with areas | A crag; none; none |
| An area with a sorted climb, but without a position | None |
| A crag in two areas | Once, with both in `above`, and without itself |
| A climb in two areas of the same crag | Counted once |
| A loop in the tree | It ends |
| The crags of `pack.json` | The same as in `map.json`, for the areas inside |
| A pack of an area in one region; above two regions; in a region without a map file | One map file; both; an empty list |
| A pack without `maps` | `null`, and all other answers as before |
| A map file with the name `../x.pmtiles` in a pack | Left out |

The existing test `what_is_unknown_is_left_out` shows that older versions of the app can read the new packs.

**Downloads** (step 3):

| Case | Expected |
|---|---|
| A new download with a map and 2 photos | The question "Map and 2 photos, …". The map is requested first. |
| A second download in the same region | The question has no map |
| The map gives 404; another size; another SHA-256 value | The photos are stored, and "the map is missing" |
| An update with a newer map, and "Cancel" at the question | The old pack and the old map |
| The same, but the network ends, or the climber cancels, while the map is loaded; then a new start of the app | "The new map is missing". `maps` has the old one, and its file is there, also after the start. |
| The new map is complete | The old file is gone |
| Two downloads share a map, and only one is updated | Both are complete, with the new map. The old file is gone. |
| Then the updated one is deleted | The other one is complete, with the new map |
| The last download of a region is deleted | Its map is gone |
| A download that can't be read, and two maps of one region | Both files stay |
| An `info` file without `crags` and `maps` | It answers as before. `mapCount` is `null`, and nothing is missing. |
| `maps` is an empty list | Complete, and `mapCount` is 0 |
| The size of a download, with the map and while it is missing; `totalBytes` with a shared map | With the map; without; the map counts once |
| Each row of the [table of texts](#the-downloads) | Its texts |

**The page** (step 4):

| Case | Expected |
|---|---|
| A crag in a download and on the server; in two downloads | The one of the download; of the newest |
| The server has a hazard, and the download none; both; only the download | `hasNewHazard`; not; not |
| The chosen area is itself a crag; has crags below it; is in a larger download | The view has this crag; has them; starts at once |
| The server answers later | The crags of the downloads are there first, and the view does not jump |
| No server, with downloads; without | The text about the downloads; the error with "Try again" |
| An area without crags; no area in the address | All crags, and "This area has no crags on the map."; all crags without a text |
| Not in the app, where `listState` stays `'reading'`; in the app, where the list does not come | The map starts at once; after 3 s |
| Each row of the [messages about the map](#what-the-climber-sees) | Its text |
| A tile that is in a file on the phone and in one on the server | No request |
| A tile that no file has; a file on the phone that can't be read; no network | Empty; the server is asked; an error, and `reloadTiles` after `online` |
| One, two and no points near the tap | One entry; two; none |
| A crag with `places_apart`; from a download; with a new hazard | The three texts |
| Files of 1 January and 1 March | The attribution has 1 January |
| A view in the state of the history | The map starts with it |
| `lengthUnit` is `null`, `'m'` or `'ft'` | Metres; metres; feet |
| The style | Has lines for cliffs and footpaths, and no address of another server |
| MapLibre can't be loaded, or there is no WebGL | "This device can't show the map." |

**The position** (step 5):

| Case | Expected |
|---|---|
| Not allowed; no position after 30 s; then a position | The text about the permission; the text about the unknown position; no text |
| Not allowed, and another tap on the button | It asks again |
| The map follows the climber | The state of the history does not change |
| The page is left while the map follows | `clearWatch` is called |

**Browser** (steps 4 and 5, `app/e2e/map.spec.ts`):

| Case | Expected |
|---|---|
| From the page of "Long Wall" to the map, and a tap on the point in the middle | `data-tiles` and `data-points` are above 0. The entry "Made-up Wall", and then its page. |
| Back from there, after the map was moved | The same view, compared by the state of the history |
| Download "Red River Gorge", stop the server, load the app again, and open the map from "Long Wall" | `data-tiles` and `data-points` are above 0. No request reaches the server. |
| All requests of the page | Only to the app and the server |
| A window of 320 × 568 pixels, with one crag in the list | The map has at least 240 pixels in height. All buttons and links are at least 44 pixels high. The attribution is completely visible on the map. |
| With the made-up place 37.7003, -83.7003, and the permission; without it | The dot of MapLibre is on the map; the text |

Pictures are not compared, because fonts differ between computers.

### Verification Plan

Start with the database of [Phase 2b](phase-2b-downloads.md#verification-plan), and make a [backup](../../README.md#the-database) first. The values from before this phase were measured at the [end of Phase 2b](../research/osm-openbeta-data-coverage.md#downloads), and the app has not changed since.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| `test:e2e` on Chromium 119 | Passes |
| `import:map` for both regions | 10.4 MB and 3.1 MB, each in less than 1 minute |
| `check:packs` | No difference, also for the crags, and no crag outside of the maps |
| `/v1/map` | 252 crags and 2 map files. 11 crags have `places_apart`, at most 685. With a debug build, the median of 20 requests is at most 300 ms. |
| Size of the package `beta-pack` | At most 15 KB more than 538,661 bytes |
| JavaScript that the start of the app loads | At most 5 KB more than 375,938 bytes, not compressed |
| Size of the APK, after a clean build | At most 1.5 MB more than 5.34 MB |
| Start of the app on the phone, `adb shell am start -W`, 5 times, with the downloads of Kentucky and Vermont | The median of `TotalTime` is at most 20 ms longer than 324 ms |
| **On the phone, in step 4:** install the new version over the old one | The downloads still open in airplane mode. Their pages say "This download has no map yet." |
| Update Kentucky and Vermont | The questions "Map, 10.4 MB" and "Map, 3.1 MB" |
| Airplane mode, start the app again, and open the map from "Red River Gorge" | The map with all its crags after at most 1.5 s. Zoomed in on a crag, footpaths and cliffs are visible. |
| [A map file of 25 MB](#a-trial-with-a-large-map-file) | It can be stored, read and drawn |
| Zoom and move with two fingers for 10 s, with the developer tools | At most 5% of the frames are slower than 33 ms |
| Zoom out to the USA, and then in on Vermont | Both regions are there |
| Tap a crag, open it, and go back | The same view |
| **In step 6:** run `import:map` again with a newer build, update Kentucky, and swipe the app away while the map is loaded | After the next start: "the new map is missing", and the old map is drawn in airplane mode. "Continue" loads the new one, and then `maps/` has only one file for the region. |
| The position, outside, in airplane mode | The dot is where the author stands. Note the time and the accuracy. |
| "Don't allow", and the location of the phone off | The two texts. After allowing it in the settings, the button works. |
| Delete Kentucky | `maps/` has only the file of Vermont |
| Watch all requests of the app while the map is used | Only our server, and no position in an address |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the page of the map | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts and sizes can differ. The author explains every difference.

### Notes for later steps

File 67 adds these to the build plan:

| Step | Note |
|---|---|
| Each new region | Run `import:map`, and then `check:packs`, which reports crags outside of the map. Check the size. Above 25 MB, it needs a smaller box, the [shape of its crags](#alternative-c-one-file-for-each-region-in-the-shape-of-its-crags) or a [cut for each area](#alternative-b-a-cut-for-each-area). Measure `/v1/map`: with a few thousand crags, it should answer only for a part of the map. |
| 14, search | Filters can also apply to the map, but the crags don't have grades yet. The design of [Phase 2d](phase-2d-search-and-filters.md#non-goals) leaves this for later, and its [index](phase-2d-search-and-filters.md#notes-for-later-steps) has what the map needs. |
| 15, offline audit | Check what the map shows without a network, outside of all downloads |
| 25, accounts | The released app loads map files over HTTPS. Limit these requests. Don't log which parts of a map file an IP address asks for. Map files can move to object storage, which can send parts too. Update the maps with a timer, and delete files that are older than the current one. |
| 28, dark mode | `@protomaps/basemaps` has a dark style |
| First release | The privacy policy must say that the position stays on the phone, and what our server can see. Google Play asks about the location permission. From then on, maps of this version are on phones: before the style needs another version of the tiles, decide what the app does with them. |
| 29, deltas | A new map file is loaded as a whole |
| 30, near me | The button for the position exists. Parking and paths are in the map. |
| iOS | Needs a text that explains the use of the location (`NSLocationWhenInUseUsageDescription`) |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
