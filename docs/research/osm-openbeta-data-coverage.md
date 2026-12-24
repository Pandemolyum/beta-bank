# What OSM and OpenBeta Contain

*   **Last updated:** 2026-12-24
*   **Used by:** [Phase 0b design](../designs/phase-0b-data-types-grades-topo.md), [Phase 1a design](../designs/phase-1a-osm-import.md), and steps 6 to 10 of the [build plan](../designs/PLAN-OVERVIEW.md)

Measurements of the two open route databases, made while designing the data types. They help to decide how to import, match and show the data. Sources and licenses are in [FEATURES.md §2](../FEATURES.md#2-open-climbing-data-sources-research).

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). OpenBeta data is under [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

The scripts and queries were not saved, so the numbers cannot be repeated exactly. "Read" means that a parser returned a value, not that the value is right.

## Samples

All data was fetched on 2026-12-14.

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
| Order of routes along the wall | Not stored | Only in the API. Complete and unique in 179 of 196 Red River Gorge crags. |
| Area tree | Thin: 2,214 of 2,952 North American areas and crags have no parent | Complete from country to crag. All 224 Red River Gorge areas have a name, a position and a full chain of parents. |
| Topo lines | 12 objects on 6 photos in North America | Not checked. Photos are outside the CC0 license. |

**The OpenBeta export has less than the API.** It has no route order and no area IDs. It gives area names only, down to 5 levels, while Red River Gorge uses 6. Step 6 has to choose between them.

**Some areas have two parents:** 5 areas and 3 routes across both OSM regions. The samples contain no loops, but that does not prove that there are none.

## How well the sources match

Red River Gorge, Kentucky. Nobody checked the matches by hand.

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

**For step 6:**

*   Crags match better through their routes than by name.
*   One OpenBeta area must be able to link to several OSM crags.

## Lengths

| Sample | Lengths | Readable | Without a unit |
|---|---|---|---|
| North America | 3,222 | 3,170. The other 52 are `0`. | 3,177 (99%) |
| Czech region | 819 | 814 | 48 |

*   The OSM wiki says that a length without a unit is in metres. Nothing shows whether each mapper followed that.
*   Of 3,042 lengths without a unit, on routes not marked as multi-pitch, 47 are over 50 m and some reach 150 m. They may be feet or the total of several pitches.
*   484 North American routes are known to be multi-pitch. Only 136 of them have a length.
*   Worldwide there are 17,373 values: 16,493 of `climbing:length` and 880 of `climbing:length:max`. None is a range.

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

## Anchors

Anchor data is rare and spread over several tags: `climbing:anchor` (about 50 uses worldwide), `climbing:bolt=anchor`, `climbing:anchor:bolts`, `climbing:lower_off`, `climbing:chains` and `climbing:abseil_point`.

*   Some tags are on the route, and others on a separate `route_top` point. 238 of 403 North American route ways include such a point.
*   Worldwide, 1,793 topo lines end at an anchor marker. This shows that there is an anchor, but not its type.

## Topo lines and photos

*   Of the 8,290 values, 8,207 are lines. The other 83 are mostly file names in the wrong tag.
*   1,265 values come from numbered tags such as `wikimedia_commons:2:path`, so one object can have lines on several photos.
*   All 200 photos in the sample have an author and a license.
*   The topo viewer (step 10) has almost nothing to show in North America at launch.

## How OSM maps areas and tops

Measured on 2026-12-23 and 2026-12-24, for the [OSM import](../designs/phase-1a-osm-import.md#the-problem).

| Region | Finding |
|---|---|
| Red River Gorge | 197 area objects describe 169 areas. 20 areas are a relation with a cliff line of the same name inside it. 8 are two separate objects with the same name, 16 to 232 m apart. |
| Red River Gorge | None of the 93 crag relations is in an area. 28 of 1,607 climbs are in no relation: 7 are a point on the line of a crag, and 21 have no area. |
| Shawangunks | 10 route lines contain 8 bottom points and 9 tops as vertices. 14 more tops are on no line. |
| Quebec | A relation groups the lines of the pitches. |

## Memory and storage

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

## What other apps do

| App | Approach | Problem |
|---|---|---|
| OpenBeta | `-1` for an unknown number | It can be shown or added up by mistake |
| OpenBeta | A climb has its crag's position, without a mark | An app could place the route in the wrong spot |
| [OsmAPP](https://github.com/zbycz/osmapp), which runs openclimbing.org | Uses the first grade it finds in some places | Other grades are hidden |
| Both | One value per field | A merge must drop one source's value |
