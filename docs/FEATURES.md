# Beta Bank — Feature Specification

> Status: draft · Last updated: 2027-01-02
>
> Build order: [designs/PLAN-OVERVIEW.md](designs/PLAN-OVERVIEW.md)

## 1. Vision

Beta Bank is a mobile-first app for **outdoor** climbers. You can download areas, routes and photo topos for full **offline** use at the crag. You can also **draw route lines on topo photos directly on your phone**. Like [openclimbing.org](https://openclimbing.org), it is built on **open data**. Route data comes from open-source databases, and user contributions flow back to those open databases rather than into a private silo.

### Decisions so far

| Decision | Choice |
|---|---|
| Scope | Outdoor routes only (sport, trad, boulder, multi-pitch, alpine rock). No gyms. |
| Audience | Many users, so we need accounts, a backend and sync. |
| Topo drawing | Done on the phone, in the app. |
| Platforms | Android first, then iOS. |
| Stack | Angular UI, Rust compiled to WebAssembly for core logic, Rust backend. |
| Data model | Follow openclimbing.org: OpenStreetMap for route data, Wikimedia Commons for topo photos. |
| Launch region | North America first. The app stays usable in other regions. |
| OSM write-back | Edits are reviewed in Beta Bank before they are sent to OSM (see [§2.3](#23-data-strategy), point 5). |

### Platform delivery

The app ships as an **Angular app wrapped with Capacitor** and is published to Google Play first, then the App Store.

- A plain PWA was rejected as the main target because browsers, especially iOS Safari, can evict offline storage. Large offline image sets need real filesystem storage, which Capacitor's Filesystem API provides.
- The same Angular build can still run as a web app for desktop browsing and editing.

---

## 2. Open climbing data sources (research)

Researched on 2026-12-10. Licenses and API access change over time, so **check each source's current terms before shipping an importer.**

### 2.1 Usable open sources

| Source | What it has | Data license | Access | Notes |
|---|---|---|---|---|
| **OpenStreetMap (OSM) climbing tags** | Crags, sectors, routes, grades, bolt counts, lengths, geometry | **ODbL 1.0** (share-alike; attribution required) | Overpass API for queries, OSM API v0.6 for editing (OAuth 2), planet/regional extracts (Geofabrik) | The base layer that openclimbing.org uses. Main tags: `sport=climbing`, `climbing=crag/area/route/route_bottom/route_top`, `climbing:grade:{uiaa,french,yds_class,font,hueco,…}`, `climbing:bolts`, `climbing:length`. Multi-pitch routes are modeled with relations. Coverage is strongest in Central Europe, especially Czechia. |
| **Wikimedia Commons** | Topo photos | Per file, mostly **CC BY-SA 4.0** / CC BY / CC0 | MediaWiki API, uploads through OAuth | openclimbing.org stores topo photos here. OSM features link to photos with `wikimedia_commons=File:…`. |
| **`wikimedia_commons:path` (OSM tag)** | Route line drawn over a Commons photo | ODbL (it is an OSM tag) | Comes with the OSM data | Holds X,Y points normalized to 0–1 and separated by `\|`. A letter after a point is a marker, and a `:` means that the segment to the next point is dotted. It is the de facto open topo-line format from OsmAPP/openclimbing. **Beta Bank should read and write this format.** There is an open RFC about lines breaking when the image is replaced, and a versioned `oldid` variant has been proposed. |
| **OpenBeta** | About 230k climbs (Nov 2026 export), mostly North America, with area hierarchy, grades, descriptions, FA | **CC0** for climbing data (photos and code excluded); API code is AGPL-3.0 | GraphQL API (`https://api.openbeta.io`, introspection enabled); weekly **Parquet exports** (`OpenBeta/parquet-exporter`); `OpenBeta/climbing-data` repo | The best source for US coverage. CC0 means no share-alike obligations. The project is active in 2026 (new Android app, iOS in development). Reported climb counts jumped between exports, so validate them when importing. The API has the order of routes along the wall and area IDs, and the export has neither. The grade tables from [`OpenBeta/sandbag`](https://github.com/OpenBeta/sandbag) are separate: they are under the MIT license, and [copied into `beta-core`](../crates/beta-core/data/sandbag/README.md). |
| **cruxle.org** | Photo topos and routes, wiki-style | **Creative Commons** (exact variant not confirmed); software AGPL | No documented public API found | Possible source for photos and topos. The exact CC license needs checking before any import. |
| **RockTopo (rocktopo.org)** | German-language crag topos | **Creative Commons** (contributors license their work as CC) | No documented API found | Small, regional. Possibly worth importing by hand with attribution. |
| **Camptocamp.org** | Alpine, rock and multi-pitch routes, mainly the Alps/Europe | **Not verified.** Believed to be CC BY-SA, but our searches did not confirm it | Public REST API (not verified in this research) | A strong candidate for alpine and multi-pitch routes in Europe. **Check the license and API terms before use.** |

### 2.2 Closed or restricted (do not use as data sources)

| Source | Status | Why we exclude it |
|---|---|---|
| **Mountain Project** | The official API is closed to new developers. A third-party scraper says undocumented JSON endpoints exist. | Proprietary, with ToS restrictions. In 2021 Mountain Project made copyright claims against OpenBeta over imported data (covered by the EFF). **No scraping, no imports.** |
| **theCrag** | Content is CC BY-NC-SA. The API needs a negotiated legal agreement plus an API key. The logbook API gives read-only access to your *own* logbook and needs supporter status. | The NC (non-commercial) clause plus the negotiated access rules out bulk import. A later option: **let users import their own theCrag logbook**. |
| **UKClimbing** | About 24k crags and 630k+ climbs, all user-contributed | No public API or open-data license found. |
| **27crags**, **Vertical-Life / 8a.nu** | Proprietary | No open API found. Vertical-Life supports ascent exports, so a later option is **importing a user's own ascent export**. |

### 2.3 Data strategy

1. **The canonical model follows OSM's climbing schema.** Our internal structure (area, crag, boulder, route) maps one-to-one onto OSM tags and relations, so edits can be written back to OSM.
2. **OSM is the primary source,** pulled through Overpass or regional extracts into our backend.
3. **OpenBeta fills coverage gaps,** mainly in North America. Because its data is CC0, it can be merged into an ODbL database without conflict.
   - Pushing OpenBeta data *into OSM* is a separate step. It must follow the OSM [Import Guidelines](https://wiki.openstreetmap.org/wiki/Import/Guidelines), which require community discussion first. Until that happens, keep OpenBeta records separate and mark them with their source.
4. **Licensing consequence:** our merged route database contains OSM data, so it is an ODbL derivative database. It **must stay ODbL** and show attribution ("© OpenStreetMap contributors", "OpenBeta", plus photo authors and licenses). User-uploaded topo photos go to Commons under CC BY-SA 4.0, or stay in our storage under a license the user picks when uploading.
   - **Photo credit:** the author, or the text in [`Attribution`](https://www.mediawiki.org/wiki/Extension:CommonsMetadata) if the photo has one, the license name with a link to the license, a link to the file page on Commons, and a note if we changed the image, for example by resizing it.
5. **Write-back, as openclimbing.org does it:** route edits are sent to OSM through the user's own OSM account, using OAuth 2. Unlike openclimbing.org, edits are first reviewed in Beta Bank. Who reviews them is not decided yet ([open question 3](#6-open-questions)). Photos are uploaded to Wikimedia Commons. Paths are saved as `wikimedia_commons:path`. Users without an OSM account can save edits locally or privately and publish them later.
6. **Provenance on every record:** source, source ID, license and last sync time. A route has local edits if one of its records comes from a user.
7. **Offline base maps:** the OSM tile usage policy **forbids bulk or offline downloads from `tile.openstreetmap.org`**. Our tiles come from [Protomaps](https://docs.protomaps.com/basemaps/downloads), which makes a map of the world from OSM each day, and our own server sends them (decided 2027-01-01, [design](designs/phase-2c-map-view.md)). `import:map` cuts one file for each region. The tiles contain OSM data under the [ODbL](https://opendatacommons.org/licenses/odbl/1-0/), Natural Earth, which is in the public domain, and the ground cover of [ESA WorldCover](https://esa-worldcover.org/en/data-access) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Every map shows "© OpenStreetMap contributors, Protomaps, ESA WorldCover".

---

## 3. Features

Priority tiers: **MVP** is the first Android release, **v1** is the public release with iOS, and **Later** is a backlog.

### 3.1 Browse and discover

| # | Feature | Tier |
|---|---|---|
| B1 | Area hierarchy: Country → Area → Crag → Sector → Route (plus boulders and problems) | MVP |
| B2 | Map view of crags and sectors, with offline vector tiles for downloaded regions | MVP |
| B3 | Route detail: name, grade (original system plus your preferred one), type, length, bolts/gear, pitches, description, FA, source and license | MVP |
| B4 | Search by name, plus filters for grade range, type, sector and "has topo"; all of it works offline | MVP |
| B5 | Grade conversion between UIAA, French, YDS, British, Font, Hueco and others | MVP |
| B6 | "Near me": crags sorted by distance using GPS (works offline). The app then starts at the climber's position if it is known (decided 2026-12-25). | v1 |
| B7 | Crag info: rock type, aspect, sun/shade, season, access notes, seasonal closures (for example bird nesting) | v1 |
| B8 | Weather forecast per crag (when online) | Later |

B1 and B3 have worked **online only** since 2026-12-25 ([design](designs/phase-1d-area-and-climb-screens.md)). Since 2026-12-26 they show the preferred grade ([design](designs/phase-1e-grade-system-and-units.md)), with the conversion of B5 between YDS, French and UIAA, and between the V scale and Font. Until B6, the app starts at the first area that offers a choice.

B2 works since 2027-01-01 ([design](designs/phase-2c-map-view.md)): each area has a link to a map of all crags, which starts at this area. It shows crags and no single climbs, because many climbs have only the position of their crag. The map already shows the position of the climber, so this part of B6 is in the MVP (decided 2027-01-01).

B4 works since 2027-01-02 ([design](designs/phase-2d-search-and-filters.md)), in the downloads without a network, and on the server for everything else. One page finds climbs and areas by name, also with a typo, and climbs by grade, type and "has topo". A link on the page of each area limits it to this area, which is the filter for a sector. The filters don't apply to the map.

### 3.2 Offline

| # | Feature | Tier |
|---|---|---|
| O1 | Download a crag or area: routes, topo photos (in a size that fits the device), path overlays and map tiles | MVP |
| O2 | Show download size before downloading; a storage manager to list and delete downloads | MVP |
| O3 | Background update of downloaded areas using deltas (changed records only) | v1 |
| O4 | Full app use with no network: browse, search, topos, logbook, drawing | MVP |
| O5 | Outbox for offline edits that syncs automatically when the phone is back online | MVP |
| O6 | Approach info: parking and crag coordinates, approach description and an optional GPX track; "Navigate" opens the system map app | v1 |

O2 works since 2026-12-31 ([design](designs/phase-2b-downloads.md)), and O1 since 2027-01-01, when the [map](designs/phase-2c-map-view.md#downloads-with-a-map) was added: the Android app downloads any area as a [pack](designs/phase-2a-region-packs.md) with its photos and the map of its region. B1, B2, B3 and T1 then work without a network inside it.

### 3.3 Topos and drawing on the phone

| # | Feature | Tier |
|---|---|---|
| T1 | Topo viewer: photo with vector route lines, pinch-zoom, tap a line to choose its route and then open it, highlight one route | MVP |
| T2 | Take a photo or pick one from the gallery; it is resized and compressed on the device (Rust/WASM) before saving or uploading | MVP |
| T3 | **Draw a route line with your finger:** add, move and delete points, and smooth the line into a curve | MVP |
| T4 | Markers on the line: bolt, anchor/belay, piton, sling, unfinished, crux, start, top. The first five are point suffixes in openclimbing's path format (`B`, `A`, `P`, `S`, `U`, see the [OsmAPP source](https://github.com/zbycz/osmapp/blob/24ec893f9fffca1270f2eb390cb2bb65b76c7953/src/components/FeaturePanel/Climbing/utils/boltCodes.ts)). Crux, start and top are not part of the format, so step 22 of the [plan](designs/PLAN-OVERVIEW.md#phase-4-drawing-topos-on-the-phone-the-main-differentiator) must decide how to store them | MVP |
| T5 | Magnifier/loupe under the finger for precise placement; undo/redo | MVP |
| T6 | Several routes on one photo, numbered labels, line colors by grade | MVP |
| T7 | Import and export [`wikimedia_commons:path`](#21-usable-open-sources) so topos work with OSM and openclimbing | MVP |
| T8 | Publish the topo: upload the photo to Wikimedia Commons and save the path to OSM through the user's accounts | v1 |
| T9 | Multi-pitch topos: belay stations and pitch segments, each with its own grade | v1 |
| T10 | Private sketches: personal beta marks on a topo (hand/foot holds, notes) that are never published | v1 |

T1 has worked **online only** since 2026-12-27 ([design](designs/phase-1f-topo-viewer.md)). A tap chooses a line and does not open its route at once, because every fourth climb shares a part of its line with another one (decided 2026-12-26).

### 3.4 Personal logbook and beta

| # | Feature | Tier |
|---|---|---|
| L1 | Tick a route: date, style (onsight, flash, redpoint, top-rope, attempt), partner, notes | MVP |
| L2 | Project list and wishlist | MVP |
| L3 | Private beta notes per route (the "beta bank") | MVP |
| L4 | Stats: grade pyramid, ticks over time, crags visited | v1 |
| L5 | Import your own logbook from theCrag (logbook API) or a Vertical-Life/8a export | Later |
| L6 | Export your logbook as CSV or JSON | v1 |

### 3.5 Community and contribution

| # | Feature | Tier |
|---|---|---|
| C1 | Accounts: email or OAuth login; optional linking of OSM and Wikimedia accounts | MVP |
| C2 | Suggest corrections to routes and crags (grade, name, bolts, description) | v1 |
| C3 | Add new routes, crags and sectors | v1 |
| C4 | Community grade and quality votes (stored in our database, not in OSM) | v1 |
| C5 | Conditions reports ("wet", "nest closure", "loose block on P2"), each with a timestamp | Later |
| C6 | Moderation: report content, review queue, edit history and revert | v1 |
| C7 | Follow friends and share ticks | Later |

### 3.6 Settings and accessibility

| # | Feature | Tier |
|---|---|---|
| S1 | Preferred grade system per discipline; metric or imperial units | MVP |
| S2 | Dark mode and a high-contrast "crag mode" for bright sunlight | MVP |
| S3 | Languages (i18n), starting with English | v1 |

S1 has worked since 2026-12-26 ([design](designs/phase-1e-grade-system-and-units.md)): one grade system for routes, one for boulders, and metres or feet. The choice is stored only on the phone.

---

## 4. Architecture overview

```
┌──────────────────────── Phone (Capacitor) ────────────────────────┐
│ Angular UI (components, routing, topo editor canvas)              │
│   │                                                               │
│   ├── Rust core → WASM (`beta-core` crate)                        │
│   │     • domain model + validation                               │
│   │     • grade parsing/conversion                                │
│   │     • topo path geometry (smoothing, hit-testing,             │
│   │       wikimedia_commons:path encode/decode)                   │
│   │     • image resize/compress                                   │
│   │     • rules of the search: names, typos, grades, types        │
│   │     • sync engine (outbox, delta merge, conflict resolution)  │
│   │                                                               │
│   ├── Reader of packs → WASM (`beta-pack` crate), loaded only     │
│   │     for a downloaded area; also makes the search index        │
│   │     from the packs, in memory                                 │
│   │                                                               │
│   └── Local storage: filesystem for packs, images and PMTiles,    │
│        SQLite (Capacitor plugin) for what the climber writes      │
└───────────────────────────────┬───────────────────────────────────┘
                                │ HTTPS (REST), delta sync
┌───────────────────────────────┴───────────────────────────────────┐
│ Backend (Rust, e.g. Axum) + PostgreSQL/PostGIS + object storage   │
│   • shares the crates `beta-core` (same validation & grade        │
│     logic) and `beta-pack` (same answers)                         │
│   • ingest workers: OSM (Overpass/extracts), OpenBeta (API)       │
│   • sends region "packs" (source data), copies of the photos,     │
│     and a map file (PMTiles) for each region                      │
│   • user data: accounts, ticks, private beta, votes, moderation   │
│   • publishing proxy: OSM API, Wikimedia Commons API (OAuth 2)    │
└───────────────────────────────────────────────────────────────────┘
```

Repo layout: a Cargo workspace with `crates/beta-core` (shared by app and server), `crates/beta-pack` (from stored objects to the JSON answers, and the format and the reader of packs; shared by app and server), `crates/beta-db` (loads climbs, areas and packs from the database), `crates/beta-server` (API, region packs, publishing proxy) and `crates/beta-ingest` (OSM and OpenBeta ingest workers), plus the Angular + Capacitor app in `app/`. The ingest crate imports OSM ([design](designs/phase-1a-osm-import.md)) and OpenBeta ([design](designs/phase-1b-openbeta-import.md)). It uses the API of OpenBeta and not the Parquet export, because only the API has area IDs and the order of routes along the wall (decided 2026-12-24). The server crate has the [read API](designs/phase-1c-read-api.md#the-api). It is REST and not GraphQL, because three kinds of request don't need a query language (decided 2026-12-24). It also sends [region packs](designs/phase-2a-region-packs.md) (decided 2026-12-31). The publishing proxy comes later.

A pack is one JSON text with the source data of an area and of everything in it. The phone keeps it as one file and not as rows in SQLite (decided 2026-12-31): the reader needs all objects of a climb together, and reads the largest area of today in less than 100 ms. Images and map files are separate. They are in folders of the server today, and can move to object storage, because the files are named after their content.

On the phone, the [files of the downloads](designs/phase-2b-downloads.md#files-on-the-phone) are in a folder of the app that no other app can read: one folder for each downloaded area, with its pack and a description of it, one folder with the images of all downloads, and one with the [map files](designs/phase-2c-map-view.md#downloads-with-a-map), of which all downloads in a region share the newest one. No file is ever replaced: an update writes new ones, and deletes the old ones after that. The backup of Android leaves this folder out, because above 25 MB it would save nothing of the app.

Splitting the work between Angular and WASM: Angular handles all UI and drawing interaction. Rust/WASM holds the logic that must be identical on the phone and on the server, plus the CPU-heavy work (images, search, sync).

## 5. Core data model (sketch)

```
Source      osm(node|way|relation, number) | openbeta(climb|area, uuid) |
            commons(file name) | user(contribution id)
SourceInfo  { source, version?, license, synced_at, original data (untouched) }

Area        { id, records: AreaRecord[] }
AreaRecord  { info: SourceInfo, names, kind: area|crag|boulder, place?,
              description?, hazards: Hazard[], parents: Source[] }
Route       { id, records: RouteRecord[] }
RouteRecord { info: SourceInfo, names, grades: Grade[], styles, length?: Length,
              bolts?: Count, pitch_count?: Count, pitches: Pitch[],
              pitches_may_be_missing,
              anchor?: Anchor, first_ascent?, safety?, description?, place?,
              hazards: Hazard[],
              parents: { area: Source, order? }[], topo_lines: TopoLine[] }
Names       { main?, others[], has_no_name }
Pitch       { info?: SourceInfo, number, grades: Grade[], length?: Length,
              hazards: Hazard[] }
Hazard      { kind, text }
Anchor      { tags, kind?, bolt_count?: Count, unstable }
Place       { latitude, longitude, what: start|top|centre|its area }
Grade       { system, original text, first and last table row, uncertain } or unreadable
Length      { original text, metres, unit?: metres|feet, covers: whole route|not stated }
            or unreadable
Count       { original text, number | some } or unreadable
Photo       { info: SourceInfo, author, license_url?, width, height }
TopoLine    { tag, photo?, original text,
              points: [ {x, y, marker?, dotted_after} ] } or unreadable
Tick        { id, user_id, route_id, date, style, partner?, notes, private }
BetaNote    { id, user_id, route_id, text, sketch?, private=true }
Edit        { id, user_id, entity, diff, status: local|pending|published|rejected,
              target: beta-bank|osm|commons }
```

The [Phase 0b design](designs/phase-0b-data-types-grades-topo.md#fields) explains the fields. Rules for these types (decided 2026-12-13, changed 2026-12-23):

- **Our own IDs.** `Route.id` is separate from the OSM ID, so ticks and notes survive when a mapper replaces an OSM object.
- **IDs follow the main object** (decided 2026-12-24). Several OSM objects can describe one climb, such as a line with a bottom and a top point. One of them is the main object, and only it says which climb an ID stands for ([rules](designs/phase-1a-osm-import.md#how-ids-stay-the-same)). An ID whose main object became a part of another climb is another name for that climb.
- **Every OpenBeta climb and area has its own ID** (decided 2026-12-24). If OSM has the same climb or area, the ID of the OSM one counts, and the ID of the OpenBeta one is another name for it ([rules](designs/phase-1b-openbeta-import.md#how-ids-stay-the-same)). Unclear matches stay apart.
- **One area tree from both sources** (decided 2026-12-24). A climb is listed at its most exact place, and not again in the areas above it. If a link would put an area below itself, it is left out: links of OpenBeta count before those of OSM. What no source places is listed directly below the region and marked ([rules](designs/phase-1c-read-api.md#how-the-tree-is-made)).
- **Values of deleted objects are not shown** if the climb or area still has a current object in any source (decided 2026-12-24). They stay in the database. If all objects are gone, the values are shown with the time since when they are missing ([rules](designs/phase-1c-read-api.md#how-a-climb-or-an-area-is-loaded)).
- **One record per source.** A record holds what one source says, so every value has a source. A route can have several, for example one from OSM and one from OpenBeta. If they disagree, both values stay available.
- **Local edits are records from a user.** There is no separate flag. Importing a source again never changes them.
- **Original data is the authority.** The other fields are read from it, and can be read again if a parser improves. `Grade` and `Length` are never written back to OSM.
- **A length of 0 is unknown** (decided 2026-12-23), whatever the source meant by it. The app never shows 0 m.
- **Grade filters.** A route matches when any part of its grade range is inside the filter. Every clear grade of a climb counts, not only the one that lists show (decided 2027-01-02). Climbs with a missing or unreadable grade, or a wide span such as "3a to 6c", go into a separate "unclear" list with a count. Wide means more than 18 rows of the grade table (decided 2027-01-02). If a climb has a clear grade too, its unclear ones don't count ([rules](designs/phase-2d-search-and-filters.md#grades)).
- **A climb without a type is unclear** if the climber filters by type (decided 2027-01-02), and is in the same list ([rules](designs/phase-2d-search-and-filters.md#the-other-filters)).
- **A search covers the downloads and the server** (decided 2027-01-02). The results are in two blocks. The app sends the server the IDs of the downloaded areas, so that it leaves them out, and new climbs in a downloaded area are not found before an update ([rules](designs/phase-2d-search-and-filters.md#two-blocks-and-no-merging)).
- **Trust in critical values** (decided 2026-12-14). Route length and anchor type show how far they can be trusted: unconfirmed (red, with a danger icon), confirmed by 5 users (warning sign), or confirmed by an admin (no warning). Unknown is its own state. A user's confirmation counts as soon as they report that the value is correct. A value reported as wrong goes back to red until a person has reviewed the report. AI may assist the reviewer but never decides. The code for this comes with the feature that collects confirmations ([open question 7](#6-open-questions)).
- **Hazards** (decided 2026-12-25). Every OSM tag `climbing:hazard:<kind>` is a hazard, also if we don't know its kind, unless its value is `no`. The app shows it at the top of the page of its climb or area. A hazard of an area is also marked in the path above each climb in it. If no hazard is recorded, the app says nothing about hazards.
- **Lists show one grade,** that of OpenBeta if it has one, with a mark if there are more (decided 2026-12-25). The page of a climb shows all grades with their sources, and says if [none of them overlap](designs/phase-1d-area-and-climb-screens.md#the-rules-in-beta-core).
- **The safety ratings R and X are warnings** (decided 2026-12-25). Another rating, or none, is no promise that a climb is safe.
- **"May be closed"** is a warning if a name contains the word "closed" (decided 2026-12-25). It is no proof: such a name can also mean that a climb is reserved.
- **What no source places has its own section** in lists, with the names of the first climbs, because the names of these areas repeat (decided 2026-12-25). Areas in it without climbs are only counted. Climbs with and without an order along the wall are separate lists.
- **A length without a unit is shown in metres,** with a sentence that says so (decided 2026-12-25). Red is only for "Not confirmed". Real dangers have another color and form.
- **Converted values are marked** (decided 2026-12-26). Once a climber chose a grade system, lists show only the converted grade, with `≈`, and the page of a climb shows the recorded one next to it. A grade that is in no chosen system and can't be converted has the name of its system. A converted length quotes the text of the source and stays "Not confirmed". Without a choice, everything is shown as recorded ([rules](designs/phase-1e-grade-system-and-units.md#which-grade-is-shown)).
- **A photo is shown only with a complete credit** (decided 2026-12-26): its author and the name of its license are known. The author is `Attribution` or else `Artist`, as plain text. The server never sends any other photo ([rules](designs/phase-1f-topo-viewer.md#the-credit)).
- **A line gets a warning if its photo is newer than the last edit of the climb in OSM** (decided 2026-12-26), because it may be in the wrong place. The rule misses a replaced photo if someone edited the climb later for another reason ([details](designs/phase-1f-topo-viewer.md#when-a-line-may-be-in-the-wrong-place)).
- **Markers on a line are "Not confirmed"** (decided 2026-12-26), such as bolts and anchors, because nobody can confirm them yet.
- **The app loads photos directly from Wikimedia Commons** (decided 2026-12-26), so Wikimedia sees the IP address of each climber. **Packs use copies on our server** (decided 2026-12-31), at most 1920 pixels wide, because a photo that is replaced on Commons would not fit the lines and the credit in the pack. A copy is only used for the version of the photo that it was made from, and never after the photo is gone ([rules](designs/phase-2a-region-packs.md#copies-of-the-photos)).
- **`beta-core` has these rules, and the server applies them** (decided 2026-12-25). The app only displays the results. There are three exceptions, all with the WASM package: the app converts grades and lengths for display itself, it asks how far a tap is from each line on a photo (both decided 2026-12-26), and it asks for the grades of a system, for the choices of the filter (decided 2027-01-02). **Offline, the app applies them** (decided 2026-12-31): a pack has the untouched source data, and a second WASM package with the code of the server reads it. So an update of the app also improves packs that are already on the phone. An old app applies its old rules to new data, also to warnings.
- **The pages of a downloaded area always come from the download** (decided 2026-12-31), even with a network. Every such page shows the date of the download, and from day 30 on a warning ([rules](designs/phase-2b-downloads.md#what-the-climber-sees)).
- **A download is updated only by a tap** (decided 2026-12-31). The new data is stored first and the photos after it, so that new hazards count at once. "Cancel" at the question about the photos changes nothing, also for an update.
- **Downloads can overlap** (decided 2026-12-31). Each stays on its own, and a page comes from the newest one that has it.
- **A link that leads out of a download stays as it is** (decided 2026-12-31). Without a network, the page then says that it is not in the downloads.
- Tick, BetaNote and Edit are added in the phases that use them (see the [plan](designs/PLAN-OVERVIEW.md)).

The database stores the original data and not the records, because they can be read from it at any time (tables for [OSM](designs/phase-1a-osm-import.md#tables), [OpenBeta](designs/phase-1b-openbeta-import.md#tables), [photos](designs/phase-1f-topo-viewer.md#the-tables) and their [copies](designs/phase-2a-region-packs.md#the-table-photo_copy), decided from 2026-12-24 to 2026-12-31):

```
import_run       { id, region, source, data_time, imported_at }
osm_object       { kind, osm_id, version, edited_at, tags, place, node_ids,
                   region, synced_at, missing_since? }
osm_member       { relation_id, position, kind, osm_id, role }
openbeta_object  { kind, uuid, parent?, region?, fields, place?,
                   synced_at, missing_since? }
climbing_id      { id, what: route|area, created_at }
source_link      { source, id, is_main }
tree_link        { child, parent?, wall_order?, is_placed, region? }
photo_link       { file, climb, region }
commons_photo    { file, uploaded_at, width, height, images, metadata,
                   synced_at, missing_since? }
photo_copy       { file, uploaded_at, name, width, height, bytes }
```

The table [`tree_link`](designs/phase-1c-read-api.md#the-table-tree_link) is calculated from the others: which area contains which areas and climbs. An import replaces only the links of its own region, and those of the areas above it, which have no region because several regions share them (decided 2026-12-26). The table `photo_link` says which climb has a line on which photo. The import of OSM makes it, because the name of a file has several forms.

An object that is gone from its source is marked with `missing_since` and never deleted.

`TopoLine.points` maps without loss to `wikimedia_commons:path`. A photo keeps its upload time as the `version` in its `SourceInfo`. An imported line cannot say which version it was drawn on, because the tag does not contain it (see the OSM RFC in [§2.1](#21-usable-open-sources)). Steps 19 and 20 of the [plan](designs/PLAN-OVERVIEW.md#phase-4-drawing-topos-on-the-phone-the-main-differentiator) decide how a line drawn in the app is tied to its photo.

## 6. Open questions

1. **Camptocamp**: confirm the license and API terms, then decide whether to use it for alpine and multi-pitch routes in Europe.
2. **cruxle.org / RockTopo**: confirm the exact CC variants and whether bulk import is acceptable to them.
3. **Who reviews OSM edits?** (see [§2.3](#23-data-strategy), point 5) Decided 2026-12-13: edits are reviewed in Beta Bank before going to OSM. Still open: who reviews them (the author, other users or moderators).
4. **Non-OSM users:** what is published, and where, for users who don't want OSM or Wikimedia accounts? One option is the Beta Bank database under ODbL, with the photo license chosen at upload.
5. **Test area:** Decided 2026-12-13: the app launches in North America first. Decided 2026-12-14: the test area is Red River Gorge, Kentucky. Decided 2026-12-26: Falls of Lana, Vermont, is the second one, because Red River Gorge has no photo in OSM ([design](designs/phase-1f-topo-viewer.md)).
6. **Offline map tiles** (see [§2.3](#23-data-strategy), point 7): Decided 2027-01-01: we cut the tiles of each region out of the free builds of Protomaps, and our own server sends them as PMTiles files ([design](designs/phase-2c-map-view.md)). No provider sees what climbers look at, and there is no fee for each user.
7. **Confirming lengths and anchors** (see the trust rule in [§5](#5-core-data-model-sketch)): which step lets users add and confirm them? [C2](#35-community-and-contribution) (corrections) comes after the MVP. Also open: what happens to a value and its confirmations after a review, and whether a length can be confirmed when its unit, or the part of the route it covers, is unclear.

## 7. Sources

- openclimbing.org source repo: https://github.com/zbycz/openclimbing
- OSM Wiki, openclimbing.org: https://wiki.openstreetmap.org/wiki/Openclimbing.org
- OSM Wiki, Climbing tagging: https://wiki.openstreetmap.org/wiki/Climbing
- OSM Wiki, Climbing/Grading: https://wiki.openstreetmap.org/wiki/Climbing/Grading
- OSM Wiki, OsmAPP: https://wiki.openstreetmap.org/wiki/OsmAPP
- OSM forum, RFC on mapping routes using images: https://community.openstreetmap.org/t/rfc-mapping-climbing-routes-using-images/135215
- Story behind openclimbing.org: https://medium.com/@jvaclavik/story-behind-openclimbing-org-ab448939c6ac
- OpenBeta GraphQL API: https://github.com/OpenBeta/openbeta-graphql
- OpenBeta climbing-data: https://github.com/OpenBeta/climbing-data
- OpenBeta Parquet exports: https://github.com/OpenBeta/parquet-exporter/releases
- OpenBeta technical overview: https://docs.openbeta.io/introduction/overview
- OpenBeta FAQ (licensing): https://docs.openbeta.io/faq
- OpenBeta 2026 meetup / status: https://openbeta.substack.com/p/openbeta-volunteer-meetup-january
- OpenBeta vs Mountain Project vs theCrag: https://openbeta.substack.com/p/openbeta-vs-mountainproject-vs-thecrag
- EFF on the Mountain Project / OpenBeta dispute: https://www.eff.org/deeplinks/2021/03/free-climbing-rock-climbers-open-data-project-threatened-bogus-copyright-claims
- theCrag API terms: https://www.thecrag.com/en/article/api
- theCrag logbook read API: https://www.thecrag.com/en/article/logbookreadapi
- cruxle.org: https://cruxle.org/en/miroutes/about/
- RockTopo: http://rocktopo.org/index.php/en/about
- UKClimbing logbook: https://www.ukclimbing.com/logbook
