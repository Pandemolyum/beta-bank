# Notes for Import, Storage and Sync

*   **Last updated:** 2026-12-24
*   **Status:** Proposals from a review of the [Phase 0b](../designs/phase-0b-data-types-grades-topo.md) idea. The points of step 5 are decided in the [Phase 1a design](../designs/phase-1a-osm-import.md), and the others are still open.

Points that Phase 0b does not need, but that later steps of the [build plan](../designs/PLAN-OVERVIEW.md) should settle. [What OSM and OpenBeta contain](osm-openbeta-data-coverage.md) has the measurements.

| Step | Point | Proposal |
|---|---|---|
| 5, OSM import | `beta-core` cannot create our route and area IDs, because it has no random numbers. | **Decided:** PostgreSQL creates the ID, and the table [`source_link`](../designs/phase-1a-osm-import.md#tables) leads from a source to its ID. |
| 5 | OSM objects can be deleted, and no record says so. | **Decided:** they stay, with the time in [`missing_since`](../designs/phase-1a-osm-import.md#when-an-object-is-gone). |
| 5 | The stored format will change later. | **Decided:** the number of the last [migration](../../crates/beta-ingest/migrations/) is the schema version. |
| 6, OpenBeta import | Two routes can turn out to be the same one after both have an ID. | Define what happens to the IDs when routes merge, before step 16 stores ticks. |
| 6 | The order along the wall can be missing or used twice. 17 of 196 crags in Red River Gorge are affected. | Show it as unknown. Define the direction and the first number. |
| 7, read API | Parents could form a loop. The samples have none, but nothing prevents it. | Every walk up the area tree needs a guard against loops. |
| 8, route detail | Sources disagree on grades and lengths. | `beta-core` returns all values and picks no winner. |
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
