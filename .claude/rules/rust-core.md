---
paths:
  - "crates/beta-core/**"
  - "crates/beta-pack/**"
---

# beta-core and beta-pack crates

`beta-core` is compiled twice: to `wasm32-unknown-unknown` via wasm-pack for the app, and natively for `beta-server`, `beta-ingest`, `beta-db` and `beta-pack`. `beta-pack` is compiled twice too: natively for `beta-server` and `beta-db`, and to a second WASM package, the reader of region packs. Anything here must behave identically in both.

- **What belongs where:** `beta-core` has the parsers and the rules about climbs. `beta-pack` has what lies between stored objects and the JSON answers: putting the objects of an ID together, the order of lists, the JSON format, the credits, and the format and the reader of packs. The rules of the search (names, typos, grades, types) are in `beta-core/src/search.rs`, and its index and the reading of a question in `beta-pack/src/search.rs`. Its function `words` is not `comparable_name`, which decides if two records are the same climb: don't use one for the other. `beta-db` has only queries. The server and the reader call the same functions of `beta-pack`. The only rule that exists twice is counting climbs (SQL in `beta-db/src/tree.rs`, and `climb_count` in `beta-pack/src/map.rs`, which the map and the reader use). Which areas are points on the map is also in `map.rs`: those with a position and a climb that is sorted directly into them.
- **`serde` stays out of `beta-core`,** because the app loads that package at each start. The second one is loaded only for a downloaded area.
- After a change of an answer, a query or the format, run `npm run test:db` and `npm run check:packs`. If an older reader would show something wrong or leave out a warning, raise `FORMAT` in `beta-pack/src/format.rs`.
- In `beta-pack`, make maps and sets with `collect.rs` and not with `collect()`, which adds sorting code for each type. Sorting a list of a new type costs 10 to 26 KB too, and a map with a new type of values 5 KB: reuse a type that exists, as `BTreeMap<Uuid, i64>`.
- Must build for `wasm32-unknown-unknown`. No `std::fs`, `std::net`, threads, `tokio`, or system time calls in core logic; take time, randomness and I/O as inputs from the caller.
- Select WASM glue by build target (`cfg(all(target_arch = "wasm32", target_os = "unknown"))`), never by a Cargo feature: a forgotten feature gives a package without exports and no error. This also keeps JS bindings out of the server build.
- Keep `wasm-bindgen` exports in the thin boundary module (`src/boundary.rs`); domain types and functions stay plain Rust and are unit-tested natively.
- Boundary functions never panic on input data. Return an error, or a value that marks the input as unreadable.
- Results of the parsers cross the WASM boundary as `wasm-bindgen` classes. Methods borrow the object (`&self`): never pass one to Rust by value, because TypeScript can't use it afterwards. Whole records cross only as JSON text, in the answers of `PackReader` (`beta-pack/src/boundary.rs`). Online, the server applies the rules and the app displays the results. There are three exceptions. `Grade::show_in` and `Length::convert`: the app converts grades and lengths for display itself, through `app/src/app/core/conversion.ts`. And `lineDistance`: the viewer of photos calls it once for each line when the climber taps, and can't wait for the server. And `gradeSteps`: the grades of a system, for the choices of the filter. Keep the exported surface small and stable since the Angular app depends on it.
- A field needs real data that fills it, or a named step in the build plan that uses it.
- Never edit the files in `data/sandbag/`. Corrections go in `grade.rs`.
- Watch binary size: avoid heavy deps (big regex/unicode tables, full image codec sets) without a reason; enable only needed features.
- Verify both targets after changes, from `app/`: `npm run check:rust`, `npm run wasm` and `npm run test:wasm`.
