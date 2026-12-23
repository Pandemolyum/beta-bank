# Test data

Used by the tests in [`crates/beta-core/tests/`](../crates/beta-core/tests/) and [`app/wasm-tests/`](../app/wasm-tests/). Not part of the app or the server.

The [MIT license](../LICENSE) of the code does **not** cover the records in `osm/`, `openbeta/` and `commons/`.

| Folder | Source | License | Attribution |
|---|---|---|---|
| `osm/` | [OpenStreetMap](https://www.openstreetmap.org/copyright), through the [Overpass API](https://overpass-api.de/) | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | © OpenStreetMap contributors |
| `openbeta/` | [OpenBeta](https://openbeta.io/), through its [GraphQL API](https://api.openbeta.io) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | OpenBeta |
| `commons/` | [Wikimedia Commons](https://commons.wikimedia.org/), through its [API](https://commons.wikimedia.org/w/api.php). Only metadata, no photos. | Per photo, see below | Per photo, see below |
| `expected/` | Made for this project. Some single texts are copied from OSM tags. | [MIT](../LICENSE) | |

All records were fetched on 2026-12-23. Real data changes, so the tests check these files and not the live sources. The [Phase 0b design](../docs/designs/phase-0b-data-types-grades-topo.md#real-records) lists what each record tests.

## `osm/`

Objects are fetched by ID, together with the members of a route relation and the crags that contain an object:

```text
[out:json][timeout:60];
(node(id:…);way(id:…);rel(id:…);)->.a;
.a out meta center;
.a >; out meta center;
.a <; out meta center;
```

Only the objects that a test needs are kept. The names and IDs of mappers are removed (`user`, `uid` and `changeset`). Nothing else is changed. Remove them from new records too.

## `openbeta/`

The answers for `climb(uuid: …)` and `area(uuid: …)`, with the fields that [`openbeta.rs`](../crates/beta-core/src/openbeta.rs) reads and a few more. Not changed.

## `commons/`

The answer of this query, not changed:

```text
https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2
  &prop=imageinfo&iiprop=timestamp|size|extmetadata&titles=File:<name>|File:<name>
```

| Photo | Author | License |
|---|---|---|
| [Roviště - El Krakonoš.jpg](https://commons.wikimedia.org/wiki/File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A1.jpg) | [Jvaclavik](https://commons.wikimedia.org/wiki/User:Jvaclavik) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| [Roviště - El Krakonoš2.jpg](https://commons.wikimedia.org/wiki/File:Rovi%C5%A1t%C4%9B_-_El_Krakono%C5%A12.jpg) | [Jvaclavik](https://commons.wikimedia.org/wiki/User:Jvaclavik) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
