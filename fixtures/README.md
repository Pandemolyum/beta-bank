# Test data

Used by the tests in [`crates/beta-core/tests/`](../crates/beta-core/tests/), [`crates/beta-server/tests/`](../crates/beta-server/tests/), [`app/wasm-tests/`](../app/wasm-tests/), [`app/src/`](../app/src/) and [`app/e2e/`](../app/e2e/). Not part of the app or the server.

The [MIT license](../LICENSE) of the code does **not** cover the records in `osm/`, `openbeta/` and `commons/`.

| Folder | Source | License | Attribution |
|---|---|---|---|
| `osm/` | [OpenStreetMap](https://www.openstreetmap.org/copyright), through the [Overpass API](https://overpass-api.de/) | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | © OpenStreetMap contributors |
| `openbeta/` | [OpenBeta](https://openbeta.io/), through its [GraphQL API](https://api.openbeta.io) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | OpenBeta |
| `commons/` | [Wikimedia Commons](https://commons.wikimedia.org/), through its [API](https://commons.wikimedia.org/w/api.php). Only metadata, no photos. | Per photo, see below | Per photo, see below |
| `expected/` | Made for this project. Some single texts are copied from OSM tags. | [MIT](../LICENSE) | |
| `api/` | Made for this project: answers of the server to made-up data | [MIT](../LICENSE) | |

All records were fetched on 2026-12-23, except `osm/shawangunks.json`, `osm/red-river-gorge-areas.json`, `osm/matching.json` and `openbeta/matching.json`, which were fetched on 2026-12-24, and `osm/hazards.json`, which was fetched on 2026-12-25. Real data changes, so the tests check these files and not the live sources. The designs of [Phase 0b](../docs/designs/phase-0b-data-types-grades-topo.md#real-records), [Phase 1a](../docs/designs/phase-1a-osm-import.md#test-data), [Phase 1b](../docs/designs/phase-1b-openbeta-import.md#test-data) and [Phase 1d](../docs/designs/phase-1d-area-and-climb-screens.md#test-data) list what each record tests. Phase 1a uses `osm/shawangunks.json` and `osm/red-river-gorge-areas.json`, and also objects from `osm/quebec.json` and `osm/single-cases.json`. Phase 1b uses the two `matching.json` files, and also objects from the files of Red River Gorge. Phase 1d uses `osm/hazards.json`.

## `osm/`

Objects are fetched by ID, together with the members of a route relation and the crags that contain an object:

```text
[out:json][timeout:60];
(node(id:…);way(id:…);rel(id:…);)->.a;
.a out meta center;
.a >; out meta center;
.a <; out meta center;
```

The three files of 2026-12-24 and `osm/hazards.json` contain only the objects themselves (`.a out meta center;`).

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

All climbs, areas and values are made up, except the names and IDs of the three OpenBeta areas at the top (USA, Kentucky and Red River Gorge, CC0). The license and attribution inside the files are what the server sends with every answer. They don't apply to these files. Our IDs are replaced by numbers, and all files come from one data set, so the links between them work.

| File | Answer to |
|---|---|
| `areas.json` | `/v1/areas` |
| `region.json` | Red River Gorge, with two areas that are not placed |
| `long-wall.json` | "Long Wall", which contains "Made-up Wall" |
| `crag.json` | "Made-up Wall" |
| `climb.json` | "Long", with every warning except "gone" |

If the format changes on purpose, write the files again from `app/`, and check the difference with `git diff`. The database must run:

```sh
BETA_WRITE_FIXTURES=1 npm run test:db
```

## `commons/`

The answer of this query, not changed:

```text
https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2
  &prop=imageinfo&iiprop=timestamp|size|extmetadata&titles=File:<name>|File:<name>
```

The license below is that of the photo. Text from the file page, such as the description, is under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), and structured data is under CC0.

| Photo | Author | License |
|---|---|---|
| [Roviště - El Krakonoš.jpg](https://commons.wikimedia.org/wiki/File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A1.jpg) | [Jvaclavik](https://commons.wikimedia.org/wiki/User:Jvaclavik) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| [Roviště - El Krakonoš2.jpg](https://commons.wikimedia.org/wiki/File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A12.jpg) | [Jvaclavik](https://commons.wikimedia.org/wiki/User:Jvaclavik) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
