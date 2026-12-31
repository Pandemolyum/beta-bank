# Phase 1c: Read API

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-24
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

This design adds a server that answers questions about the areas and climbs that [Phase 1a](phase-1a-osm-import.md) imported from OpenStreetMap (OSM) and [Phase 1b](phase-1b-openbeta-import.md) from OpenBeta. It covers step 7 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path), without photos.

One command starts the server on the development computer. As all commands here, it runs from `app/`, and it needs the database and data from both imports:

```sh
npm run db:start
npm run import:osm -- red-river-gorge
npm run import:openbeta -- red-river-gorge
npm run server
```

A browser or `curl` can then walk from the country down to a single climb. The [app](../FEATURES.md#4-architecture-overview), which will run on phones and also work offline, does not use the server until step 8.

Two things are new below the server. Both imports now also store **one area tree** made from both sources, and a new crate loads complete climbs and areas from the database.

**Words in this document,** in addition to those of [Phase 1a](phase-1a-osm-import.md#overview) and [Phase 1b](phase-1b-openbeta-import.md#overview):

| Word | Meaning |
|---|---|
| Group | All OSM objects that describe [one climb or area](phase-1a-osm-import.md#which-objects-describe-one-climb), such as a line with a top point |
| Main object, part | An ID stands for its main object. Parts add their records to it. The table `source_link` stores both. ["Jac Mac"](phase-1b-openbeta-import.md#how-ids-stay-the-same) is an example. |
| Merged climb, merged area | One climb or area after matching: a matched pair, or one that only one source has. It has one ID that counts. All its other IDs are other names. |
| Tree | Which merged area contains which merged areas and climbs. A **tree link** is one row of it. |
| Region area | The OpenBeta area that stands for an imported region, such as "Red River Gorge" |
| Placed | A source or a match says which area contains it. What is not placed is listed directly below the region area. |
| Gone, current | An object is gone if it has `missing_since`. Otherwise it is current. |
| Saved answer | What OSM or OpenBeta sent, as a file in `target/osm/` or `target/openbeta/`. `--file <path>` imports it again. |
| Route | The name of a climb in code and in the API |

"Step" with a number from 7 on is a step of the build plan.

**Decided by the author on 2026-12-24:**

*   **Photos move to step 10.** No OSM object in Red River Gorge links to a photo, and nothing imports photo credits yet.
*   **The API gives one merged tree,** and not one tree for each source.
*   **The imports store the tree.** The rule is in `beta-core`, and the server only reads the result.
*   **The API sends the values that `beta-core` read,** each with its original text, and not the untouched source data.

**Decided after the review, on the same day:**

*   **Values of deleted objects are not sent** if the climb or area still has a current object.
*   **The tree needs OpenBeta data, and there is one region.** A second region needs a change to the table first.
*   **An area in a list has its coordinates,** and no count of its climbs.
*   **Hazard tags of OSM are not sent yet.** Step 8 must read them before it shows a climb.

## The Problem

### What the two sources say about areas

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-24 in the database with both imports.

| What | OSM | OpenBeta |
|---|---|---|
| Areas after joining | 169 | 228, with Kentucky and USA |
| Levels of areas | At most 2 | 6, from the country down |
| Climbs | 1,607 | 2,674, each in one crag |

*   **Neither tree is enough.** That of OpenBeta goes from the country down to every crag, but does not divide a crag into sides, such as the "Right Side" of "Chica Bonita Wall". OSM has these sides, but almost nothing above them.
*   **The same climb is in both.** 963 climbs would be listed twice if we only put the trees next to each other.
*   **36 OSM areas have [no link to OpenBeta](phase-1b-openbeta-import.md#which-areas-are-the-same),** and 15 of them contain climbs.
*   **The database does not store which merged area contains which climb.** This follows from relations, points on lines, parents and matches, and today only the imports work it out.

### What can go wrong

*   **A loop.** OSM can say that A is in B while OpenBeta says that B is in A. Anyone can edit both. A walk through the tree would never end.
*   **An old ID.** 1,056 IDs are [another name](phase-1b-openbeta-import.md#how-ids-stay-the-same) for a climb or area with a different ID. Today every chain has one step, but longer ones are possible.
*   **A value from a deleted object.** Objects that are gone stay linked, so an answer could show an outdated grade, or a pitch that no longer exists.
*   **A missing credit.** The merged data is under the ODbL, which [requires attribution](../FEATURES.md#23-data-strategy). If an answer has none, a client can't know what it must show.
*   **An import during a request.** A request needs several queries. If an import ends between two of them, the answer mixes old and new data.

## Goals

1.  **Every climb of Red River Gorge can be reached by walking down the tree** from the country.
2.  **Every merged climb and area of the last imports is in the tree.** A climb is listed at its most exact place or places, and not again in the areas above them.
3.  **Every ID that is still linked to an object leads to an answer,** also if it is another name, or if all its objects are gone.
4.  **Every record names its source and keeps the original text of its values.** If sources disagree, all their values are in the answer. Only lists are shorter: they have [one main name, type and position](#the-api), chosen by a fixed rule.
5.  **Every successful answer has the license and the attribution.**
6.  **A loop in the sources can't stop the import or the server.**
7.  **A climb with current objects has the same records as in the import,** except for the parents, which the tree replaces.

## Non-Goals

*   **Photos and topo lines** (step 10), see [Notes for later steps](#notes-for-later-steps).
*   **Changes in the app** (step 8), and access from its web page ([CORS](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS)).
*   **Running the server for others.** By default it listens only on the development computer. There is no TLS, no login, and no limit on the number of requests.
*   **Search and filters** (step 14), **a map** (step 13) and **downloads for offline use** (step 11).
*   **Writing anything.** The connections of the server are read-only.
*   **Tags that `beta-core` does not read.** They [stay in the database](phase-0b-data-types-grades-topo.md#records-and-sources) and are not sent. Some are about safety, such as `climbing:hazard:long_runout`. The imported region has no hazard tag. Step 8 must read them before it shows a climb.
*   **A second region, or a region without OpenBeta data.**
*   **Deciding how a screen shows** climbs that are gone or not placed. The API marks both.

## Technical Plan (Architecture)

```text
       OSM import            OpenBeta import
            |                       |
            +-----------+-----------+
                        v
              +--------------------+
              | match and link     |     as in Phase 1b
              +--------------------+
                        |
                        v
              +--------------------+
              | beta-core: tree    |     which area contains what?
              +--------------------+     (pure function, no database)
                        |
                        v
     objects, source_link, tree_link     tables
                        |
  - - - - - - - - - - - | - - - - - - - - - - - - - - - - - - - -
                        v
              +--------------------+
              | beta-db: load      |     tree links, and complete
              +--------------------+     `Route`s and `Area`s
                        |
                        v
              +--------------------+
              | beta-server        |     HTTP and JSON
              +--------------------+
```

### The crates

| Crate | What it is | What changes |
|---|---|---|
| `beta-core` | The domain logic. The server uses it, and it is compiled to WebAssembly (WASM) for the app. | The rules for the tree, for a climb from its stored links, and for lists |
| `beta-db` (new) | Turns rows into the types of `beta-core` | Loads single climbs and areas, and reads the tree |
| `beta-ingest` | The imports, and the migrations of the database | Stores the tree. Its conversion of rows moves to `beta-db`. |
| `beta-server` | The server. A stub until now. | HTTP, the JSON format and the attribution |

This answers the question of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path) in which crate a `Route` is loaded. The region packs of step 11 need the same loading. **Changed on 2026-12-31:** `beta-db` keeps the queries, and the code that puts the objects together is in [`beta-pack`](phase-2a-region-packs.md#one-version-of-each-rule), as is the JSON format.

### How the tree is made

The rules work on merged areas and climbs, so a matched pair counts as one.

**Rule 1: collect.** An area or climb can be in each of these areas:

| Order | Source of the link | Example |
|---|---|---|
| 1 | OpenBeta: the parent of its OpenBeta object | "Jac Mac" is in "Military Wall" |
| 2 | The matching: an OSM area is [inside an OpenBeta crag](phase-1b-openbeta-import.md#which-areas-are-the-same) | "Right Side" is in "Chica Bonita Wall" |
| 3 | OSM: the [areas that contain](phase-1a-osm-import.md#which-area-contains-a-climb) one of its objects | "Good Gravy" is in "Right Side" |

**Rule 2: leave out loops.** The links between areas are added in this order. A link that would put an area below itself is left out and reported. Inside one source, links are sorted by child and then by parent, so the result does not depend on the order of the input.

**Rule 3: keep only the most exact places.** If one of the areas is above another one of them, it is removed. "Good Gravy" is in "Chica Bonita Wall" and in "Right Side", which is inside it, so only "Right Side" stays. Two areas that are not above each other both stay.

**Rule 4: list the rest.** An area or climb with no area left goes directly below the region area, and is marked as **not placed**. There are two exceptions:

*   The region area and those above it are never marked. The country has no area above it.
*   If the link would close a loop, for example for an OSM area around the region area, the area has no area above it. It is still marked as not placed.

Areas go through this rule before rule 3. So an area or climb that is directly in the region area, and also in an area that is not placed, stays only in the second one.

The import does not guess the nearest crag, for the [reason of Phase 1a](phase-1a-osm-import.md#which-area-contains-a-climb).

**The order along the wall:** a tree link keeps it if its area is the climb's OpenBeta crag, or is inside that crag. So the climbs of "Right Side" have the order that they have in "Chica Bonita Wall".

### The tree in Red River Gorge

Measured with a throwaway program that follows these rules, on the real data of 2026-12-24:

| What | Count |
|---|---|
| Areas in the tree | 304, of which 36 are not placed |
| Climbs in the tree | 3,318, of which 12 are not placed |
| Climbs that [rule 3](#how-the-tree-is-made) moved to a more exact place | 417 |
| Climbs or areas in several areas | None |
| Links left out because of a loop | None |
| Areas that contain areas and also climbs | 9 |
| Levels of areas | 6 |
| Most climbs directly in one area | 61 |

The 9 areas are 8 crags, such as "Chocolate Factory" with 11 areas and 4 climbs, and the region area, because of the climbs that are not placed.

### The table `tree_link`

```text
tree_link   child, parent?, wall_order?, is_placed
```

A `?` marks a column that can be empty. The [SQL](#the-sql) has the types and keys.

*   **`child` and `parent`** are IDs that count, and never another name. `parent` is empty for an area with nothing above it, such as USA.
*   **`wall_order`** is the order along the wall.
*   **`is_placed`** is false only by [rule 4](#how-the-tree-is-made).
*   **Every import replaces the whole table.** So the tree depends only on the current data, as the matches do. **Changed on 2026-12-26:** with a second region, an import replaces only the links of its own region and those of the areas above it ([Phase 1f](phase-1f-topo-viewer.md#two-regions)).
*   **A climb or area whose objects are all gone has no tree link.** Its rows in `source_link` stay.
*   **License:** the table is calculated from both sources, so it is under the ODbL. A comment on the table says so.

After the migration the table is empty. The next import of either source fills it, if the data of OpenBeta is in the database. A saved answer is enough. Without OpenBeta data, no tree is made, and the table does not change.

### How a climb or an area is loaded

1.  **Follow the ID.** If the main object of the ID is a part of another ID, continue with that one, until there is none. If it is a part of several, take the lowest. The walk ends at an ID that was already visited.
2.  **Load the objects** that are linked to the ID. If at least one is current, leave out all that are gone. If all are gone, keep all, each with its `missing_since`.
3.  **Load the current lines** in the relations among them. They only answer whether a relation has a line that we don't know.
4.  **Build the group from the links.** A pitch is a linked line with `climbing=route` that is a member of the main relation. All other linked objects are other parts, except a [former pitch](#a-group-from-its-links). Nothing is joined again, so the server can't disagree with the import.
5.  **Read** each object into a record. The main object comes first, then the other OSM objects, and then OpenBeta.

**A pitch that was deleted** is left out in step 2, and is not a current line in step 3. So the record says that [a pitch may be missing](phase-0b-data-types-grades-topo.md#fields), and gives no longest pitch, as in the import.

**One request is one read-only transaction** with the isolation level [`REPEATABLE READ`](https://www.postgresql.org/docs/18/transaction-iso.html#XACT-REPEATABLE-READ). All its queries see the same state, also while an import runs.

### The API

| Request | Answer |
|---|---|
| `GET /v1/areas` | The areas with nothing above them. Today this is only USA. |
| `GET /v1/areas/{id}` | One area: its records, the paths from the top, and the areas and climbs directly in it |
| `GET /v1/routes/{id}` | One climb: its records, and the paths from the top |

It is REST and not GraphQL, because three kinds of request don't need a query language. The spec had [left this open](../FEATURES.md#4-architecture-overview).

**Rules for all answers:**

*   The answer to an ID that is another name has the `id` that counts. The app can compare the two.
*   A path goes from an area with nothing above it down to the direct parent. Each area in it says if it is placed. If there are several paths, at most 10 are sent.
*   An ID without a tree link has no path, whatever the reason. Most often, all its objects are gone. Then each record has `missing_since`.
*   A value that can't be read has its text and says so. A value that the source does not have is `null`, and never 0.
*   All text comes from sources that anyone can edit. It is plain text, and a client must not show it as HTML.

**Rules for lists.** They are in `beta-core`, because offline lists need them too:

*   **Name, type and position of an area** come from the first record that has one. The records are in the order of the loading, so this is the value of OSM if OSM has one.
*   **Other names** are all other names in all records, such as "Jac Mac (closed)".
*   **Grades** are those of the whole climb, and not of its pitches. The same text in the same system appears once, with all its sources.
*   **Order:** placed before not placed, then by the order along the wall, then by name without regard to case, then by ID. Entries without an order or without a name come last.

The [JSON format](#the-json-format) has examples.

### Attribution

Every successful answer starts with the license of the whole answer (ODbL 1.0) and the attribution for both sources. They are always the same, also for a climb that only OpenBeta has, because its place in the tree is calculated with OSM data. Each record also has its own source, license, link and time of the last sync, as the [spec](../FEATURES.md#23-data-strategy) requires.

### Errors

| Case | Status |
|---|---|
| The ID does not exist, is not a UUID, or has no objects | 404 |
| The ID of an area in a request for a climb, or the reverse | 404 |
| An unknown address | 404 |
| Another method than `GET` or `HEAD` | 405 |
| The database does not answer, or a query takes longer than 5 s | 503. Trying again can help. |
| Any other fault | 500 |

An error is `{"error": "…"}` with a [fixed text](#the-server). The reason of a 500 or 503 is in the log of the server, and not in the answer.

### Starting the server

The server stops with a message if it can't connect, or if the table `tree_link` does not exist. If the table is empty, it says which command to run, and starts. It never applies migrations. Only the imports do.

### What we have already tried

On 2026-12-24:

| What | Result |
|---|---|
| The rules for the tree, on the real data | [The counts above](#the-tree-in-red-river-gorge) |
| Building each group from its stored links, compared with the full join | The same for all 1,776 groups of the region, and for 56 groups of the test data. Only 3 groups have separate pitches, all in the test data. |
| Creating a table like [`tree_link`](#the-sql), and filling it with the OpenBeta part of the tree (2,902 rows) | Works |
| Following all 4,678 IDs to their end in one query | 1,056 are another name, each with one step |
| Turning the text of `source_link.source` into columns in SQL | Fails: PostgreSQL tried to read a UUID as a number. The text is therefore read in Rust. |
| Opening `https://openbeta.io/area/<uuid>` and `https://openbeta.io/climb/<uuid>` | Each opens the page of that area or climb |

**Tried on 2026-12-25 with the finished server:** [Axum](https://docs.rs/axum/0.8.9/axum/), the read-only connections, and the time of whole requests. All counts are those of [the tree above](#the-tree-in-red-river-gorge), and each of the 4,678 IDs has an answer. The [measurements](../research/osm-openbeta-data-coverage.md#the-server) are with the other data. A request that has to open a new connection to the database can miss the goal of 200 ms, which the author accepted.

### How it is tested

| Kind | What it checks |
|---|---|
| Tree and links (no database) | Real areas and climbs for each rule, and made-up ones for loops and several areas |
| Storing and loading (with a database) | The tree after each order of imports, and each rule of [the loading](#how-a-climb-or-an-area-is-loaded) |
| Requests (with a database) | Each request and each [error](#errors), without a network port |
| The whole region | By hand, with the counts above |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A source moves an area to a wrong place, and its climbs seem to be gone | Only if nothing is above it afterwards: the report counts what is not placed. A move into another area is not detected. | Accepted. Its climbs stay in the tree and are found by their ID. |
| A changed rule has no effect, because the old tree is still stored | Not detected | Accepted. After a changed rule, import again. The server shows the result of the last import. |
| A climb is listed twice | The report lists climbs and areas in several areas | Intended if two areas are equally exact. It would also happen to an OSM area whose climbs match in [several OpenBeta crags](phase-1b-openbeta-import.md#which-areas-are-the-same). None today. |
| A value that only a deleted object had disappears, such as a first ascent | Not detected | Accepted by the author. It stays in the database. |
| Text from a source contains something harmful | Not detected | Anyone can edit the sources. The answer is JSON and never HTML, and [clients must treat all text as plain](#the-api). |
| The JSON format changes after the app uses it | The tests compare whole answers | The path has a version (`/v1`). Until the first release, the app and the server can change together. |
| The server is opened to the network by mistake | It prints its address at the start | It listens on `127.0.0.1` unless `BETA_LISTEN` says otherwise. It has only public data, and its connections are read-only. |
| Development needs too much memory | Will be measured in [work step 5](#order-of-work) | The server loads only what a request needs, with at most 5 connections |

## Alternatives Considered

### Alternative A: One tree for each source

*   **Pros**: Nothing is interpreted. The API says which areas match.
*   **Cons**: The app must combine the trees, which is domain logic, and must do so offline too.
*   **Reason for Rejection**: A climb belongs in one place on the screen, and the rule for that belongs in `beta-core`.

### Alternative B: The server makes the tree

*   **Pros**: No table. A changed rule has an effect at once.
*   **Cons**: If it does this at its start, it must notice each import, and its memory grows with each region. If it does this for each request, it must run the matching rules on a part of the data.
*   **Reason for Rejection**: The imports already have both sources loaded and matched, so they can store the result once.

### Alternative C: The API sends the untouched source data

*   **Pros**: The app reads it with `beta-core` as WASM, so a better parser also helps climbs that are already on the phone. No tag is left out.
*   **Cons**: Step 8 must first bring whole records through WASM. No other client can use the answers.
*   **Reason for Rejection**: Online, the next request has the better values in any case. Step 11 can still choose this for downloads, because these stay on the phone. It [did](phase-2a-region-packs.md#alternative-a-a-pack-has-the-finished-answers-of-the-server).

### Alternative D: The server uses `beta-ingest` as a library

*   **Pros**: No new crate.
*   **Cons**: The server contains the download code and its HTTP client, and the loading for the server is in a crate for imports.
*   **Reason for Rejection**: The region packs need the loading too, and neither needs the imports.

### Alternative E: Join the objects again when loading

*   **Pros**: Uses `osm_join::join` as it is.
*   **Cons**: The server decides again what the import has decided. After a changed rule, or if all objects are gone, the results can differ, and records disappear without an error.
*   **Reason for Rejection**: The links already have the answer. An earlier version of this design had it.

### Alternative F: Store finished answers as JSON

*   **Pros**: A request needs no loading and no reading of values.
*   **Cons**: A better parser needs a new import.
*   **Reason for Rejection**: It is the [reason of Phase 1a](phase-1a-osm-import.md#store-what-osm-says-not-what-we-read-from-it) against storing records.

### Alternative G: Hide what is not placed

*   **Pros**: Red River Gorge lists 8 areas and not 44.
*   **Cons**: 36 areas, their climbs and 12 more climbs can only be found by their ID.
*   **Reason for Rejection**: A climb that nobody can find is worse than a long list.

### Alternative H: A redirect for an ID that is another name

*   **Pros**: HTTP has this built in.
*   **Cons**: One more request, often over a weak mobile connection. The app must learn the new ID in any case.
*   **Reason for Rejection**: The `id` in the answer is enough.

## Detailed Implementation Plan

### Order of work

1.  **Rules in `beta-core`** (files 1 to 7). `check:rust` and `coverage:rust` pass.
2.  **The imports store the tree** (files 8 to 16). `check:rust` and `test:db` pass, with the [cases for storing](#test-cases).
3.  **Loading climbs and areas** (files 17 to 23). `test:db` passes, with the [cases for loading](#test-cases).
4.  **The server** (files 24 to 31). All [test cases](#test-cases) pass.
5.  **Real run and documentation:** import both saved answers, go through the [Verification Plan](#verification-plan), measure, and write it down (files 32 to 40).

Commit after each step. All commands run from `app/`. `Cargo.lock` changes in steps 3 and 4 and belongs to their commits, because every command uses `--locked`.

### Target Files to Create/Modify

#### Step 1: Rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/tree.rs`, `src/lib.rs` | Create, modify | [The types and `build`](#the-tree) |
| 2 | `crates/beta-core/src/osm_join.rs` | Modify | [`group_from_links`](#a-group-from-its-links) |
| 3 | `crates/beta-core/src/source.rs` | Modify | `Source` and `OpenBetaKind` also derive `PartialOrd`, `Ord` and `Hash`. [`Source::parse`](#a-group-from-its-links), with unit tests. |
| 4 | `crates/beta-core/src/route.rs`, `src/area.rs` | Modify | [The rules for lists](#lists), with unit tests. The comment on `Route` says that only lists choose a name. |
| 5 | `crates/beta-core/tests/tree.rs`, `tests/osm_join.rs` | Create, modify | The [cases for the tree and for links](#test-cases) |
| 6 | `crates/beta-core/tests/common/mod.rs`, `tests/source_match.rs` | Modify | The helpers `object`, `crag`, `climb` and `point` move to the shared module |
| 7 | `.claude/rules/data-licensing.md` | Modify | Adds `tree.rs` and `crates/beta-db/**` to the paths |

`coverage:rust` includes `tree.rs`, because its ignore pattern does not name it. That is intended.

#### Step 2: The imports store the tree

| # | File | Action | What |
|---|---|---|---|
| 8 | `crates/beta-ingest/migrations/0004_tree.sql` | Create | [The SQL](#the-sql) |
| 9 | `crates/beta-ingest/src/tree_store.rs`, `src/lib.rs` | Create, modify | [Stores the tree](#storing-the-tree) |
| 10 | `crates/beta-ingest/src/link.rs` | Modify | Calls `tree_store::store` after the part links are written, and puts its report into `MatchReport` |
| 11 | `crates/beta-ingest/src/report.rs` | Modify | [`TreeReport`](#the-report) |
| 12 | `crates/beta-ingest/tests/common/mod.rs` | Modify | `tree_link` in `TABLES`, and a function that reads the tree with the main objects in place of the IDs |
| 13 | `crates/beta-ingest/tests/import.rs`, `tests/link.rs`, `tests/openbeta.rs` | Modify | `tree_link` in each of the three `TRUNCATE` statements. Without it, PostgreSQL refuses them. |
| 14 | `crates/beta-ingest/tests/tree.rs` | Create | The [cases for storing](#test-cases) |
| 15 | `crates/beta-ingest/src/lib.rs`, `src/main.rs` | Modify | `pub static MIGRATOR: Migrator = sqlx::migrate!();`, used by `main.rs` and by the tests of the server |
| 16 | `README.md` | Modify | One new import is needed after this update |

#### Step 3: Loading climbs and areas

| # | File | Action | What |
|---|---|---|---|
| 17 | `crates/beta-db/Cargo.toml`, `src/lib.rs`, `Cargo.lock` | Create, modify | The crate, with `Error` |
| 18 | `crates/beta-db/src/object.rs` | Create | From `beta-ingest`: `read_id`, `kind_text` and `source` (`store.rs`), and the change of rows into `OsmElement` and `OpenBetaObject` (`link.rs`). The queries for a whole region stay in `link.rs`. |
| 19 | `crates/beta-ingest/Cargo.toml`, `src/store.rs`, `src/link.rs` | Modify | Use file 18 |
| 20 | `crates/beta-db/src/load.rs` | Create | [`resolve`, `routes` and `areas`](#loading) |
| 21 | `crates/beta-db/src/tree.rs` | Create | [`children` and `above`](#reading-the-tree) |
| 22 | `crates/beta-ingest/tests/load.rs` | Create | The [cases for loading](#test-cases). They are here because they need an import. |
| 23 | `.claude/agents/licensing-reviewer.md` | Modify | Also use it after changes to `beta-db` |

#### Step 4: The server

| # | File | Action | What |
|---|---|---|---|
| 24 | `crates/beta-server/Cargo.toml`, `Cargo.lock` | Modify | [The dependencies](#dependencies). The description no longer says "stub". |
| 25 | `crates/beta-server/src/main.rs` | Modify | Reads the settings, calls `pool` and `check`, and starts |
| 26 | `crates/beta-server/src/lib.rs` | Create | [`pool`, `check` and `router`](#the-server) |
| 27 | `crates/beta-server/src/error.rs` | Create | The [errors](#errors) and their texts |
| 28 | `crates/beta-server/src/json.rs` | Create | [The JSON format](#the-json-format), made from the types of `beta-core` |
| 29 | `crates/beta-server/src/credit.rs` | Create | The license, the attribution, and the link to the page of a source |
| 30 | `crates/beta-server/tests/api.rs` | Create | The [cases for requests](#test-cases) |
| 31 | `app/package.json` | Modify | [The commands](#the-commands) |

`ci.yml` does not change, because its `database` job calls `npm run test:db`.

#### Step 5: Real run and documentation

| # | File | Action | What |
|---|---|---|---|
| 32 | `README.md` | Modify | The command `server`, also in the list of what needs Docker, the three requests, and that `coverage:rust` covers the tree rules |
| 33 | `CLAUDE.md` | Modify | The status, the command, `test:db`, `coverage:rust`, and `beta-db` in the folder structure. `beta-server` is no longer a stub. |
| 34 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | §4: REST, the crate `beta-db`, and the server is no longer a stub. §5: the table `tree_link`, the rule for the tree, and the rule for values of deleted objects. |
| 35 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | A link to this design. Photos move from step 7 to step 10. The [notes for later steps](#notes-for-later-steps). |
| 36 | [`docs/designs/phase-1a-osm-import.md`](phase-1a-osm-import.md), [`phase-1b-openbeta-import.md`](phase-1b-openbeta-import.md) | Modify | The links between areas and climbs are now stored in `tree_link` |
| 37 | [`docs/designs/phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md) | Modify | "No method picks a winner" has an exception for lists |
| 38 | [`docs/research/osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The counts of the tree, that the region has no photos and no hazard tags, and the measured times and memory |
| 39 | [`docs/research/import-storage-and-sync-notes.md`](../research/import-storage-and-sync-notes.md) | Modify | The point about loops in the parents (step 7) is decided |
| 40 | `.claude/rules/rust-core.md` | Modify | Names `beta-db` next to the other native crates |

### Component details

All new types derive at least `Clone`, `Debug` and `PartialEq`.

#### The tree

```rust
/// What the tree is made from. None of the objects is gone.
pub struct Input<'a> {
    pub groups: &'a [Group],
    pub matches: &'a Matches,
    /// OpenBeta areas of the region, and those above it.
    pub areas: &'a [OpenBetaObject],
    pub climbs: &'a [OpenBetaObject],
    /// The UUID of the region area.
    pub region_area: &'a str,
}

pub struct Tree {
    /// Sorted by child, and then by parent.
    pub links: Vec<TreeLink>,
    /// Child and parent of each link that rule 2 or rule 4 left out.
    pub loops: Vec<(Source, Source)>,
}

/// `child` and `parent` are main objects: that of the OSM group if there is one,
/// and otherwise the OpenBeta object.
pub struct TreeLink {
    pub what: What,
    pub child: Source,
    pub parent: Option<Source>,
    pub wall_order: Option<u32>,
    pub is_placed: bool,
}

pub fn build(input: &Input) -> Tree
```

*   `build` follows [the four rules](#how-the-tree-is-made). Every merged area and climb gets at least one link.
*   The order of the links in rule 2 is that of `Source`: OSM objects by type and number, OpenBeta objects by UUID.
*   A parent that is not among the objects is ignored, for example one that is gone.
*   The order along the wall is read with `openbeta::read_climb`, which knows [the values for "not set"](phase-1b-openbeta-import.md#the-order-along-the-wall).
*   Every walk up the tree ends, also in a loop.

#### A group from its links

```rust
// osm_join.rs
/// The group of an ID, as `join` made it. `linked` are the other OSM objects of the
/// ID. `elements` has all of them, and the current lines of their relations.
pub fn group_from_links(
    what: What,
    main: OsmId,
    linked: &BTreeSet<OsmId>,
    elements: &BTreeMap<OsmId, OsmElement>,
) -> Group

// source.rs
/// Reads the text form. `None` for any other text.
pub fn parse(text: &str) -> Option<Source>
```

*   Pitches are found with the existing `is_pitch`, and are in the order of the relation. The other parts are relations, ways and nodes, and then by number. `areas` is empty.
*   `objects` then works as in the import. A line of the relation that is not in `elements` counts as unread. So does a line with `climbing=route` that is not linked, for example if the climb is gone and the line is now only a pitch of another one.
*   A **former pitch** is left out: a linked line with `climbing=route` in a climb with a relation, if it is not one of the pitches. It stays linked if a mapper deletes the pitch first and the climb later. Read on its own, it would give [its length as the length of the whole climb](phase-1a-osm-import.md#store-what-osm-says-not-what-we-read-from-it).
*   The reason of a part that is not a pitch is not stored, and `objects` does not use it. `Why` gets the value `Linked` for these.

#### Lists

```rust
impl Route { // `name` and `other_names` also for `Area`
    /// The main name of the first record that has one.
    pub fn name(&self) -> Option<&str>
    /// Every main or other name in any record, except the one that `name` returns.
    /// Each text once.
    pub fn other_names(&self) -> Vec<&str>
    /// Grades of the whole route. The same text in the same system appears once.
    pub fn distinct_grades(&self) -> Vec<(Vec<&Source>, &Grade)>
    /// The styles of all records together.
    pub fn styles(&self) -> BTreeSet<&Style>
}

impl Area {
    /// Those of the first record that has one.
    pub fn kind(&self) -> Option<AreaKind>
    pub fn place(&self) -> Option<&Place>
}
```

A placeholder such as "Unknown" stays a name here. Whether a screen shows it is a [question for step 8](phase-0b-data-types-grades-topo.md#open-questions).

#### The SQL

`0004_tree.sql`:

```sql
CREATE TABLE tree_link (
    child      uuid NOT NULL REFERENCES climbing_id,
    -- Empty for an area with nothing above it.
    parent     uuid REFERENCES climbing_id,
    -- The order along the wall. Any number that OpenBeta can have.
    wall_order bigint,
    is_placed  boolean NOT NULL,
    UNIQUE NULLS NOT DISTINCT (child, parent)
);
CREATE INDEX tree_link_parent ON tree_link (parent);
-- To load all objects of an ID.
CREATE INDEX source_link_id ON source_link (id);

COMMENT ON TABLE tree_link IS
    'Calculated from OpenBeta and © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
```

Following an ID to the end:

```sql
WITH RECURSIVE follow (id, seen) AS (
    SELECT id, ARRAY[id] FROM climbing_id WHERE id = $1 AND what = $2
    UNION ALL
    SELECT p.id, f.seen || p.id FROM follow f
    JOIN source_link m ON m.id = f.id AND m.is_main
    CROSS JOIN LATERAL (
        SELECT id FROM source_link
        WHERE source = m.source AND NOT is_main ORDER BY id LIMIT 1
    ) p
    WHERE NOT p.id = ANY (f.seen)
)
SELECT id FROM follow ORDER BY cardinality(seen) DESC LIMIT 1
```

All tree links above an ID. `UNION` without `ALL` also ends a loop:

```sql
WITH RECURSIVE above (child, parent, is_placed) AS (
    SELECT child, parent, is_placed FROM tree_link WHERE child = $1
    UNION
    SELECT l.child, l.parent, l.is_placed
    FROM above JOIN tree_link l ON l.child = above.parent
)
SELECT child, parent, is_placed FROM above
```

#### Storing the tree

```rust
// tree_store.rs
pub async fn store(
    tx: &mut Tx<'_>,
    region: &Region,
    data: &Data,        // of link.rs, visible inside the crate
    matches: &Matches,
) -> Result<TreeReport, Error>
```

It runs in the transaction of the import, after the IDs and part links are written.

1.  Load the areas above the region: all entries of `Region::openbeta_path` except the last one, which is the region area.
2.  Call `tree::build`.
3.  Look up the ID of each child and parent: the ID that has it as its main object. A missing ID is an error, because every group and every OpenBeta object has one by then.
4.  Delete all rows of `tree_link`, and insert the new ones.

`link` still returns `None` early if the region has no OpenBeta data. Then no tree is made.

#### The report

```rust
/// A field of `MatchReport`, so both imports print it after the matching.
#[derive(Default)]
pub struct TreeReport {
    pub areas: usize,
    pub climbs: usize,
    pub areas_not_placed: usize,
    pub climbs_not_placed: usize,
    /// Climbs and areas in several areas: the text form of the source, and the name.
    pub in_several_areas: Vec<(String, Option<String>)>,
    /// Links left out because of a loop: child and parent, as above.
    pub loops: Vec<[(String, Option<String>); 2]>,
}
```

All names go through `escape`, as in the other reports.

#### Loading

```rust
/// A climb or an area. `missing_since` is empty if at least one object is current.
/// Otherwise it has the time for every object. UTC, as in `SourceInfo::synced_at`.
pub struct Loaded<T> {
    pub item: T,
    pub missing_since: BTreeMap<Source, String>,
}

/// The ID that counts, or `None` if there is no such climb or area.
pub async fn resolve(db: &mut PgConnection, id: Uuid, what: What) -> Result<Option<Uuid>, Error>
/// In the order of `ids`. IDs without objects are left out.
pub async fn routes(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Route>>, Error>
pub async fn areas(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Area>>, Error>
```

*   `routes` and `areas` must use the same number of queries for one ID as for a hundred: the links, the OSM objects, the members, the current lines in relations, and the OpenBeta objects.
*   The text of `source_link.source` is read with `Source::parse`. An unknown text is an error, because only the imports write it.
*   If the main object is gone and another one is current, the first current one takes its place, in the order of [step 5 of the loading](#how-a-climb-or-an-area-is-loaded). The imports don't create this state.
*   An object whose tag no longer fits the ID, such as an area in the ID of a climb, gives no record.
*   Times are formatted by the database, as the OpenBeta import does.
*   **"Current" has one difference to the import.** An object that OSM sent without a position is not gone, but the import skips it. It gets an answer without a path.

#### Reading the tree

```rust
pub struct Child { pub id: Uuid, pub what: What, pub wall_order: Option<i64>, pub is_placed: bool }
/// An area in a path. `is_placed` is that of its link to the area before it.
pub struct Step { pub id: Uuid, pub is_placed: bool }
pub struct Above {
    /// `None` without a tree link.
    pub is_placed: Option<bool>,
    /// From the top down to the direct parent.
    pub paths: Vec<Vec<Step>>,
}

/// The areas and climbs directly in an area, or those with nothing above them.
pub async fn children(db: &mut PgConnection, parent: Option<Uuid>) -> Result<Vec<Child>, Error>
pub async fn above(db: &mut PgConnection, id: Uuid) -> Result<Above, Error>
```

`above` loads the links with [one query](#the-sql) and walks them in Rust, always to the lowest parent ID first. It stops after 10 paths. A path never contains an area twice.

#### The server

```rust
/// Connections that can only read. Connects with the first request.
pub fn pool(options: PgConnectOptions) -> PgPool
/// Fails if the database does not answer or has no table `tree_link`.
/// Returns false if the table is empty.
pub async fn check(pool: &PgPool) -> Result<bool, Error>
pub fn router(pool: PgPool) -> Router
```

*   `pool` sets `default_transaction_read_only = on` and `statement_timeout = '5s'` with `PgConnectOptions::options`. It has at most 5 connections, and a request waits at most 5 s for one.
*   A request begins its transaction with `Pool::begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")`.
*   **503:** no connection, a closed pool, a lost connection, or the SQL state `57014` (a query was cancelled). Every other error of the database is a 500.
*   The texts of the errors are "not found", "method not allowed", "the database is not available" and "internal error". Axum's own answers for 404 and 405 are replaced by these.

#### The JSON format

**Changed on 2026-12-25:** Phase 1d added hazards, counts, the start area and warnings, and replaced the `grades` of a climb in a list by one `grade`. Its design lists [the changes](phase-1d-area-and-climb-screens.md#changes-to-the-json-format). [`fixtures/api/`](../../fixtures/README.md#api) has whole answers in the current format.

`GET /v1/areas/{id}`, shortened. The IDs and the time are examples, and the path leaves out the areas between Kentucky and this one:

```json
{
  "license": { "name": "ODbL-1.0", "url": "https://opendatacommons.org/licenses/odbl/1-0/" },
  "attribution": [
    { "text": "© OpenStreetMap contributors", "url": "https://www.openstreetmap.org/copyright" },
    { "text": "OpenBeta", "url": "https://openbeta.io/" }
  ],
  "area": {
    "id": "<uuid 1>",
    "name": "Right Side",
    "other_names": [],
    "is_placed": true,
    "paths": [[
      { "id": "<uuid 2>", "name": "USA", "is_placed": true },
      { "id": "<uuid 3>", "name": "Kentucky", "is_placed": true }
    ]],
    "records": [{
      "source": "osm/relation/21785769",
      "source_url": "https://www.openstreetmap.org/relation/21785769",
      "license": "ODbL-1.0",
      "version": "2",
      "synced_at": "2026-12-24T07:44:21Z",
      "missing_since": null,
      "names": { "main": "Right Side", "others": [], "has_no_name": false },
      "kind": "crag",
      "place": { "latitude": 37.8, "longitude": -83.6, "what": "centre" },
      "description": null
    }],
    "areas": [],
    "routes": [{
      "id": "<uuid 4>",
      "name": "Good Gravy",
      "other_names": [],
      "grades": [{
        "system": "yds", "text": "5.10b", "is_readable": true, "uncertain": false,
        "sources": ["osm/node/7193205487", "openbeta/climb/4056e3e4-…"]
      }],
      "styles": ["sport"],
      "wall_order": 38,
      "is_placed": true
    }]
  }
}
```

An entry of `areas` has `id`, `name`, `other_names`, `kind`, `place` and `is_placed`. `GET /v1/areas` has such a list in place of `area`.

`GET /v1/routes/{id}` has `route` in place of `area`, with `id`, `name`, `other_names`, `is_placed`, `paths` and `records`. This is the OpenBeta record of "Good Gravy", shortened:

```json
{
  "source": "openbeta/climb/4056e3e4-…",
  "source_url": "https://openbeta.io/climb/4056e3e4-…",
  "license": "CC0-1.0",
  "version": null,
  "names": { "main": "Good Gravy", "others": [], "has_no_name": false },
  "grades": [{ "system": "yds", "text": "5.10b", "is_readable": true, "uncertain": false }],
  "length": null,
  "place": { "latitude": 37.8, "longitude": -83.6, "what": "its_area" }
}
```

A record of a climb has the first seven fields of the area record (`source` to `names`), and these:

| Field | Format |
|---|---|
| `grades` | `system`, `text`, `is_readable`, `uncertain` |
| `styles` | A list of texts |
| `length` | `text`, `metres`, `unit_stated`, `covers` |
| `bolts`, `pitch_count` | `text`, `kind`, `value` |
| `pitches` | A list of `number`, `grades`, `length`, `source`, `source_url`, `version`, `synced_at` and `missing_since` |
| `pitches_may_be_missing` | `true` or `false` |
| `longest_pitch` | Metres |
| `anchor` | `tags`, `kind`, `bolt_count` (as `bolts`), `unstable` |
| `first_ascent`, `safety`, `description` | Text. Since Phase 1d, [`safety` also says if it is dangerous](phase-1d-area-and-climb-screens.md#changes-to-the-json-format). |
| `place` | `latitude`, `longitude`, `what` |

**All fixed texts:**

| Field | Values |
|---|---|
| `kind` of an area | `area`, `crag`, `boulder` |
| `system` | `yds`, `hueco`, `french`, `font`, `uiaa`. For any other system, its own name. |
| `styles` | `sport`, `trad`, `boulder`, `top_rope`, `alpine`, `ice`, `mixed`, `aid`, `deep_water`, `snow`. For any other style, its own text. |
| `kind` of a count | `number`, `some`, `unreadable`. `value` is only set for `number`. |
| `covers` | `whole_route`, `not_stated` |
| `kind` of an anchor | `bolted`, `sling`, `tree`, `trad_gear`, `missing`, `other`. For `other`, the text is in `tags`. So a source that writes "missing" as free text is not confused with a warning. |
| `what` of a place | `start`, `top`, `centre`, `its_area` |

*   **Every field is always sent.** `null` means that the source says nothing. A value that can't be read is an object with its `text`, and `metres` or `value` is `null`. `is_readable` is `Grade::rows().is_some()`.
*   **`paths` and `is_placed`:** USA has `[]` and `true`. An ID without a tree link has `[]` and `null`.
*   **`source` of a pitch** and the four fields after it are `null` if the pitch has no object of its own. The license is that of the record. **Corrected on 2026-12-25:** the pitch has its own times, because it can be older than the climb. This happens if it was gone in an earlier import, or if OSM sent it without a position.
*   The Rust types of this format are in `beta-server` and not in `beta-core`, so that the `.wasm` file does not get a JSON library.
*   Topo lines are not sent. No climb in the region has one, and a client could not credit the photo. **Changed on 2026-12-26:** climbs and areas have the field `photos`, with the lines and the credit of each photo ([Phase 1f](phase-1f-topo-viewer.md#the-json-format)).

#### Dependencies

| Crate | For | Notes |
|---|---|---|
| `axum` 0.8 | `beta-server` | Without default features, and with `http1`, `json` and `tokio` |
| `sqlx`, `tokio`, `serde`, `serde_json` | `beta-server`, `beta-db` | The versions of `beta-ingest`. `beta-db` needs only `sqlx`. Both use the feature `uuid` of `sqlx`, and the server `net` of `tokio`. |
| `uuid` 1 | `beta-server`, `beta-db` | IDs as a type. In `beta-ingest` they stay texts. |
| `tower` 0.5, `beta-ingest` | Tests of `beta-server` | `tower` calls the router without a port. `beta-ingest` imports the test data. |

#### The commands

```json
"server": "node scripts/db.mjs run cargo run -p beta-server --locked",
"test:db": "node scripts/db.mjs run cargo test -p beta-ingest -p beta-server --locked -- --ignored --test-threads=2"
```

| Setting | Meaning |
|---|---|
| `DATABASE_URL` | Set by `scripts/db.mjs`, as for the imports |
| `BETA_LISTEN` | The address. `127.0.0.1:3000` if it is not set. |

Ctrl+C ends the server.

### Test cases

**The tree** (step 1, `crates/beta-core/tests/tree.rs`), with the [real objects of Phase 1b](phase-1b-openbeta-import.md#test-data) unless it says "made up":

| Case | Expected |
|---|---|
| Good Gravy, in Right Side (OSM) and Chica Bonita Wall (OpenBeta) | Only in Right Side, and Right Side is in Chica Bonita Wall. It has the order from OpenBeta. |
| Undertow Wall and "(5) Undertow Wall" | One area, with the OSM relation as `child` |
| Jac Mac | In Military Wall, with the OSM node as `child` |
| Main Wall (relation 21778130), without a link to OpenBeta | Below the region area, and not placed |
| USA, Kentucky and the region area | Placed. USA has no parent. |
| Made up: a climb without any area | Below the region area, and not placed |
| Made up: OSM has A in B, and OpenBeta has B in A | B is in A. The other link is in `loops`. |
| Made up: three OSM areas in a loop | One link is left out, and all three are in the tree |
| Made up: two OpenBeta areas in a loop, apart from the region area | One link is left out. The area without a parent is below the region area, and not placed. |
| Made up: an OSM area around the region area | It has no parent and is not placed. The link of rule 4 is in `loops`. |
| Made up: a climb in two OSM areas that are not above each other | Two links. Only the one inside the OpenBeta crag has the order. |
| Made up: an area in its parent and in the parent of that one | Only in the parent |
| Made up: an area and a climb in the region area, and also in an OSM area that is not placed | Only in the OSM area |
| Made up: an area whose parent is not among the objects | Below the region area, and not placed |
| The same input in another order | The same result |

**A group from its links** (step 1, `crates/beta-core/tests/osm_join.rs`):

| Case | Expected |
|---|---|
| Every group of every file in `fixtures/osm/` | `objects` gives the same as for the group that `join` made |
| Made up: a relation with a pitch that is not in `elements` | `has_unread_lines` is true, and the pitch is not in `members` |
| Made up: a relation with a current line that is not linked | Not a pitch. `has_unread_lines` is true if the line has `climbing=route`, and otherwise false. |
| Made up: a linked line that the relation no longer has; a relation that is gone, and a pitch that took its ID | The former pitches are not in the group |

**Names, grades and sources** (step 1, in `route.rs`, `area.rs` and `source.rs`):

| Case | Expected |
|---|---|
| "Jac Mac" and "Jac Mac (closed)" | The first is the name, and the second is in `other_names` |
| The first record has no name; no type; no position | The value of the second one |
| 5.10a in both sources; 5.12d and 5.10c | One grade with two sources; two grades |
| The same text in two systems | Two grades |
| `Source::parse` with each text form, `osm/node/x`, `osm/node/`, `other/1` and an empty text | The same source again; `None` for the others |

**Storing** (step 2, `crates/beta-ingest/tests/tree.rs`). As in Phase 1a, each test has its own database.

| Case | Expected |
|---|---|
| Import the same answer twice | The same rows |
| OSM first, and in another database OpenBeta first | The same tree, compared by the main objects |
| Only OSM; then OpenBeta | An empty table, and no word about a tree in the report; then the full tree |
| Only OpenBeta | A tree of this source alone |
| A climb is gone, and returns | No tree link, and then the same one again |
| A match is lost, because the OSM climb is renamed | Two climbs, each with its own tree link |
| An import that a check stops | The tree is unchanged |
| The comment on the table | Names the license |

**Loading** (step 3, `crates/beta-ingest/tests/load.rs`):

| Case | Expected |
|---|---|
| All climbs and areas of `import.json` and `openbeta.json`, among them a relation with two pitches | The same records as from the join of the whole region and from `read_climb` and `read_area`, except the parents |
| An ID that is another name; one with two steps; two IDs that lead to each other (both made up in the table) | The ID that counts; the last one; it ends with one of the two |
| A pitch loses its climbing tag, and stays in the relation | The pitch is not in the record, `pitches_may_be_missing` is true, and the longest pitch is unknown |
| A current OSM climb with an OpenBeta climb that is gone | Only the OSM record. The grade and the name of OpenBeta are also not in the list. |
| A climb whose objects are all gone, among them pitches | All records and pitches, with `missing_since` |
| A pitch that is gone before its climb; a pitch without a position | It has its own times |
| A pitch that is gone, and is taken out of the relation, before its climb is gone | It is not a record of the climb |
| A climb that is gone, with a pitch that is still in another climb | No pitch, and `pitches_may_be_missing` is true |
| A point becomes a top that is on no line; an object comes without a position | An answer without a path |
| An ID of an area given to `resolve` as a climb; an unknown ID | `None` |
| Two IDs in one call, and the same in the other order | The order of the call |
| `above` with 11 paths (made up in the table) | 10 paths, the same ones each time |

**Requests** (step 4, `crates/beta-server/tests/api.rs`). The tests use `#[sqlx::test(migrator = "beta_ingest::MIGRATOR")]`, and the helpers and data of `beta-ingest` with `#[path = "../../beta-ingest/tests/common/mod.rs"] mod common;`. They call `router(pool(…))` with the options of the test database, so they have the settings of the real server.

| Case | Expected |
|---|---|
| `GET /v1/areas`, then each `id` further down | Reaches every climb of the test data |
| One area and one climb | The whole JSON is compared with the expected text, with the IDs replaced |
| Every successful request | Has `license` and `attribution`, and each record has its source, link, license and time |
| A climb in an area that is not placed | The step of this area has `is_placed: false`, and the climb itself `true` |
| An ID that is another name | 200, with the ID that counts |
| Each 404 and 405 of [Errors](#errors) | The status, and the JSON with its fixed text |
| A closed pool; another transaction holds `LOCK TABLE tree_link` | 503, and no text of the database in the answer |
| A table was dropped | 500, and no text of the database in the answer |
| An unreadable grade, and a length of 0 | The text, with `is_readable: false`; `metres` is `null` |
| A name with `<script>` | Unchanged, with the content type `application/json` |
| A connection of `pool` tries to write | The database refuses |
| `check` with no table, an empty one and a full one | An error, `false`, `true` |

All tests that need a database have `#[ignore = "needs a database"]`, as in Phase 1a.

### Verification Plan

The saved answers are the newest files in `target/osm/` and `target/openbeta/`. Import them with `npm run import:osm -- red-river-gorge --file <path>`, and the same with `import:openbeta`.

| Check | Expected result |
|---|---|
| `npm run check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `lint` | Pass, without a database. The `.wasm` file is at most 1 KB larger than before step 1, because nothing new is exported. |
| `npm run test:db`, on the development computer and in CI | All cases pass, also those of the earlier phases |
| `npm run server` after the migration, and before a new import is finished | A message that names the import |
| Import the saved OSM answer into the existing database | No ID, no row of `source_link` and no match is new or changed. The import fills `tree_link`. The report has [the counts above](#the-tree-in-red-river-gorge): 304 areas and 3,318 climbs, 36 and 12 not placed, none in several areas, no loop. |
| `SELECT count(*) FROM tree_link` | 3,622 |
| Import the saved OpenBeta answer | The same tree |
| `GET /v1/areas` | Only USA |
| `GET /v1/areas/{id}` of Red River Gorge | 44 areas directly in it, of which 36 are not placed, and 12 climbs that are not placed |
| Walk from USA to "Good Gravy" by hand | Through Kentucky, Red River Gorge, the areas above Chica Bonita Wall, Chica Bonita Wall and Right Side |
| `GET /v1/routes/{id}` of "Jac Mac", by the ID of its OSM climb and by that of its OpenBeta climb | The same answer, with two records and "Jac Mac (closed)" in `other_names` |
| Time of a request for the area with 61 climbs, and for Red River Gorge, with a debug build | A goal of 200 ms. If it is missed, write it down and tell the author before going on. |
| Memory of the server after 100 requests for the area with 61 climbs | Written into file 38 |
| Request the same area repeatedly, while a copy of the saved OSM answer with one changed grade in this area is imported | Every answer is equal to the one before the import or to the one after it. Import the original again afterwards. |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If newer data was imported before work step 5, the counts can differ. The author explains every difference.

### Notes for later steps

File 35 adds these to the build plan:

| Step | Note |
|---|---|
| 8, first screen | **Before it shows a climb: read the hazard tags of OSM,** such as `climbing:hazard:long_runout`, in `beta-core`, and send them. Decide how the app reaches the server: CORS or a proxy for development, and `adb reverse` for the phone. Decide how to show what is not placed, and climbs that are gone. The API has `is_placed` and `missing_since` for this. The tree starts at the country, so decide which area the app opens first. Add the number of climbs in an area if the screen needs it. |
| 10, topo viewer | Import the photo credits from Commons, and add photos and topo lines to the API. **Red River Gorge has no photo in OSM,** so choose another area for testing, or add photos first. |
| 11, region packs | Decide whether a pack has the values that the server read, or the untouched source data. With values, a better parser only helps after a new download. Decided in [Phase 2a](phase-2a-region-packs.md): the source data. |
| 25, accounts | Before the server is open to others: TLS, limits for requests, and a database user that can only read |
| Second region | `tree_link` needs the region of each child first. Today each import replaces the whole table. Areas above several regions belong to all of them. A region without OpenBeta data has no tree. |

## Open Questions

None of these block this phase.

*   **Climbs marked as closed (step 8):** the [question of Phase 1b](phase-1b-openbeta-import.md#open-questions) is answered since 2026-12-25: the API says [`may_be_closed`](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core), and the app shows a warning.
*   **Areas that only their position tells apart (step 8):** two areas called "Right Side" and two called "Left Side" are not placed, and are next to each other in the list of Red River Gorge. Answered on 2026-12-25: each is listed with the [names of its first climbs](phase-1d-area-and-climb-screens.md#the-area-page).
*   **Photos for the test area (step 10):** the topo viewer has nothing to show in Red River Gorge. Does the test area change for that step, or does someone publish photos on Commons first?
