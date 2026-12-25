# Notes for Import, Storage and Sync

*   **Last updated:** 2026-12-25
*   **Status:** Proposals from a review of the [Phase 0b](../designs/phase-0b-data-types-grades-topo.md) idea. The points of step 5 are decided in the [Phase 1a design](../designs/phase-1a-osm-import.md), those of step 6 in the [Phase 1b design](../designs/phase-1b-openbeta-import.md), and that of step 7 in the [Phase 1c design](../designs/phase-1c-read-api.md). The others are still open.

Points that Phase 0b does not need, but that later steps of the [build plan](../designs/PLAN-OVERVIEW.md) should settle. [What OSM and OpenBeta contain](osm-openbeta-data-coverage.md) has the measurements.

| Step | Point | Proposal |
|---|---|---|
| 5, OSM import | `beta-core` cannot create our route and area IDs, because it has no random numbers. | **Decided:** PostgreSQL creates the ID, and the table [`source_link`](../designs/phase-1a-osm-import.md#tables) leads from a source to its ID. |
| 5 | OSM objects can be deleted, and no record says so. | **Decided:** they stay, with the time in [`missing_since`](../designs/phase-1a-osm-import.md#when-an-object-is-gone). |
| 5 | The stored format will change later. | **Decided:** the number of the last [migration](../../crates/beta-ingest/migrations/) is the schema version. |
| 6, OpenBeta import | Two routes can turn out to be the same one after both have an ID. | **Decided:** both IDs stay. The ID of the OSM climb counts, and the ID of the OpenBeta climb is [another name](../designs/phase-1b-openbeta-import.md#how-ids-stay-the-same) for it, as long as they match. |
| 6 | The order along the wall can be missing or used twice. 17 of 196 crags in Red River Gorge are affected. | **Decided:** the value that repeats is always `999999`, and is [read as unknown](../designs/phase-1b-openbeta-import.md#the-order-along-the-wall). The order starts at 0, and we read its name, `leftRightIndex`, as from left to right. |
| 7, read API | Parents could form a loop. The samples have none, but nothing prevents it. | **Decided:** a link that would close a loop is [left out](../designs/phase-1c-read-api.md#how-the-tree-is-made) of the stored tree, and the import reports it. Every walk through the tree also ends by itself. |
| 8, route detail | Sources disagree on grades and lengths. | `beta-core` returns all values and picks no winner. |
| 8 | The app needs its own TypeScript types for the [answers of the server](../designs/phase-1c-read-api.md#the-json-format). Nothing fails if the two formats differ. | Save the expected answers of the server tests as files in [`fixtures/`](../../fixtures/README.md), and let the Angular tests read the same files. They contain OSM data, so they need its license notice there. |
| 11, region packs | An old app can receive data from a newer server. With the default `serde` enums, one unknown style or anchor type makes the whole record fail. | Put a schema version in each pack, and give every open list a case for other text. |

## Types across the WASM boundary

Step 8 decides how whole records cross to TypeScript. Results of a small test:

| Approach | Package size |
|---|---|
| Plain strings | 22 KB |
| `wasm-bindgen` classes | 27 KB |
| Typed objects with `tsify` 0.5.8 | 90 KB |
| JSON text | 127 KB |

If `tsify` is used, use its `Ts<T>` wrapper. The older attributes `into_wasm_abi` and `from_wasm_abi` leak memory and are deprecated.
