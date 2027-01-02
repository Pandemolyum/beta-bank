# Beta Bank — Plan Overview

> Status: draft · Last updated: 2027-01-01

This document sets the order in which the features in [FEATURES.md](../FEATURES.md) get built. Feature IDs (B1, O1, T3, …) refer to [§3 of that spec](../FEATURES.md#3-features). Agent and tooling conventions live in [CLAUDE.md](../../CLAUDE.md). It is only an overview: each phase will get its own concrete plan later.

Each step builds on the ones before it, and every step leaves you with something you can run.

## Phase 0: Foundations (no user-facing features)

1. **Repo skeleton** ([design](phase-0a-skeleton-wasm-ci.md)). Set up a Cargo workspace with `crates/beta-core` (shared logic, WASM + native), `crates/beta-server` (Axum API) and `crates/beta-ingest` (ingest workers), both as stubs for now, an Angular app with Capacitor for Android, the wasm-pack build wired into Angular, and CI on GitHub Actions: Rust, WASM and Angular builds and tests, plus an Android debug APK. Check once by hand that a `beta-core` value shows on an Android emulator.
2. **`beta-core` domain model** ([design](phase-0b-data-types-grades-topo.md#records-and-sources)). Add the Area, Route and Photo types, with one record per source ([FEATURES.md §5](../FEATURES.md#5-core-data-model-sketch)), so that every value has a source ([§2.3](../FEATURES.md#23-data-strategy), point 6). Parse lengths and other tag values from the original text. A value that can't be parsed never rejects the record.
3. **[B5](../FEATURES.md#31-browse-and-discover): Grade parsing and conversion** in `beta-core` ([design](phase-0b-data-types-grades-topo.md#reading-grades)). Almost everything else needs it. Uses the tables from OpenBeta's sandbag library (MIT), not our own. Start with YDS and Hueco (V-scale), then French, Font and UIAA. British grades show as text only for now.
4. **[T7](../FEATURES.md#33-topos-and-drawing-on-the-phone) (codec only): `wikimedia_commons:path` encode/decode** in `beta-core` ([design](phase-0b-data-types-grades-topo.md#topo-lines)). Check the marker suffix letters against the [OsmAPP](https://wiki.openstreetmap.org/wiki/OsmAPP) source now ([T4](../FEATURES.md#33-topos-and-drawing-on-the-phone)), so the data model is right from the start.

> **Decided 2026-12-14:** the test area is Red River Gorge, Kentucky ([open question 5](../FEATURES.md#6-open-questions)). Everything after this point gets tuned against real data from it. Since step 10, Falls of Lana in Vermont is a second one, for photos.

> **Not tied to a step** ([details](phase-0a-skeleton-wasm-ci.md#open-questions)):
>
> - Before the first web deployment, stop browsers from keeping an old `.wasm` file. The web server must also answer every unknown address with `index.html`, or reloading the page of a climb fails.
> - Before anyone keeps real data in a test install, choose the final Android application ID.
> - The [trust rule](../FEATURES.md#5-core-data-model-sketch) for lengths and anchors needs confirmations from users. Which step collects them is [open question 7](../FEATURES.md#6-open-questions).
> - Before the first web deployment or release, ship the license notices of everything that the app contains: npm packages, Rust crates, Android libraries and the grade tables. Show them on a "Licenses" screen that works offline. Today only the notice of the [grade tables](../../crates/beta-core/data/sandbag/README.md) is in the build, and no screen links to it. On Android, a normal link to such a file probably replaces the whole app: load the text and show it inside a page ([why](../research/licenses-screen-on-android.md)).

## Phase 1: Read-only data path

5. **OSM ingest worker** ([design](phase-1a-osm-import.md), `crates/beta-ingest`). Pull from Overpass for the launch region (later from a Geofabrik extract), map it onto the domain model, and store it in Postgres/PostGIS. OSM can describe one climb with several objects, such as a line with a bottom and a top point: link them. Measure the memory and storage that the [original data](../research/import-storage-and-sync-notes.md) needs.

> **Decided 2026-12-24:** OpenBeta is imported from its API and not from its export. Only the API has the order of routes along the wall and area IDs ([why](phase-1b-openbeta-import.md#alternative-a-the-weekly-parquet-export)).

6. **OpenBeta ingest** ([design](phase-1b-openbeta-import.md), `crates/beta-ingest`; see [§2.3](../FEATURES.md#23-data-strategy), point 3), kept separate and marked with its source. Work out which climbs and areas exist in both OSM and OpenBeta. Every OpenBeta object is the main object of [its own ID](phase-1b-openbeta-import.md#how-ids-stay-the-same). The OSM import never sees these IDs.
7. **Backend read API** ([design](phase-1c-read-api.md), `crates/beta-server` and `crates/beta-db`). Serve one area tree of both sources, and the climbs, with attribution and license in the responses (see [§2.3](../FEATURES.md#23-data-strategy), point 4). Both imports store the tree, and `beta-db` loads complete climbs and areas. Photos moved to step 10.

> **Before a user record can be the main object of an ID:** teach the OSM import about main objects from users, and test it. It sees only those of OSM. Both imports also make the links between the sources again each time, and would remove one that a person made: they must keep it. For OpenBeta objects the first point is [not necessary](phase-1b-openbeta-import.md#how-ids-stay-the-same).

8. **B1 Area hierarchy + B3 Route detail** ([design](phase-1d-area-and-climb-screens.md)). These are the first screens in the app, and they work online only. The server applies the [rules](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core) of `beta-core` and also sends hazards, warnings and counts. The app reaches it on the development computer, on a phone with `adb reverse`. The app was tested on Chromium 119, the minimum, and on WebView 159. Repeat the [check on Chromium 119](../../README.md#check-the-app-on-an-old-browser) after changes to the styles, after an update of Angular, and before a release.
9. **S1 Preferred grade system and units** ([design](phase-1e-grade-system-and-units.md)). This is the first time B5 shows up in the UI. A settings page has one grade system for routes, one for boulders, and metres or feet. The app converts the values itself, with the WASM package. A length without a unit counts as metres and is converted to feet too, and the page then quotes the source. Without a choice, grades are shown as recorded, and lengths without a unit in metres.
10. **T1 Topo viewer** ([design](phase-1f-topo-viewer.md)). The pages of climbs and areas show their photos from Commons with the lines of the climbs, and a viewer zooms with two fingers. A tap on a line chooses its climbs, and does not open one at once, because climbs share parts of their lines. A new import reads the credits and image addresses from Commons, and the app loads the images directly from there. A photo without a complete credit is never shown. The second region, Falls of Lana in Vermont, has the only crag in North America with several lines. The app now starts at "USA".

> **Before another region is imported:** check that its box doesn't overlap the others (a test does), and that the [300 m for joining areas](phase-1a-osm-import.md#which-objects-describe-one-climb) fit it: Falls of Lana did not need this rule, so it is tested only in Red River Gorge. Also check that the [1,000 m for matching the sources](phase-1b-openbeta-import.md#which-climbs-are-the-same) fit, and that the OpenBeta area covers the same ground as the box. Names with [separate accents](phase-1a-osm-import.md#notes-for-later-steps) don't match yet. A region without OpenBeta data has no tree. Make a [backup](../../README.md#the-database) first. Run `import:commons` after `import:osm`, then `import:map`, and then [`check:packs`](phase-2a-region-packs.md#comparing-all-data), which also reports crags outside of the map. A map file above 25 MB needs a smaller box, the [shape of its crags](phase-2c-map-view.md#alternative-c-one-file-for-each-region-in-the-shape-of-its-crags) or a [cut for each area](phase-2c-map-view.md#alternative-b-a-cut-for-each-area). Measure `/v1/map`: with a few thousand crags, it should answer only for a part of the map. Read the authors of the new photos once: an author that is an HTML list [loses the spaces between the names](phase-1f-topo-viewer.md#the-credit). Counting the climbs from the top goes through the whole tree with each start of the app: with two regions this takes [14 ms](../research/osm-openbeta-data-coverage.md#the-server). Measure it again, and store the counts if it is too slow. If the region has recorded French, UIAA or Font grades, count how often a list [converts a grade](phase-1e-grade-system-and-units.md#risks--mitigations) although one in the chosen system is recorded. If that is common, let lists prefer the recorded one. Pages online and from a download use the same rule in `beta-core`. The [design of Phase 1f](phase-1f-topo-viewer.md#two-regions) has the results of these checks for Falls of Lana.

## Phase 2: Offline (the core promise)

11. **Region packs** ([design](phase-2a-region-packs.md), `crates/beta-pack` and `crates/beta-server`). The server sends the untouched source data of any area as one JSON text, with the credits of its photos. The new crate `beta-pack` has the code between the stored objects and the answers. The server uses it, and a second WASM package reads packs with it, so the app applies the rules offline. `import:commons` now also keeps copies of the photos, 1920 pixels wide, as separate downloads. The database can be [saved and restored](../../README.md#the-database).
12. **O1 Download + O2 Size preview and storage manager** ([design](phase-2b-downloads.md)). The Android app downloads any area. It asks before it loads the photos, with their size, and goes on after an interruption. The pages of everything in the area then come from the phone, with the date of the download and a warning from day 30 on. A page lists, updates and deletes the downloads.
13. **B2 Map view** ([design](phase-2c-map-view.md)). The page of each area has a link to a map of all crags, with roads, footpaths, cliffs and the position of the climber. `import:map` cuts one file with the tiles of each region out of a build of Protomaps, and our server sends it. A download contains the map of its region, and its size is in the question.
14. **B4 Offline search and filters.** The search index lives in `beta-core`. The climber chooses the filter in their [own grade system](phase-1e-grade-system-and-units.md). The filter must compare rows of the table and not converted texts. "Has topo" needs the tables [`photo_link` and `commons_photo`](phase-1f-topo-viewer.md#the-tables): a photo that can't be shown does not count. Offline, the index can be made from a pack on the phone and stored as a file in the folder of its download. A search over several downloads must not load all packs: Kentucky needs [15 MB of memory](../research/osm-openbeta-data-coverage.md#packs). Overlapping downloads have the same climb twice: show it once. Filters can also apply to the [map](phase-2c-map-view.md), but its crags don't have grades yet. If the index can't be an optional field of the `info` file, make the file [again from the stored pack](phase-2b-downloads.md#notes-for-later-steps), without a network. Otherwise a new `version` makes every download unreadable.
15. **O4 Full offline audit.** Go through every screen above in airplane mode and make sure it all works. With a weak network, the start page waits up to 10 s for the server before it lists the downloads: decide whether it should list them earlier. Check what the map shows without a network, outside of all downloads.

## Phase 3: Personal logbook (local-first, no account yet)

16. **L1 Ticks.** Add the Tick type here. Before the first tick ([why](phase-1a-osm-import.md#risks--mitigations)):
    - Backups of the database: they [exist](../../README.md#the-database) since step 11, but only on command.
    - The database of the climber must stay in the [backup of Android](phase-2b-downloads.md#the-backup-of-android). All saved files of the app together must stay below 25 MB.
    - A rule for climbs that are deleted and drawn again: the same name and a short distance, if the old main object is gone and only one climb fits, also if the new climb already has an ID. "Creep Show" is two climbs with the same name, 45 m apart, so choose the distance with care. The rule must cover [both sources](phase-1b-openbeta-import.md#how-ids-stay-the-same). If a match moves from a deleted OSM climb to a new one, both have matched the same OpenBeta climb: keep the old link then, because it shows where the old ID should lead.
    - A report of changed names.
    - A way for phones to learn that an old ID leads to another climb. The app has our IDs since step 8. If an ID leads to an answer with [another `id`](phase-1b-openbeta-import.md#how-ids-stay-the-same), store the new one. Packs have the old IDs, so a tick with an old ID finds its climb offline too, unless the climb is gone from all sources.
17. **L2 Projects and wishlist**
18. **L3 Private beta notes.** Add the BetaNote type here.

## Phase 4: Drawing topos on the phone (the main differentiator)

19. **T2 Camera and gallery capture,** with resize and compress in WASM. Decide, together with step 20, how a drawn line is tied to a photo that may not be published yet. It should also store the upload time of its photo, so that the [warning about newer photos](phase-1f-topo-viewer.md#when-a-line-may-be-in-the-wrong-place) becomes exact.
20. **T3 Finger drawing:** add, move and delete points, and smooth the line into a curve. Hit-testing and smoothing go in `beta-core`, which already has the distance to a line (`topo::distance`). The calculations for fingers and zoom are in `view.ts` of the viewer. Decide what identifies a drawn line, because it has no OSM tag. The import of OSM makes the table [`photo_link`](phase-1f-topo-viewer.md#the-tables) again each time, from OSM alone: it must keep the lines of users.
21. **T5 Loupe and undo/redo**
22. **T4 Markers** (bolt, anchor, crux and so on). Decide first how to store crux, start and top, which are not part of the path format.
23. **T6 Several routes per photo, numbered labels, colors by grade.** They go into the component `PhotoLines`.
24. **T7 Export** to path strings, so drawn topos can be published (T8, step 31). Check the limit of 255 characters for an OSM value, which is about 20 points.

## Phase 5: Accounts and sync (completes the MVP)

25. **C1 Accounts** (email or OAuth). Linking OSM and Wikimedia accounts can come later, in step 31. Before the server is open to others, it needs TLS, limits for requests, and a database user that can only read. The released app needs the address of the server, over HTTPS, also for packs and images. `Access-Control-Allow-Origin: *` is only right as long as no answer depends on a login. Limit the requests for [packs](phase-2a-region-packs.md#the-requests), and make sure that making one does not hold up the other requests, for example with `spawn_blocking`. **With the first deployment:** backups by a timer and on another computer, also of `data/photos/`, and delete copies that no photo uses. **For the [map files](phase-2c-map-view.md#notes-for-later-steps):** limit their requests, and don't log which parts of a file an IP address asks for, because they show roughly where a climber looks. The files can move to object storage, which can send parts too. Update the maps with a timer, and delete files that are older than the current one. Send the license with each map file, for example in a header, because others can then load it without our app.
26. **Server-side storage for user data.** Ticks, beta notes and drafted topos move from local-only to synced. The three choices of the [settings](phase-1e-grade-system-and-units.md#where-the-choice-is-stored) are only on the phone, or in its Android backup: decide whether they are synced.
27. **O5 Outbox and sync engine** in `beta-core`, with conflict resolution. Add the Edit type here.
28. **S2 Dark mode and crag mode.** Add the choice to the [settings page](phase-1e-grade-system-and-units.md#the-settings-page), and store it with the service `Settings`. The colors of the lines on photos are chosen for rock and must not change with the mode. `@protomaps/basemaps` has a dark style for the map.

**➡️ MVP: first Android release.** Its privacy policy must say that photos come from Wikimedia, which sees the IP address of the phone, because the pages online load them from there. It must also say that the position of the climber stays on the phone, and that our server can see which parts of the map are loaded. Google Play asks about the permission for the location. From this release on, maps of today's [version of the tiles](phase-2c-map-view.md#risks--mitigations) are on phones: before the style needs another one, decide what the app does with them. And old packs are on phones: decide which older [formats](phase-2a-region-packs.md#if-the-app-and-the-server-have-different-versions) the reader still accepts.

## Phase 6: v1 (public release, with iOS)

29. **O3 Delta updates** for downloaded areas. Files of images never change. The lists of a [pack](phase-2a-region-packs.md#the-format-of-a-pack) are sorted, so two packs can be compared. Decide whether the app gives a hint that the server has newer data, above all new hazards: today only the [date](phase-2b-downloads.md#what-the-climber-sees) shows the age of a download, and the map marks [new hazards](phase-2c-map-view.md#where-the-crags-come-from) of crags. A new map file is loaded as a whole.
30. **B6 Near me, B7 Crag info, O6 Approach info and navigation.** The app then starts at the climber's position if it is known, and otherwise at the [start area](phase-1d-area-and-climb-screens.md#the-start-area) (decided 2026-12-25). The [button for the position](phase-2c-map-view.md#the-position-of-the-climber) exists since step 13, and parking and paths are in the map.
31. **T8 Publish to Commons and OSM.** Decide [open questions 3 and 4](../FEATURES.md#6-open-questions) first: who reviews edits before they go to OSM, and where non-OSM users' contributions go.
32. **C2 Corrections → C3 Add routes and crags → C6 Moderation.** Ship C6 together with C3, not after it. The review queue also gets the doubtful matches between OSM and OpenBeta, because a person must decide about them:
    - **Flag** a match if the grades don't overlap and another climb nearby with a similar name fits the grade better, such as ["Table of Colors"](../research/osm-openbeta-data-coverage.md#with-the-rules-of-the-import). Different grades alone are not enough: 99 matches in Red River Gorge have them, and most are only one step apart. Also flag climbs that fit more than one, such as "Creep Show", and pairs with similar names.
    - **Decide:** a reviewer can say "same climb" or "different climbs".
    - **Remember:** every import makes the matches again, so it must respect these decisions.
33. **C4 Grade and quality votes**
34. **T9 Multi-pitch topos, T10 Private sketches.** Lines of single pitches are [not read yet](phase-1f-topo-viewer.md#non-goals).
35. **L4 Stats, L6 Logbook export**
36. **S3 i18n.** Start extracting strings early, even though the feature ships here.
37. **iOS build and App Store release.** Check on an iPhone that the backup of iCloud leaves out the [downloads](phase-2b-downloads.md#files-on-the-phone) (`LibraryNoCloud`). The app needs a text that explains the use of the location (`NSLocationWhenInUseUsageDescription`).

## Later

B8 weather forecast, C5 conditions reports, C7 friends, and L5 logbook import from theCrag or Vertical-Life.

Also reading the YDS grades below 5.0, such as `3rd`, `4th` and `Easy 5th` (decided 2026-12-23: later, not in Phase 0). Until then they count as unreadable and keep their text. OpenBeta has [794 of them](phase-0b-data-types-grades-topo.md#what-we-have-already-tried).

## Why this order

- **Logbook comes before accounts.** L1–L3 work locally first, so they aren't blocked on backend auth work. Sync is added afterwards.
- **Topo viewing comes long before drawing.** The viewer and the path codec make sure our format matches openclimbing before we build an editor on top of it.
- **Offline comes right after the first read-only screens.** It's the core promise, and it affects how storage is built. Adding it late would mean rewriting the data layer.
- **OpenBeta comes in right after OSM.** The app launches in North America, where OpenBeta has about 208,000 climbs and OSM has about 8,000 routes (checked 2026-12-13).
