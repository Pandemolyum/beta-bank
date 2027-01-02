# What OSM and OpenBeta Contain

*   **Last updated:** 2027-01-02
*   **Used by:** [Phase 0b design](../designs/phase-0b-data-types-grades-topo.md), [Phase 1a design](../designs/phase-1a-osm-import.md), [Phase 1b design](../designs/phase-1b-openbeta-import.md), [Phase 1c design](../designs/phase-1c-read-api.md), [Phase 1e design](../designs/phase-1e-grade-system-and-units.md), [Phase 1f design](../designs/phase-1f-topo-viewer.md), [Phase 2d design](../designs/phase-2d-search-and-filters.md), and steps 8 to 10 of the [build plan](../designs/PLAN-OVERVIEW.md)

Measurements of the two open route databases, made while designing the data types. They help to decide how to import, match and show the data. Sources and licenses are in [FEATURES.md §2](../FEATURES.md#2-open-climbing-data-sources-research).

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). OpenBeta data is under [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

The scripts and queries were not saved, so the numbers cannot be repeated exactly. "Read" means that a parser returned a value, not that the value is right.

## Samples

All data was fetched on 2026-12-14, except where a section names another date.

| Sample | Size |
|---|---|
| OSM climbing objects, North America (bounding box) | 2,952 areas, crags and boulders; 8,035 routes |
| OSM climbing objects, Czechia and surroundings (bounding box) | 3,733 areas, crags and boulders; 25,668 routes |
| OSM topo lines, worldwide | 8,290 values |
| OpenBeta export [v2026-12-13](https://github.com/OpenBeta/parquet-exporter/releases/tag/v2026-12-13) | 232,037 climbs |
| OpenBeta API, Red River Gorge only | 224 areas, 2,674 climbs |
| Wikimedia Commons photos that have topo lines | 200, random |

## What each source has

| Data | OSM | OpenBeta |
|---|---|---|
| Name, grade, style | Yes. 339 North American routes have no name. | Yes. 10% of climbs have several styles. |
| Route position | Own position per route | In Red River Gorge, every climb has its crag's position |
| Length | 40% of North American routes, 88% in Red River Gorge | None: `-1` in every row of the export, and in Red River Gorge through the API |
| Bolt count | 23% of North American routes, 43% in Red River Gorge | None, as for length |
| Number of pitches | 5% of North American routes | None in Red River Gorge |
| First ascent | Almost none in North America | 64% of the export |
| Description | 4% in North America | Under 1% of the export |
| Safety rating (PG, R, X) | Not seen | 6% of the export |
| Order of routes along the wall | Not stored | Only in the API. Complete and unique in 179 of 196 Red River Gorge crags. In the other 17, `999999` stands for "not set". |
| Area tree | Thin: 2,214 of 2,952 North American areas and crags have no parent | Complete from country to crag. All 224 Red River Gorge areas have a name, a position and a full chain of parents. |
| Topo lines | 12 objects on 6 photos in North America | Not checked. Photos are outside the CC0 license. |

**The OpenBeta export has less than the API.** It has no route order and no area IDs. It gives area names only, down to 5 levels, while Red River Gorge uses 6. The [import](../designs/phase-1b-openbeta-import.md) therefore uses the API.

**Some areas have two parents:** 5 areas and 3 routes across both OSM regions. The samples contain no loops, but that does not prove that there are none.

## How well the sources match

Red River Gorge, Kentucky. Nobody checked the matches at the crag.

### With the rules of the import

Measured on 2026-12-24 with the finished [OpenBeta import](../designs/phase-1b-openbeta-import.md#which-climbs-are-the-same), on data of the same day. The import gave exactly the counts that throwaway scripts had given for the design.

| What | Count |
|---|---|
| Climbs in OSM / OpenBeta | 1,607 / 2,674 |
| Climbs matched in both, at most 575 m apart | 963 |
| Climbs after matching | 3,318: 963 in both, 644 only in OSM, 1,711 only in OpenBeta |
| Climbs that fit, but not one to one | "Creep Show", twice in OSM and once in OpenBeta |
| Areas in OSM / OpenBeta | 169 / 226 |
| OSM areas that match an OpenBeta area, at most 686 m apart | 93. For 48 of them, no matched climb supports the match. |
| OSM areas inside a larger OpenBeta crag | 40, in 14 crags |
| OSM areas without a link | 36. 15 of them contain climbs. |
| OSM areas with matched climbs in several OpenBeta crags | 0 of the 85 with a matched climb |
| Matches with a YDS grade in both | 935. In 99 of them, the grades don't overlap. |

**Very different grades:** in 10 of the 99, the grades are at least a full number apart. A grade without a letter counts as its whole number, so 5.9 and 5.10b are closer than that. Nobody knows yet which of these are wrong matches and which are only wrong grades.

| Climb | OSM | OpenBeta | OpenBeta crag | Distance |
|---|---|---|---|---|
| Capstan | 5.6 | 5.10a | Shipyard, The | 103 m |
| Don't Do It | 5.2 | 5.6 | Bear's Den, The | 95 m |
| Golden Snow Cone | 5.12d | 5.10c | Bear's Den, The | 47 m |
| Groundhog | 5.6 | 5.3 | Tower Rock | 13 m |
| Calypso III | 5.2 | 5.5 | Fortress Wall | 93 m |
| Guernica | 5.11a | 5.12b | The Gallery | 148 m |
| American Crack | 5.4 | 5.6 | Fortress Wall | 21 m |
| American Wall | 5.3 | 5.5 | Fortress Wall | 25 m |
| Return to Zoe | 5.6 | 5.4 | Left Field | 31 m |
| Turkey Crossing | 5.4 | 5.6 | Crossroads, The | 42 m |

**"Table of Colors" is probably a wrong match.** Each source has two climbs whose names start like this, and the grades fit the other way round. In OpenBeta, both are at the crag Left Flank.

| Source | Climb | Grade | Match |
|---|---|---|---|
| OSM | Table of Colors | 5.13b | OpenBeta's "Table of Colors" |
| OSM | Table of Colors (original start) | 5.13a | None |
| OpenBeta | Table of Colors | 5.13a | OSM's "Table of Colors" |
| OpenBeta | Table of Colors Direct | 5.13b | None |

**Similar names that are not matched:** 23 pairs look like the same climb, 19 with another spelling (at most 20% of the letters differ) and 4 with other text in brackets. The design counted 22. Its script was not saved, but a limit just below 20% leaves out only "Reach the Beach". The import [leaves them apart](../designs/phase-1b-openbeta-import.md#alternative-g-also-match-similar-names).

| OSM | OpenBeta |
|---|---|
| Aurthur King Of The Britons | Arthur, King of the Britons |
| Dead Man Chest Hair | Dead Man's Chest Hair |
| End of the Innocence | End of Innocence |
| Fire and Finesse | Fire and Finess |
| Four Shower Tokens, A Guiness and My Girl | Four Shower Tokens, a Guinness, and My Girl |
| L'lle Au Ciel | L'ile Au Ciel |
| Lichening Bolt | Lichenimg Bolt |
| MILF Money | MlLF Money. |
| Minumum Creep | Minimum Creep |
| Pushin' Up Daisies | Pushing Up Daisies |
| Reach the Beach | Reach for the Beach |
| Red Hot Chili Pepper | Red Hot Chilli Pepper |
| Relaxed Atmosphere | Relaxed Atmoshere |
| Sparky Goes Crack Climbing | Sparkey Goes Crack Climbing |
| Stefanie Bauer Route | Stephanie Bauer Route |
| Team Wilander | Team Wilder(?) |
| Toxicondendron | Toxicodendron |
| Tusken Raider | Tuskan Raider |
| Welcome to Ole Kentuck | Welcome to ol' Kentuck |
| Are the Pies Fresh? (first anchor) | Are The Pies Fresh? (to 1st set of anchors) |
| Ballnuts and Brassies | Ball Nuts and Brassies (Aka Broken Ankles) |
| Bozo's Bogus Booty Biner | Bozo's Bogus Booty Biner (BBBB) |
| The High Hard One | The High Hard One (aka Subman) |

### The first estimate

Measured on 2026-12-14 with other rules. The numbers above replace these.

| Check | Result |
|---|---|
| OSM routes with a match in OpenBeta | 981 of 1,607 (61%): 958 by name and distance, 23 by similar spelling |
| OpenBeta routes linked to OSM | 977 of 2,674. 4 of them link to several OSM objects, which may be duplicates or wrong matches. |
| Different grades | 205 of the 958 |
| Grades that really conflict | 102 of 952 pairs of YDS grades. Another 109 differ only in the text and still overlap, such as 5.9 and 5.9+. |
| What linking adds | 873 routes get a length from OSM and an order from OpenBeta |
| Crags matched through their routes | 82 of 97 OSM crags have a matched route, and each of the 82 points to one OpenBeta area |
| Crags with the same name in both | Only 38 |
| OpenBeta areas that cover several OSM crags | 11 |

**What the import made of this:**

*   Climbs show which crag an OSM area belongs to. Areas match by name and place only if no climb contradicts it.
*   One OpenBeta crag can contain several OSM areas.

## Lengths

| Sample | Lengths | Readable | Without a unit |
|---|---|---|---|
| North America | 3,222 | 3,170. The other 52 are `0`. | 3,177 (99%) |
| Czech region | 819 | 814 | 48 |

*   The OSM wiki says that a length without a unit is in metres. Nothing shows whether each mapper followed that.
*   Of 3,042 lengths without a unit, on routes not marked as multi-pitch, 47 are over 50 m and some reach 150 m. They may be feet or the total of several pitches.
*   484 North American routes are known to be multi-pitch. Only 136 of them have a length.
*   Worldwide there are 17,373 values: 16,493 of `climbing:length` and 880 of `climbing:length:max`. None is a range.
*   Red River Gorge has 1,422 lengths, all without a unit (measured on 2026-12-26). One is `0.0`. Of the others, 76 are not whole metres, and each of these is a multiple of 5 feet, such as `18.29` for 60 ft. Their mappers probably converted from feet, which supports the assumption of metres for these 76. It says nothing about the other 1,345.

## Grades

| Sample | Readable |
|---|---|
| YDS, OSM North America / OpenBeta | 99.94% / 99.45% |
| V scale, OSM North America / OpenBeta | 100% / 99.99% |
| UIAA and French, OSM Czech region | 99.84% and 98.30% |

*   Most unreadable YDS grades are "3rd", "4th" and "Easy 5th".
*   76,188 OpenBeta climbs have a V grade in the `yds` field.
*   Published grade tables mostly agree from about 5.12a up, and differ below that.
*   OsmAPP's table is GPL-3.0 and cannot go into this MIT project. OpenBeta's [sandbag](https://github.com/OpenBeta/sandbag) table is MIT.

**Converting the grades that lists show,** in Red River Gorge, measured on 2026-12-26 with the finished [rules](../designs/phase-1e-grade-system-and-units.md#which-grade-is-shown). 3,277 of the 3,318 climbs have a grade: 3,177 YDS, 99 on the V scale and one UIAA.

| To | Climbs that can be converted | Become a range |
|---|---|---|
| French | 3,173 | 2,041 (64%) |
| UIAA | 3,172 | 1,923 (61%) |
| Font | 99 | 96 (97%) |

With French and Font, only the 5 climbs with `3rd` or `4th` are not converted.

## Anchors

Anchor data is rare and spread over several tags: `climbing:anchor` (about 50 uses worldwide), `climbing:bolt=anchor`, `climbing:anchor:bolts`, `climbing:lower_off`, `climbing:chains` and `climbing:abseil_point`.

*   Some tags are on the route, and others on a separate `route_top` point. 238 of 403 North American route ways include such a point.
*   Worldwide, 1,793 topo lines end at an anchor marker. This shows that there is an anchor, but not its type.

**Hazard tags:** no OSM object in Red River Gorge has one, such as `climbing:hazard:long_runout` (checked on 2026-12-25). Worldwide, 14 such tags are in use. 209 climbing objects have at least one that warns of something, and 44 of these are crags or areas. All values are `yes` or `no` ([Overpass](https://overpass-api.de/), 2026-12-25).

## Topo lines and photos

Measured on 2026-12-26 for the [topo viewer](../designs/phase-1f-topo-viewer.md#what-the-sources-have), with every object in the world that has the tags `climbing` and `wikimedia_commons:path`:

| What | Result |
|---|---|
| Climbs with a line | 7,308. North America has 12. |
| Lines | 7,890, on 2,005 photos. All can be read, and each has a photo. |
| Points in a line | 4 in the median, at most 19 |
| Climbs on one photo | 3 in the median, 10 or fewer on 95% of the photos, at most 40 |
| Climbs that share an exact part of their line with another climb on the same photo | 1,750 (24%) |
| Photos of one climb; of one crag | At most 5; 6 or fewer for 95%, at most 14 |
| Markers | 4,822 bolts, 1,735 anchors, 45 unfinished, 31 slings, 16 pitons |

A random sample of 400 of these photos:

*   399 are JPEG files. They are 1,024 to 5,712 pixels wide.
*   396 have an author and a license. The other 4 were uploaded in the 8 days before, and Commons had no field for them yet.
*   117 have the field `Attribution`, which replaces the author.
*   The HTML in the author has only links and `&amp;`.
*   1 photo was ever replaced by another version. No line is on a photo that is newer than the last edit of its climb.

**In the test areas:** no OSM object in Red River Gorge has a tag for a photo. Falls of Lana has 7 climbs with 11 lines on 4 photos, all by the same author and under CC BY-SA 4.0. Its import on 2026-12-27 gave 31 climbs and 4 crags from OSM, 4 areas and 8 climbs from OpenBeta, and one climb in both.

An earlier count on 2026-12-14, with another query, had 8,290 values of the tag. 83 of them were no lines, but mostly file names in the wrong tag.

## How OSM maps areas and tops

Measured on 2026-12-23 and 2026-12-24, for the [OSM import](../designs/phase-1a-osm-import.md#the-problem).

| Region | Finding |
|---|---|
| Red River Gorge | 197 area objects describe 169 areas. 20 areas are a relation with a cliff line of the same name inside it. 8 are two separate objects with the same name, 16 to 232 m apart. |
| Red River Gorge | None of the 93 crag relations is in an area. 28 of 1,607 climbs are in no relation: 7 are a point on the line of a crag, and 21 have no area. |
| Shawangunks | 10 route lines contain 8 bottom points and 9 tops as vertices. 14 more tops are on no line. |
| Quebec | A relation groups the lines of the pitches. |

## The area tree of both sources

Red River Gorge, measured on 2026-12-25 with the finished [tree](../designs/phase-1c-read-api.md#how-the-tree-is-made), on the data of 2026-12-24. All counts are those that a throwaway program had given for the design.

| What | Count |
|---|---|
| Areas in the tree, with Kentucky and USA | 304. No source says where 36 of them are. |
| Climbs in the tree | 3,318. No source says where 12 of them are. |
| Climbs in an OSM area inside their OpenBeta crag, or in another more exact place | 417 |
| Climbs or areas in several areas | None |
| Links left out because of a loop | None |
| Levels of areas | 6 |
| Areas that contain areas and also climbs | 9: 8 crags, and the region because of the 12 climbs |
| Most climbs directly in one area | 61, in "Long Wall" |

**The order along the wall,** counted on the same day for the [first screens](../designs/phase-1d-area-and-climb-screens.md#what-the-screens-must-handle): in 141 areas, all climbs that are directly in them have one. In 76 areas only some have one, such as "Long Wall" with 40 of 61, and in 29 none has.

**What a climber must know,** counted with a request for each area and each climb: the grades of 99 climbs don't overlap, 208 climbs have more than one grade text, 41 have no grade, and a name of 16 says "closed".

## Memory and storage

### The OSM import

The import of Red River Gorge on 2026-12-24: 1,804 objects, on the development computer, with a debug build.

| What | Measured |
|---|---|
| Building all 1,607 climb records and 197 area records | 3.4 to 3.5 MB more memory, about 2 KB per record |
| The whole import program | 21 MB |
| Our tables with their indexes | 1.8 MB after the first import, and 2.9 MB after the second. Every import writes each object again. |
| The whole database | 18 MB, most of it PostGIS itself |
| The container of the database | 27 MB after a restart, and about 100 MB after imports and tests |
| Importing a saved answer | 2.1 s the first time, and 1.6 s again |

Each test database costs about 100 MB of memory while it is set up, because it loads PostGIS. Four at once were more than the container's limit of 512 MB, and the system ended PostgreSQL. `test:db` therefore runs two at a time, with a peak of 278 MB.

### The OpenBeta import

Red River Gorge on 2026-12-24, on the same computer and also with a debug build: 228 areas and 2,674 climbs, in an answer of 1.6 MB.

| What | Measured |
|---|---|
| Building all 2,674 climb records and 226 area records | 1.0 to 5.8 MB more memory. Part of it reuses memory that reading the answer had freed. |
| The whole import program | 34 to 37 MB. The next OSM import needed 22 MB, as before. |
| Our tables with their indexes | 8.4 MB after one import of OpenBeta, a second one, and one of OSM. `openbeta_object` has 3.4 MB of it and `source_link` 2.2 MB. |
| The whole database | 25 MB |
| The container of the database | 125 MB after imports and tests |
| Importing | 10 s with the download, and about 2 s from a saved answer. Both include the matching. |

### The server

Measured on 2026-12-25 with all data of Red River Gorge, on the same computer. 20 requests one after the other, over one connection.

| Request | Debug build, median | Slowest |
|---|---|---|
| The area with 61 climbs | 29 ms | 36 ms |
| Red River Gorge, with 44 areas and 12 climbs | 48 ms | 58 ms |
| One climb | 34 ms | 46 ms |
| The top of the tree | 7 ms | 18 ms |

With the additions of [Phase 1d](../designs/phase-1d-area-and-climb-screens.md#the-server), later on the same day, also 20 requests one after the other:

| Request | Debug build, median | Slowest |
|---|---|---|
| "Long Wall", with 61 climbs | 30 ms | 37 ms |
| Red River Gorge, now also with the first climbs of each area that is not placed | 73 ms | 89 ms |
| The top of the tree, now also with the start area and the number of climbs | 20 ms | 177 ms, the first request, which opens the connection to the database |

A second run gave medians of 27, 65 and 19 ms. All of them meet the goal of 200 ms.

With both regions and with [photos](../designs/phase-1f-topo-viewer.md), on 2026-12-27, also 20 requests one after the other:

| Request | Debug build, median | Slowest |
|---|---|---|
| The top of the tree, with the number of all 3,356 climbs | 14 ms | 21 ms |
| "The North Overhangs", with 7 climbs and 4 photos | 21 ms | 33 ms |
| "The Box", with 2 photos | 17 ms | 26 ms |
| The photo "North Overhangs base.jpg", with 7 climbs | 8 ms | 15 ms |
| Red River Gorge | 58 ms | 74 ms |

*   **The times depend on what else the computer does.** In a second run, the area with 61 climbs took 60 ms in the median and 158 ms at most, and Red River Gorge 36 ms and 93 ms.
*   **A new connection to the database is slower.** The server opens one when several requests arrive at once, and keeps at most 5. A request that has to wait for this took 164 ms in the median of 28 tries, and 250 ms at most. While the computer was busy, it was up to 541 ms. This misses the goal of 200 ms. The author accepted it on 2026-12-25: the two requests of the [Verification Plan](../designs/phase-1c-read-api.md#verification-plan) meet the goal one after the other. In one run of a release build, the slowest request was 75 ms, and the median without a new connection was 8 ms.
*   **The cause is only partly known.** With the hash functions of the password check optimized, the median fell from 164 to 125 ms.
*   **Memory of the server** (debug build): 9.0 to 9.3 MB after the start, 9.5 to 10.0 MB after 100 requests for the area with 61 climbs, and 10.4 MB after a request for each of the 4,678 IDs.
*   **Storage:** `tree_link` has 3,622 rows and takes 1.0 MB after two imports, with its indexes. The whole database still takes 25 MB.

### The app

| What | Measured |
|---|---|
| The `.wasm` file before and after [Phase 1e](../designs/phase-1e-grade-system-and-units.md) | 64,982 and 68,166 bytes |
| The same file after [Phase 1f](../designs/phase-1f-topo-viewer.md) | 69,219 bytes |
| Converting all grades of "Long Wall" in the app, on a Pixel 9 Pro with WebView 159 | 1.9 to 4.3 ms in 6 tries, through the remote debugger. 60 of the 61 climbs have a grade. |
| The same in a new instance of the package, without the rest of the page | 9.5 to 10.6 ms the first time in 4 tries, and 0.4 to 0.6 ms later (medians) |

All of them meet the goal of 16 ms.

**Zooming a photo** in the Android app, on 2026-12-27 on the same phone, with the trial before [Phase 1f](../designs/phase-1f-topo-viewer.md#order-of-work). Touches were simulated: two fingers and one finger, up to a zoom of 8.

| Photo | Image | Frames slower than 33 ms |
|---|---|---|
| "North Overhangs base" | 1,920 × 682 | 0 of 170 |
| "North Overhangs base" | 3,840 × 1,364 | 0 of 389 |
| "Otter, a.k.a. The Crack" | 1,920 × 2,560 | 0 of 173 |
| "Otter, a.k.a. The Crack" | 3,024 × 4,032 | 0 of 390 |

The slowest frame took 17 ms. With the largest image, the app used 245 MB of memory.

The finished viewer, on the same day and with "North Overhangs base" at 3,840 pixels: 0 of 344 frames slower than 33 ms with simulated touches, zooming up to 8 and moving. When the author zoomed with two fingers and mobile data, 0 of 99 frames.

### Packs

Measured on 2026-12-31 with the finished code of [Phase 2a](../designs/phase-2a-region-packs.md). 1 MB is 1,000,000 bytes, and "compressed" means gzip.

| | Kentucky | Vermont |
|---|---|---|
| Areas, climbs and old IDs inside | 303, 3,318 and 1,056 | 10, 38 and 1 |
| Pack, and compressed | 3.42 and 0.62 MB | 53 and 9 KB |
| Copies of the photos | None | 4, with 7,095,507 bytes |

| Request, 10 times one after the other, with a debug build of the server | Median | Slowest |
|---|---|---|
| The pack of Kentucky | 282 ms | 310 ms |
| The same, compressed | 498 ms | 547 ms |
| The pack of "The North Overhangs", also compressed | 19 ms | 42 ms |

While the computer also compiled, Kentucky took 551 ms, and 938 ms compressed, in the median.

**The reader as WASM,** with 535,826 bytes, for the pack of Kentucky:

| | Node 26 on the computer | Pixel 11 Pro, Chrome 159, 3 new pages |
|---|---|---|
| Reading it the first time | 30 ms | 43 to 46 ms |
| Reading it again, 4 times | | 24 to 26 ms |
| "Long Wall", the largest page | | 0.7 to 1.3 ms |
| Slowest of all 3,621 answers | | 2.4 ms |
| Memory after the first reading | 14.9 MB | 14.9 MB |
| Memory after 5 readings, each freed before the next | | 25.2 MB |

**Sorting code was a large part of the package:** `collect()` into a `BTreeMap` or `BTreeSet` sorts first, and has its own code for each type. Without it, the package went from 684,735 to 535,826 bytes.

### Downloads

Measured on 2026-12-31 with the finished code of [Phase 2b](../designs/phase-2b-downloads.md), on a Pixel 11 Pro with Android 17 and WebView 159. The server was the development computer, through `adb`.

| | Before Phase 2b | After it |
|---|---|---|
| Start of the app: median of 5 cold starts (`TotalTime`), after it with two downloads | 293 ms (289 to 315) | 324 ms (310 to 330) |
| JavaScript that the start loads, not compressed | 346,428 bytes | 375,938 bytes |
| APK for debugging, after a clean build | 4.99 MB | 5.34 MB |
| The package `beta-pack` | 532,534 bytes | 538,661 bytes |

| Without a server | Time until the page is on the screen |
|---|---|
| Kentucky, the first page, which reads the pack | 178 ms |
| Red River Gorge, "Northern Gorge", and "Long Wall" with 61 climbs | 66, 50 and 50 ms |

| Download | Question | Size on the phone |
|---|---|---|
| Vermont | 4 photos, 7.1 MB | 7,095,507 bytes of photos, a pack of 50,917 and an `info` file of 2,905 |
| Kentucky | None, 1.2 s until it is complete | A pack of 3,420,434 bytes and an `info` file of 182,891 |

### Maps

Measured on 2027-01-01 and 2027-01-02 with the code of [Phase 2c](../designs/phase-2c-map-view.md). The maps are from the Protomaps build of 2027-01-01.

| | Red River Gorge | Falls of Lana |
|---|---|---|
| Map file | 10,392,809 bytes | 3,109,472 bytes |
| Time of `import:map` | 12 s | 9 s |
| The same with the build one day later | 10,392,800 bytes, 17 s | |

| `/v1/map`, with a debug build of the server | |
|---|---|
| Crags | 252: 245 in Kentucky and 7 in Vermont, all on a map |
| Crags with positions more than 200 m apart | 11, at most 686 m ("Board Wall": 685.6 m on a sphere, as `beta-core` computes it, and 684.6 m with PostGIS) |
| Size, and compressed | 110,612 and 10,938 bytes |
| 20 requests one after the other | 46 ms in the median, 93 ms at most |

| | Before Phase 2c | After it |
|---|---|---|
| The package `beta-pack` | 538,661 bytes | 532,909 bytes |
| JavaScript that the start loads, not compressed, both measured in the same way | 385,892 bytes | 389,865 bytes |
| APK for debugging, after a clean build | 5.34 MB | 5.94 MB |
| Start of the app: median of 5 cold starts (`TotalTime`) with both downloads, measured on the same evening | 309 ms (297 to 321) | 308 ms (301 to 318), and with the final code 295 ms (287 to 298) |

On a Pixel 11 Pro with Android 17 and WebView 159, in airplane mode:

| | Result |
|---|---|
| Map from "Red River Gorge", 5 times | 591 to 846 ms until the first tiles are drawn |
| 12 gestures with one or two fingers in 11 s, with the final code | None of 673 frames was slower than 33 ms, the slowest took 17 ms |
| Position outside, with the precise location | The dot appeared after about 10 s, with a circle of about 75 m, and followed the climber. It looked right, but there is no detailed map of that place to compare it with. |
| "Don't allow", only the approximate location, and the location of the phone off | The expected message each time, and no dot with the approximate location |
| A map file of 24,738,023 bytes | Stored after 2.2 s through USB, opened in 58 to 69 ms, and drawn after 738 ms |

| Update of a download from before Phase 2c | Question | Time through USB |
|---|---|---|
| Kentucky | Map, 10.4 MB | 1.3 s |
| Vermont | Map, 3.1 MB, and no photo again | 0.4 s |

**An interrupted update:** the app was swiped away after 6.2 of 10.4 MB of the new map. In airplane mode, it then said "the new map is missing" and drew the old map after 814 ms. "Continue" loaded the pack and the whole map again, and then only the new map of the region was left. After deleting Kentucky, only the map of Falls of Lana was left.

### Search

Measured on 2027-01-02 with the finished package of step 2 of [Phase 2d](../designs/phase-2d-search-and-filters.md#a-trial-on-the-phone), which has 588,193 bytes, and the pack of Kentucky. The page and the pack came from the computer through USB.

| | Pixel 11 Pro, Chrome 159, 3 new pages | The same, 6 more times on each page | Chromium 156 on the computer, first and later |
|---|---|---|---|
| Loading the package | 39 to 75 ms | | 16 ms |
| Reading the text of the pack | 99 to 122 ms | 97 to 124 ms | 16 and 16 to 19 ms |
| Opening the pack | 62 to 72 ms | 30 to 46 ms | 33 and 21 to 24 ms |
| Making the index | 70 to 75 ms | 43 to 55 ms | 61 and 41 to 45 ms |
| Searching for "creap show" | 2.1 to 2.3 ms | 0.6 to 0.9 ms | 1.4 and 0.4 to 0.7 ms |
| **Together** | **329, 292 and 306 ms, so 306 ms in the median** | 184 to 230 ms | 130 and 81 to 91 ms |

*   The limit was 400 ms. We had expected less than 250 ms. About a third is reading the text through USB. In the app, the text comes from a file on the phone, which took [35 to 89 ms](../designs/phase-2b-downloads.md#what-we-have-already-tried) on an emulator.
*   **Memory of the package:** 16.3 MB after the first index and after the seventh one. With two packs of Kentucky open at the same time, and two indexes, 30.7 MB.

**The finished app,** on the same phone with WebView 159, in airplane mode, with the downloads of Kentucky and Vermont from before Phase 2d. The times are from the remote debugger: from the event of the key to the next drawn frame.

| | Result |
|---|---|
| First search after a cold start, "creap show" | 26 ms after the key, because the page makes the index when it opens |
| From opening the page to the first results, 5 cold starts | 247, 252, 252, 258 and 274 ms |
| 5 later searches | 23, 59, 20, 17 and 15 ms |
| Memory of `beta-pack`, before and after 5 searches with pages of Kentucky in between | 26.5 and 26.5 MB |
| Memory of `beta-core` | 1.2 MB |
| Start of the app: cold starts (`TotalTime`), both versions installed new one after the other | Medians of 307 and 308 ms before Phase 2d, and of 303 and 307 ms after it |

| | Before Phase 2d | After it |
|---|---|---|
| The package `beta-pack` | 532,909 bytes | 589,329 bytes |
| The package `beta-core` | 68,896 bytes | 70,246 bytes |
| JavaScript that the start loads, not compressed, both measured in the same way | 380,388 bytes | 386,969 bytes |
| APK for debugging, after a build that was not clean | 5.94 MB | 6.21 MB |

The first value of the JavaScript is not the 389,865 bytes of [Phase 2c](#maps), because it was measured in another way.

| `/v1/search`, with a debug build of the server | |
|---|---|
| First search, which makes the index, in 2 tries | 455 and 605 ms |
| 20 requests one after the other, for several questions | Medians of 3 to 8 ms |
| Memory of the server (working set) before and after the first search | 14.3 to 14.7 MB, and 26.9 to 27.0 MB |

`check:packs` compared 90 searches with 4,976 results, and found no difference.

**Names and types** in the packs of Kentucky (3,318 climbs, 303 areas) and Vermont (38 climbs, 10 areas):

| | Kentucky | Vermont |
|---|---|---|
| Climbs without a name | 20 | 1 |
| Climbs with a second name | 95 | 0 |
| Names that several climbs share | 20, such as "Creep Show" with 3 | 0 |
| Names with an accent | 2: "Holé Molé" and "Vidal-Bost Memorial Arête" | 0 |
| Names with an apostrophe | 216, of which 11 have the curly form `’` | 3 |
| Climbs without a type | 54 | 1 |
| Climbs with a topo | 0 | 7 |
| Climbs without any grade; with only unreadable ones, such as `3rd` | 41; 5 | 2; 0 |
| The widest readable grade | 13 rows (`V0-1`) | 8 rows (`5.11`) |

## What other apps do

| App | Approach | Problem |
|---|---|---|
| OpenBeta | `-1` for an unknown number | It can be shown or added up by mistake |
| OpenBeta | A climb has its crag's position, without a mark | An app could place the route in the wrong spot |
| [OsmAPP](https://github.com/zbycz/osmapp), which runs openclimbing.org | Uses the first grade it finds in some places | Other grades are hidden |
| Both | One value per field | A merge must drop one source's value |
