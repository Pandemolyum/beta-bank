# Test data

Used by the tests in [`crates/beta-core/tests/`](../crates/beta-core/tests/), [`crates/beta-server/tests/`](../crates/beta-server/tests/), [`app/wasm-tests/`](../app/wasm-tests/), [`app/src/`](../app/src/) and [`app/e2e/`](../app/e2e/). Not part of the app or the server.

The [MIT license](../LICENSE) of the code does **not** cover the records in `osm/`, `openbeta/` and `commons/`, and the map in `map/`.

| Folder | Source | License | Attribution |
|---|---|---|---|
| `osm/` | [OpenStreetMap](https://www.openstreetmap.org/copyright), through the [Overpass API](https://overpass-api.de/) | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | © OpenStreetMap contributors |
| `openbeta/` | [OpenBeta](https://openbeta.io/), through its [GraphQL API](https://api.openbeta.io) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | OpenBeta |
| `commons/` | [Wikimedia Commons](https://commons.wikimedia.org/), through its [API](https://commons.wikimedia.org/w/api.php). Only metadata, no photos. | Per photo, see below | Per photo, see below |
| `map/` | A cut of a [Protomaps](https://docs.protomaps.com/basemaps/downloads) build, which is made from [OpenStreetMap](https://www.openstreetmap.org/copyright), [Natural Earth](https://www.naturalearthdata.com/) and [ESA WorldCover](https://esa-worldcover.org/en) | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/), public domain, and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | © OpenStreetMap contributors, Protomaps, ESA WorldCover |
| `expected/` | Made for this project. Some single texts, and the line in the last three entries of `line-distances.json`, are copied from OSM tags (© OpenStreetMap contributors, [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/)). | [MIT](../LICENSE) | |
| `api/` | Made for this project: answers of the server to made-up data | [MIT](../LICENSE) | |

All records were fetched on 2026-12-23, except `osm/shawangunks.json`, `osm/red-river-gorge-areas.json`, `osm/matching.json` and `openbeta/matching.json`, which were fetched on 2026-12-24, `osm/hazards.json`, which was fetched on 2026-12-25, and the two files `falls-of-lana.json`, which were fetched on 2026-12-27. Real data changes, so the tests check these files and not the live sources. The designs of [Phase 0b](../docs/designs/phase-0b-data-types-grades-topo.md#real-records), [Phase 1a](../docs/designs/phase-1a-osm-import.md#test-data), [Phase 1b](../docs/designs/phase-1b-openbeta-import.md#test-data), [Phase 1d](../docs/designs/phase-1d-area-and-climb-screens.md#test-data) and [Phase 1f](../docs/designs/phase-1f-topo-viewer.md#test-data) list what each record tests. Phase 1a uses `osm/shawangunks.json` and `osm/red-river-gorge-areas.json`, and also objects from `osm/quebec.json` and `osm/single-cases.json`. Phase 1b uses the two `matching.json` files, and also objects from the files of Red River Gorge. Phase 1d uses `osm/hazards.json`, and Phase 1f the two files `falls-of-lana.json`.

## `osm/`

Objects are fetched by ID, together with the members of a route relation and the crags that contain an object:

```text
[out:json][timeout:60];
(node(id:…);way(id:…);rel(id:…);)->.a;
.a out meta center;
.a >; out meta center;
.a <; out meta center;
```

The three files of 2026-12-24, `osm/hazards.json` and `osm/falls-of-lana.json` contain only the objects themselves (`.a out meta center;`). Those of Falls of Lana were taken from the answer to the import of the region.

Only the objects that a test needs are kept, and the names and IDs of mappers are removed (`user`, `uid` and `changeset`). Remove them from new records too. The objects are otherwise unchanged. The header of the answer is shortened, and each object is on one line.

## `openbeta/`

The answers of these queries, combined into one file for each phase. The values are unchanged. First-ascent names are kept, because they are part of the route data.

```graphql
climb(uuid: "…") {
  uuid name fa length boltsCount safety
  grades { yds vscale french font uiaa ewbank brazilianCrux wi }
  type { trad sport bouldering deepwatersolo alpine snow ice mixed aid tr }
  metadata { lat lng leftRightIndex }
  content { description location protection }
  pitches { id }
  parent { uuid }
}
area(uuid: "…") {
  uuid areaName
  metadata { leaf isBoulder isDestination lat lng leftRightIndex }
  content { description }
  ancestors
}
```

## `api/`

Whole answers of the [read API](../docs/designs/phase-1c-read-api.md#the-json-format). The server test compares them with its real answers, and the tests of the app use them as answers. So a change of the format can't break the app unnoticed.

All climbs, areas and values are made up, except the names and IDs of the three OpenBeta areas at the top (USA, Kentucky and Red River Gorge, CC0). The two photos and their author "Nobody & Sons" are made up too, and the addresses of their images don't exist. The license and attribution inside the files are what the server sends with every answer. They don't apply to these files. Our IDs are replaced by numbers, and all files come from one data set, so the links between them work.

| File | Answer to |
|---|---|
| `areas.json` | `/v1/areas` |
| `region.json` | Red River Gorge, with two areas that are not placed |
| `long-wall.json` | "Long Wall", which contains "Made-up Wall" |
| `crag.json` | "Made-up Wall" |
| `climb.json` | "Long", with every warning except "gone" |
| `photo.json` | The photo "Made-up Wall.jpg", with the lines of "Long" and "Right". They share a part. |
| `map.json` | `/v1/map`. Its map file is the one in `map/`, under the name that `import:map` would give it. |
| `pack.json` | `/v1/packs/…` for Red River Gorge: the [source data](../docs/designs/phase-2a-region-packs.md#the-format-of-a-pack) of the other files, except `areas.json` and `map.json`. The reader gives the same answers from it. The copies of the photos are made up: their names are the SHA-256 values of short texts. |
| `search.json` | `/v1/search?q=long`: an area and a climb. The [index of the search](../docs/designs/phase-2d-search-and-filters.md) gives the same answer from `pack.json`. |
| `search-filter.json` | `/v1/search?routes=yds:5.6:5.9`: climbs in the order of their crags, and some whose grade is unclear |

If the format changes on purpose, write the files again from `app/`, and check the difference with `git diff`. The database must run:

```sh
BETA_WRITE_FIXTURES=1 npm run test:db
```

## `map/`

`made-up-wall.pmtiles` is a real map with 0.01 degrees to each side of 37.7003, -83.7003, the position of the made-up crag "Made-up Wall" in `api/`. It has only zoom 12 to 15, because each tile of the low zooms has 50 to 180 KB. It is from the build of 2027-01-01, has 66,515 bytes, and was made with this command, where the image is `pmtilesImage` in [`app/package.json`](../app/package.json):

```sh
docker run --rm --volume <folder>:/out <image> \
  extract https://build.protomaps.com/20270101.pmtiles /out/made-up-wall.pmtiles \
  --bbox=-83.7103,37.6903,-83.6903,37.7103 --minzoom=12
```

Protomaps keeps a build for about a week, so use a newer one if this one is gone. Then the name, the size and the SHA-256 value in the tests change too. [`import:map`](../docs/designs/phase-2c-map-view.md#making-a-map-file) makes the maps of whole regions.

## `commons/`

`photos.json` is the answer of this query, not changed:

```text
https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2
  &prop=imageinfo&iiprop=timestamp|size|extmetadata&titles=File:<name>|File:<name>
```

`falls-of-lana.json` is a file that [`import:commons`](../docs/designs/phase-1f-topo-viewer.md#asking-commons) saved, with the answers for four photos in three widths. **Three made-up photos are added:** "Old Name.jpg", which was renamed, "Unknown.jpg", which Commons does not have, and "No Fields.jpg" without any field for a credit. Their addresses don't exist.

The license below is that of the photo. Text from the file page, such as the description, is under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), and structured data is under CC0.

| Photo | Author | License |
|---|---|---|
| [Roviště - El Krakonoš.jpg](https://commons.wikimedia.org/wiki/File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A1.jpg) | [Jvaclavik](https://commons.wikimedia.org/wiki/User:Jvaclavik) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| [Roviště - El Krakonoš2.jpg](https://commons.wikimedia.org/wiki/File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A12.jpg) | [Jvaclavik](https://commons.wikimedia.org/wiki/User:Jvaclavik) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| [North Overhangs base.jpg](https://commons.wikimedia.org/wiki/File:North_Overhangs_base.jpg) | Adamfranco | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0) |
| [The Box at Lana.jpg](https://commons.wikimedia.org/wiki/File:The_Box_at_Lana.jpg) | Adamfranco | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0) |
| [Otter, a.k.a. The Crack.jpg](https://commons.wikimedia.org/wiki/File:Otter%2C_a.k.a._The_Crack.jpg) | Adamfranco | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0) |
| [Red Squirrel climbing route at Falls of Lana.jpg](https://commons.wikimedia.org/wiki/File:Red_Squirrel_climbing_route_at_Falls_of_Lana.jpg) | Adamfranco | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0) |
