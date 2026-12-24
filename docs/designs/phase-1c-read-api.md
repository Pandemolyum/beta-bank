# Phase 1c: Read API

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-24
*   **Last updated:** 2026-12-24

--------------------------------------------------------------------------------

## Overview

This design adds a server that answers questions about the areas and climbs that [Phase 1a](phase-1a-osm-import.md) imported from OpenStreetMap (OSM) and [Phase 1b](phase-1b-openbeta-import.md) from OpenBeta. It covers step 7 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path), without photos.

One command starts the server on the development computer:

```sh
npm run server
```

A browser or `curl` can then walk from the country down to a single climb. The app does not use the server until step 8.

Two things are new below the server. Both imports now also store **one area tree** made from both sources, and a new crate loads complete climbs and areas from the database.

**Words in this document,** in addition to those of [Phase 1a](phase-1a-osm-import.md#overview) and [Phase 1b](phase-1b-openbeta-import.md#overview):

| Word | Meaning |
|---|---|
| Tree | Which area contains which areas and climbs, made from both sources |
| Merged area, merged climb | What one ID that is not another name stands for: an OSM climb or area with its match, or one without a match, from either source |
| Region area | The OpenBeta area that a region was imported for, such as "Red River Gorge" |
| Placed | A source, or a match, says which area contains it. Otherwise it is not placed, and hangs directly below the region area. |

"Step" with a number from 7 on is a step of the build plan.

**Decided by the author on 2026-12-24:**

*   **Photos move to step 10.** No OSM object in Red River Gorge links to a photo, and nothing imports photo credits yet.
*   **The API gives one merged tree,** and not one tree for each source.
*   **The imports store the tree.** The rule is in `beta-core`, and the server only reads the result.
*   **The API sends the values that `beta-core` read,** each with its source and original text, and not the untouched source data.

## The Problem

### What the two sources say about areas

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-24 in the database with both imports.

| What | OSM | OpenBeta |
|---|---|---|
| Areas after joining | 169 | 228, with Kentucky and USA |
| Levels of areas | At most 2 | 6, from the country down |
| Areas without an area above them | Most | Only USA |
| Climbs | 1,607 | 2,674, each in one crag |

*   **Neither tree is enough.** The one of OpenBeta is complete, but has no sides of a crag. OSM has the sides, but almost nothing above them.
*   **The same climb is in both.** 963 climbs would be listed twice if we only put the trees next to each other.
*   **36 OSM areas have [no link to OpenBeta](phase-1b-openbeta-import.md#which-areas-are-the-same),** and 15 of them contain climbs.
*   **The database has no links between areas and climbs.** They follow from relations, vertices, parents and matches, and today only the imports work them out.

### What can go wrong

*   **A loop.** OSM can say that A is in B while OpenBeta says that B is in A. Anyone can edit both. A walk through the tree would never end.
*   **An old ID.** 1,056 IDs are [another name](phase-1b-openbeta-import.md#how-ids-stay-the-same) for a climb or area with a different ID. Today every chain has one step, but longer ones are possible.
*   **A value from a deleted object.** A climb can keep the link to an object that is gone, next to its current ones.
*   **A missing credit.** The merged data is under the ODbL. An answer without attribution would break the license for everyone who uses it.
*   **An import during a request.** A request needs several queries. If an import ends between two of them, the answer mixes old and new data.

## Goals

1.  **A climb is found by walking down the tree** from the country, in Red River Gorge.
2.  **Every merged climb and area is in the tree,** unless all its objects are gone. A climb is listed at its most exact place, and not again in the areas above it.
3.  **Every ID that was given out and still has an object leads to an answer,** also if it is another name.
4.  **Every value names its source,** and keeps its original text. No value is chosen over another one.
5.  **Every successful answer has the license and the attribution.**
6.  **A loop in the sources can't stop the import or the server.**
7.  **A climb loaded by the server has the same records as the import sees.**

## Non-Goals

*   **Photos and topo lines** (step 10), see [Notes for later steps](#notes-for-later-steps).
*   **Changes in the app** (step 8), and access from its web page ([CORS](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS)).
*   **Running the server for others.** It listens only on the development computer. There is no TLS, no login, and no limit on the number of requests.
*   **Search and filters** (step 14), **a map** (step 13) and **downloads for offline use** (step 11).
*   **Writing anything.** The server can't change the database.
*   **Deciding how a screen shows** climbs that are gone or not placed. The API says which ones they are.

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
                 table tree_link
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

| Crate | What changes |
|---|---|
| `beta-core` | The rules for the tree, and for the name and grades in a list |
| `beta-db` (new) | The migrations, and everything that turns rows into the types of `beta-core`. It has the loading of a whole region, which moves from `beta-ingest`, and the new loading of single climbs and areas. |
| `beta-ingest` | Uses `beta-db`, and stores the tree |
| `beta-server` | HTTP, the JSON format and the attribution |

This answers the question of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path) in which crate a `Route` is loaded. The region packs of step 11 need the same loading.

### How the tree is made

The rule works on merged areas and climbs. A matched pair is one of them.

**1. Collect.** An area or climb can be in each of these areas:

| Order | Who says so | Example |
|---|---|---|
| 1 | OpenBeta: the parent of its OpenBeta object | "Jac Mac" is in "Military Wall" |
| 2 | The matching: an OSM area is [inside an OpenBeta crag](phase-1b-openbeta-import.md#which-areas-are-the-same) | "Right Side" is in "Chica Bonita Wall" |
| 3 | OSM: the [areas that contain](phase-1a-osm-import.md#which-area-contains-a-climb) one of its objects | "Good Gravy" is in "Right Side" |

**2. Leave out loops.** The links between areas are added in this order, and those of OSM in the order of the groups. A link that would put an area below itself is left out and reported.

**3. Keep only the most exact places.** If one of the areas is above another one of them, it is removed. "Good Gravy" is in "Chica Bonita Wall" and in "Right Side", which is inside it, so only "Right Side" stays. Two areas that are not above each other both stay.

**4. Place the rest.** An area or climb with no area left goes directly below the region area and is marked as not placed. The region area and those above it are never marked. If this would close a loop, or if the region has no OpenBeta data, it has no area above it.

The import does not guess the nearest crag, for the [reason of Phase 1a](phase-1a-osm-import.md#which-area-contains-a-climb).

**The order along the wall** is kept with the link, if the OpenBeta crag of the climb is the area of this link or above it. So the climbs of "Right Side" have the order that they have in "Chica Bonita Wall".

### The tree in Red River Gorge

Measured with a throwaway program that follows these rules, on the real data of 2026-12-24:

| What | Count |
|---|---|
| Areas in the tree | 304, of which 36 are not placed |
| Climbs in the tree | 3,318, of which 12 are not placed |
| Climbs that step 3 moved to a more exact place | 417 |
| Climbs or areas in several places | None |
| Links left out because of a loop | None |
| Areas that contain areas and also climbs | 8 crags, such as "Chocolate Factory" with 11 areas and 4 climbs. The region area is the ninth, because of the climbs that are not placed. |
| Areas above the deepest area | 5 |
| Most climbs directly in one area | 61 |

### Table

```text
tree_link   child, parent?, region?, position?, is_placed
```

*   `child` and `parent` are IDs that are not another name. `parent` is empty for a top area, such as USA.
*   `region` is that of the child. It is empty for the areas above a region, which several regions can share.
*   `position` is the order along the wall.
*   **Every import deletes the links of its region, and those without a region, and creates them again.** So the tree depends only on the current data, as the matches do.
*   Objects that are gone have no links.
*   The table is calculated from both sources, so it is under the ODbL. A comment on the table says so.

After the migration the table is empty. **One import of either source fills it.** A saved answer is enough.

### How a climb or an area is loaded

1.  **Follow the ID.** If the main object of the ID is a part of another ID, continue with that one, until there is none. If it is a part of several, take the lowest. An ID that was already visited ends the walk.
2.  **Load the objects** that are linked to the ID. If a source has current objects, leave out those of this source that are gone. If all of them are gone, keep them, with the time since when.
3.  **Load the lines** in the relations among them. A record needs them to know [if a pitch could be missing](phase-0b-data-types-grades-topo.md#fields).
4.  **Join** the OSM objects with [`osm_join::join`](../../crates/beta-core/src/osm_join.rs), and take the group of the main object. This brings pitches and tops into the same form as in the import.
5.  **Read** each object into a record. The main object comes first, then the other OSM objects, and then OpenBeta.

Step 4 joins only the objects of one ID, and not the whole region. A throwaway program did this for all 1,776 groups of the region, and every one had the same objects, members and pitches as in the join of the whole region. The parents differ, because the areas are not loaded, so the API takes them only from the tree.

**One request is one read-only transaction** with the isolation level [`REPEATABLE READ`](https://www.postgresql.org/docs/18/transaction-iso.html#XACT-REPEATABLE-READ). All its queries see the same state, also while an import runs.

### The API

| Request | Answer |
|---|---|
| `GET /v1/areas` | The areas without an area above them. Today this is only USA. |
| `GET /v1/areas/{id}` | One area: its records, the path from the top, and the areas and climbs directly in it |
| `GET /v1/routes/{id}` | One climb: its records, and the paths to it |

It is REST and not GraphQL, because three kinds of request don't need a query language. The spec had [left this open](../FEATURES.md#4-architecture-overview).

**Rules for all answers:**

*   The answer to an ID that is another name has the `id` that counts. The app can compare the two.
*   A list has the name, and all other names that the sources use, such as "Jac Mac (closed)". The first record with a name gives the main one, so OSM comes before OpenBeta.
*   A list has every grade of the whole climb. The same text in the same system appears once, with all its sources.
*   A value that can't be read has its text and says so. An unknown value is `null`, and never 0.
*   Lists are sorted. Placed comes before not placed. Climbs follow the order along the wall, and those without one come last. Everything else is sorted by name, and then by ID.
*   All text comes from sources that anyone can edit. It is plain text, and a client must not show it as HTML.

The [JSON format](#the-json-format) has an example of each part.

### Attribution

Every successful answer starts with the license of the whole answer (ODbL 1.0) and the attribution for both sources. They are always the same, also for a climb that only OpenBeta has, because its place in the tree is calculated with OSM data. Each record also has its own source, license, link and time of the last sync, as the [spec](../FEATURES.md#23-data-strategy) requires.

### Errors

| Case | Status |
|---|---|
| The ID does not exist, is not a UUID, has no objects, or belongs to the other kind | 404 |
| The database does not answer, or a query takes longer than 5 s | 500. The reason is in the log of the server, and not in the answer. |
| All objects of the climb or area are gone from their sources | 200, with `missing_since` in each record. It has no path. |

An error is `{"error": "…"}`.

At the start, the server stops with a message if it can't connect or if the table `tree_link` does not exist. If the table is empty, it says which command to run, and starts. It never applies migrations. Only the imports do.

### What we have already tried

On 2026-12-24, with the real data:

| What | Result |
|---|---|
| The rules for the tree | [The counts above](#the-tree-in-red-river-gorge) |
| Loading each OSM group from its own objects | The same as in the whole region, for all 1,776 |
| Creating the table with [this SQL](#the-sql), and filling it with the OpenBeta part of the tree (2,902 links) | Works |
| Counting the climbs below each area in the region, and below USA | 7 ms each |
| Following all 4,678 IDs to their end in one query | 1,056 are another name, each with one step |
| Turning the text of `source_link.source` into columns in SQL | Fails: PostgreSQL tried to read a UUID as a number. The text is therefore read in Rust. |
| Opening `https://openbeta.io/area/<uuid>` and `https://openbeta.io/climb/<uuid>` | Both lead to the page |

**Not tried yet:** the web framework [Axum](https://docs.rs/axum/0.8.9/axum/), and the time that a whole request takes.

### How it is tested

| Kind | What it checks |
|---|---|
| Tree (no database) | Real areas and climbs for each rule, and made-up ones for loops and several places |
| Storing and loading (with a database) | The tree after each order of imports, and each rule of [the loading](#how-a-climb-or-an-area-is-loaded) |
| Requests (with a database) | Each request and each [error](#errors), without a network port |
| The whole region | By hand, with the counts above |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A source moves an area to a wrong place, and its climbs seem to be gone | The report counts areas and climbs that are not placed | Accepted. Every climb stays in the tree and is found by its ID. |
| A changed rule has no effect, because the old tree is still stored | Not detected | Accepted. The rule and the import are in the same program, and an import of a saved answer takes seconds. |
| A climb in two OSM areas is listed twice | The report lists climbs and areas in several places | Intended, if both areas are equally exact. None today. |
| Counting climbs is too slow with more regions | The time of `GET /v1/areas/{id}` | 7 ms for 2,674 climbs. It grows with the number of climbs, so the imports can store the counts later. |
| The JSON format changes after the app uses it | The tests compare whole answers | The path has a version (`/v1`). Until the first release, the app and the server can change together. |
| The server is opened to the network by mistake | It prints its address at the start | It listens on `127.0.0.1` unless `BETA_LISTEN` says otherwise. It has only public data and can't write. |
| Moving code to `beta-db` breaks an import | The existing tests of both imports | The move is a commit of its own, without a change in behaviour |
| Development needs too much memory | Measured in the last step | The server loads only what a request needs. The pool has at most 5 connections. |

## Alternatives Considered

### Alternative A: One tree for each source

The API could give both trees and say which areas match. Nothing would be interpreted. But the app would have to combine them, which is domain logic, and it would have to do so offline too.

### Alternative B: The server makes the tree

Either at its start, in memory, or for each request. No table would be needed. In memory, the server must notice each import, and its memory grows with each region. For each request, it would have to run the matching rules on a part of the data.

### Alternative C: The API sends the untouched source data

The app would read OSM tags and OpenBeta fields itself, with `beta-core` as WASM. A better parser would then also help climbs that are already on the phone. But step 8 would first have to bring whole records through WASM, and no other client could use the answers. Step 11 can still choose this for downloads, where it matters more.

### Alternative D: The server uses `beta-ingest` as a library

This avoids a new crate. But the server would contain the download code and its HTTP client, and the loading for the server would be in a crate for imports.

### Alternative E: Store finished answers as JSON

Requests would be very fast. But a better parser would need a new import, which is the [reason of Phase 1a](phase-1a-osm-import.md#store-what-osm-says-not-what-we-read-from-it) against storing records.

### Alternative F: Hide what is not placed

The tree would look cleaner. But 36 areas and 12 climbs could then only be found by their ID.

### Alternative G: A redirect for an ID that is another name

HTTP has this built in. But the app needs one more request, which is slow at a crag, and it must learn the new ID in any case. The `id` in the answer is enough.

## Detailed Implementation Plan

### Order of work

1.  **Tree rules** (files 1 to 7). `check:rust` and `coverage:rust` pass.
2.  **The crate `beta-db`** (files 8 to 14). Only moves code. `check:rust` and `test:db` pass with the same test cases as before.
3.  **The imports store the tree** (files 15 to 20). `test:db` passes with the [cases for storing](#test-cases).
4.  **Loading climbs and areas** (files 21 to 23). `test:db` passes with the [cases for loading](#test-cases).
5.  **The server** (files 24 to 30). All [test cases](#test-cases) pass.
6.  **Real run and documentation:** import both saved answers, go through the [Verification Plan](#verification-plan), measure, and write it down (files 31 to 38).

Commit after each step. All commands run from `app/`.

### Target Files to Create/Modify

#### Step 1: Tree rules

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/tree.rs` | Create | [The types and `build`](#the-tree) |
| 2 | `crates/beta-core/src/source.rs` | Modify | `Source` and `OpenBetaKind` also derive `PartialOrd`, `Ord` and `Hash` |
| 3 | `crates/beta-core/src/route.rs`, `src/area.rs` | Modify | [`name`, `other_names` and `distinct_grades`](#names-and-grades-in-a-list), with unit tests |
| 4 | `crates/beta-core/src/lib.rs` | Modify | `pub mod tree;` |
| 5 | `crates/beta-core/tests/tree.rs` | Create | The [cases for the tree](#test-cases) |
| 6 | `crates/beta-core/tests/common/mod.rs` | Modify | Only if the tests need a helper that is in `tests/source_match.rs` today |
| 7 | `.claude/rules/data-licensing.md` | Modify | Adds `tree.rs` and `crates/beta-db/**` to the paths |

#### Step 2: The crate `beta-db`

| # | File | Action | What |
|---|---|---|---|
| 8 | `crates/beta-db/Cargo.toml`, `build.rs`, `src/lib.rs` | Create | The crate, with `MIGRATOR` and `Error`. `build.rs` moves from `beta-ingest`. |
| 9 | `crates/beta-db/migrations/` | Move | The three files from `beta-ingest`, unchanged. SQLx compares their content, so existing databases stay valid. |
| 10 | `crates/beta-db/src/object.rs` | Create | The change between `OsmId`, columns and the text of a source, from `store.rs`, and rows to `OsmElement` and `OpenBetaObject`, from `link.rs` |
| 11 | `crates/beta-db/src/region.rs` | Create | `load_osm` and `load_openbeta` for a whole region, from `link.rs`. They take the name of the region. |
| 12 | `crates/beta-ingest/Cargo.toml`, `src/main.rs`, `src/store.rs`, `src/openbeta_store.rs`, `src/link.rs` | Modify | Use `beta-db` |
| 13 | `crates/beta-ingest/tests/*.rs` | Modify | `#[sqlx::test(migrator = "beta_db::MIGRATOR")]` in the 39 tests, and the same migrations in the test that applies them itself |
| 14 | `app/package.json` | Modify | `test:db` also runs the tests of `beta-db` |

#### Step 3: The imports store the tree

| # | File | Action | What |
|---|---|---|---|
| 15 | `crates/beta-db/migrations/0004_tree.sql` | Create | [The SQL](#the-sql) |
| 16 | `crates/beta-ingest/src/tree_store.rs`, `src/lib.rs` | Create, modify | [Writes the tree](#storing-the-tree) |
| 17 | `crates/beta-ingest/src/link.rs`, `src/store.rs`, `src/openbeta_store.rs` | Modify | `link` also makes the tree, and does so if one source is missing |
| 18 | `crates/beta-ingest/src/report.rs` | Modify | [`TreeReport`](#the-report), for both imports |
| 19 | `crates/beta-ingest/tests/common/mod.rs` | Modify | The new table in `TABLES`, and a function that reads the tree |
| 20 | `crates/beta-ingest/tests/tree.rs` | Create | The [cases for storing](#test-cases) |

#### Step 4: Loading climbs and areas

| # | File | Action | What |
|---|---|---|---|
| 21 | `crates/beta-db/src/load.rs`, `src/lib.rs` | Create, modify | [`resolve`, `routes` and `areas`](#loading) |
| 22 | `crates/beta-db/src/tree.rs` | Create | [The queries for the tree](#loading) |
| 23 | `crates/beta-db/tests/load.rs`, `Cargo.toml` | Create, modify | The [cases for loading](#test-cases). They import data with `beta-ingest`, which is only a dependency of the tests. |

#### Step 5: The server

| # | File | Action | What |
|---|---|---|---|
| 24 | `crates/beta-server/Cargo.toml` | Modify | [The dependencies](#dependencies) |
| 25 | `crates/beta-server/src/main.rs` | Modify | Reads the settings, checks the database and starts |
| 26 | `crates/beta-server/src/lib.rs` | Create | `router(pool)`, the three requests and the errors |
| 27 | `crates/beta-server/src/json.rs` | Create | [The JSON format](#the-json-format), made from the types of `beta-core` |
| 28 | `crates/beta-server/src/credit.rs` | Create | The license, the attribution, and the link to the page of a source |
| 29 | `crates/beta-server/tests/api.rs` | Create | The [cases for requests](#test-cases) |
| 30 | `app/package.json` | Modify | [The command](#the-command). `test:db` also runs the tests of `beta-server`. |

#### Step 6: Real run and documentation

| # | File | Action | What |
|---|---|---|---|
| 31 | `README.md` | Modify | The command `server`, the three requests, and that one import is needed after the update |
| 32 | `CLAUDE.md` | Modify | The status, the command, `test:db`, and `beta-db` in the folder structure. `beta-server` is no longer a stub. |
| 33 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | §4: REST, the crate `beta-db`, and the server is no longer a stub. §5: the table `tree_link` and the rule for the tree. |
| 34 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | A link to this design. Photos move from step 7 to step 10. The [notes for later steps](#notes-for-later-steps). |
| 35 | [`docs/designs/phase-1a-osm-import.md`](phase-1a-osm-import.md), [`phase-1b-openbeta-import.md`](phase-1b-openbeta-import.md) | Modify | The links between areas and climbs are now stored. Links to files that moved to `beta-db`. |
| 36 | [`docs/research/osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The counts of the tree, that the region has no photos, and the measured times and memory |
| 37 | `.claude/rules/rust-core.md` | Modify | Names `beta-db` next to the other native crates |
| 38 | `.claude/agents/licensing-reviewer.md` | Modify | Also use it after changes to `beta-db` |

### Component details

All new types derive at least `Clone`, `Debug` and `PartialEq`.

#### The tree

```rust
/// What the tree is made from. All objects are current ones.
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
    /// Child and parent of each link that would have closed a loop.
    pub loops: Vec<(Source, Source)>,
}

/// Both sources are main objects: of the OSM group if there is one, and
/// otherwise the OpenBeta object.
pub struct TreeLink {
    pub what: What,
    pub child: Source,
    pub parent: Option<Source>,
    pub position: Option<u32>,
    pub is_placed: bool,
}

pub fn build(input: &Input) -> Tree
```

*   `build` follows [the four steps](#how-the-tree-is-made). Every merged area and climb gets at least one link.
*   A parent that is not among the objects is ignored, for example one that is gone.
*   Walks up the tree remember the areas that they visited. They use a list and not recursion, so a deep tree can't overflow the stack.
*   The position is read with `openbeta::read_climb`, which knows [the values for "not set"](phase-1b-openbeta-import.md#the-order-along-the-wall).
*   An area without an area above it has `is_placed: true` if it is the region area or above it, or if the region area is not among the objects.

#### Names and grades in a list

```rust
impl Route { // `name` and `other_names` also for `Area`
    /// The main name of the first record that has one.
    pub fn name(&self) -> Option<&str>
    /// All other names in all records, each text once.
    pub fn other_names(&self) -> Vec<&str>
    /// Grades of the whole route. The same text in the same system appears once.
    pub fn distinct_grades(&self) -> Vec<(Vec<&Source>, &Grade)>
}
```

#### The SQL

`0004_tree.sql`:

```sql
CREATE TABLE tree_link (
    child     uuid NOT NULL REFERENCES climbing_id,
    -- Empty for an area or a climb with nothing above it.
    parent    uuid REFERENCES climbing_id,
    -- The region of the child. Empty for the areas above a region.
    region    text,
    -- The order along the wall.
    position  integer,
    is_placed boolean NOT NULL,
    UNIQUE NULLS NOT DISTINCT (child, parent)
);
CREATE INDEX tree_link_parent ON tree_link (parent);

COMMENT ON TABLE tree_link IS
    'Calculated from OpenBeta and © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
```

The climbs below each area in an area, each counted once. `UNION` without `ALL` also ends a loop:

```sql
WITH RECURSIVE below (top, id) AS (
    SELECT child, child FROM tree_link WHERE parent = $1
    UNION
    SELECT below.top, l.child FROM below JOIN tree_link l ON l.parent = below.id
)
SELECT top, count(*) FROM below JOIN climbing_id i USING (id)
WHERE i.what = 'route' GROUP BY top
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

#### Storing the tree

`tree_store::store` runs in the transaction of the import, after the IDs and part links are written.

1.  Load the areas without a region, which are the ones above all regions.
2.  Call `tree::build`.
3.  Look up the ID of each child and parent: the ID that has it as its main object. A missing ID is an error, because every group and every OpenBeta object has one by then.
4.  Delete the links of the region and those without a region, and insert the new ones.

`link` stops early today if the region has no OpenBeta data. Now it skips only the matching in that case, and still stores the tree. OSM areas are then top areas.

The areas without a region belong to all regions. With a second region, `build` must not mark them as "not placed" or remove their links. A [test](#test-cases) covers this with made-up rows of another region.

#### The report

Both imports print, after the result of the matching:

*   the number of areas and climbs in the tree, and how many of each are not placed,
*   climbs and areas in several places, with their names,
*   links left out because of a loop, with both names.

#### Loading

```rust
/// A climb or an area, and since when each of its objects is gone.
pub struct Loaded<T> {
    pub item: T,
    /// Only objects that are gone. UTC, as in `SourceInfo::synced_at`.
    pub missing_since: BTreeMap<Source, String>,
}

/// The ID that counts, or `None` if there is no such climb or area.
pub async fn resolve(db: &mut PgConnection, id: Uuid, what: What) -> Result<Option<Uuid>, Error>
/// In the order of `ids`. IDs without objects are left out.
pub async fn routes(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Route>>, Error>
pub async fn areas(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<Loaded<Area>>, Error>
```

*   `routes` and `areas` need the same number of queries for one ID as for a hundred: the links, the OSM objects, the members, the lines in relations, and the OpenBeta objects.
*   Each ID is joined on its own, so climbs in one list can't change each other.
*   If the join gives several groups, the one that contains the main object counts. This happens if an ID has objects that are all gone.
*   Times are formatted by the database, as the OpenBeta import does.

The queries for the tree return the children of an area with `position` and `is_placed`, the number of climbs below each area, and the paths. A path is a list of areas from the top down. If an area or climb is in several places, there are several paths, and at most 10 are returned. A path never contains an area twice.

#### The JSON format

`GET /v1/areas/{id}`, shortened. The IDs, times and positions are examples, and the path leaves out the areas between Kentucky and this one:

```json
{
  "license": { "name": "ODbL-1.0", "url": "https://opendatacommons.org/licenses/odbl/1-0/" },
  "attribution": [
    { "text": "© OpenStreetMap contributors", "url": "https://www.openstreetmap.org/copyright" },
    { "text": "OpenBeta", "url": "https://openbeta.io/" }
  ],
  "area": {
    "id": "01a2a796-…",
    "name": "Right Side",
    "other_names": [],
    "paths": [[
      { "id": "01a2a796-…", "name": "USA" },
      { "id": "01a2a796-…", "name": "Kentucky" }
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
    "areas": [{
      "id": "01a2a796-…", "name": "…", "other_names": [],
      "kind": "crag", "climb_count": 12, "is_placed": true
    }],
    "climbs": [{
      "id": "01a2a796-…",
      "name": "Good Gravy",
      "other_names": [],
      "grades": [{
        "system": "yds", "text": "5.10b", "is_readable": true, "uncertain": false,
        "sources": ["osm/node/7193205487", "openbeta/climb/4056e3e4-…"]
      }],
      "styles": ["sport"],
      "position": 38,
      "is_placed": true
    }]
  }
}
```

`GET /v1/areas` has `areas` in place of `area`, in the format of the list above.

`GET /v1/routes/{id}` has `route` with `id`, `name`, `other_names`, `paths` and `records`. A record has the first seven fields above (`source` to `names`), and these:

| Field | Format |
|---|---|
| `grades` | `system`, `text`, `is_readable`, `uncertain` |
| `styles` | Texts, such as `trad` or `deep_water`. An unknown style keeps its own text. |
| `length` | `text`, `metres` or `null` if unreadable, `unit_stated`, `covers`: `whole_route` or `not_stated` |
| `bolts`, `pitch_count` | `text`, `value` (a number or `null`), `kind`: `number`, `some` or `unreadable` |
| `pitches` | `number`, `grades`, `length`, `source` or `null` |
| `pitches_may_be_missing`, `longest_pitch` | A truth value; metres or `null` |
| `anchor` | `tags`, `kind`, `bolt_count`, `unstable` |
| `first_ascent`, `safety`, `description` | Text or `null` |
| `place` | As above. `what` is `start`, `top`, `centre` or `its_area`. |

*   The styles of a climb in a list are those of all its records together.
*   The `kind` of an area in a list is that of its first record.
*   These types are in `beta-server` and not in `beta-core`, so that the `.wasm` file does not get a JSON library.
*   Topo lines are not sent. No climb in the region has one, and a client could not credit the photo.

#### Dependencies

| Crate | For | Notes |
|---|---|---|
| `axum` 0.8 | `beta-server` | Features `http1`, `json` and `tokio` only |
| `serde`, `serde_json`, `tokio`, `sqlx` | `beta-server`, `beta-db` | Already used by `beta-ingest`, with the same features. `sqlx` gets `uuid`. |
| `uuid` 1 | `beta-server`, `beta-db` | Reads the IDs in requests |
| `tower` 0.5 | Tests of `beta-server` | Calls the router without a port |

#### The command

```json
"server": "node scripts/db.mjs run cargo run -p beta-server --locked",
"test:db": "node scripts/db.mjs run cargo test -p beta-db -p beta-ingest -p beta-server --locked -- --ignored --test-threads=2"
```

| Setting | Meaning |
|---|---|
| `DATABASE_URL` | Set by `scripts/db.mjs`, as for the imports |
| `BETA_LISTEN` | The address. `127.0.0.1:3000` if it is not set. |

Each connection sets `default_transaction_read_only = on` and `statement_timeout = '5s'`. Ctrl+C ends the server.

### Test cases

**The tree** (step 1, `crates/beta-core/tests/tree.rs`), with the [real objects of Phase 1b](phase-1b-openbeta-import.md#test-data) unless it says "made up":

| Case | Expected |
|---|---|
| Good Gravy, in Right Side (OSM) and Chica Bonita Wall (OpenBeta) | Only in Right Side, and Right Side is in Chica Bonita Wall. It has the position from OpenBeta. |
| Undertow Wall and "(5) Undertow Wall" | One area, with the OSM relation as `child` |
| Jac Mac | In Military Wall, with the OSM node as `child` |
| Main Wall (relation 21778130), without a link to OpenBeta | Below the region area, and not placed |
| Made up: a climb without any area | Below the region area, and not placed |
| Made up: OSM has A in B, and OpenBeta has B in A | B is in A. The other link is in `loops`. |
| Made up: three OSM areas in a circle | One link is left out, and all three are in the tree |
| Made up: two OpenBeta areas in a circle, apart from the region area | One link is left out. The area without a parent is below the region area, and not placed. |
| Made up: the region area is itself in a circle | It ends, and everything is in the tree |
| Made up: a climb in two OSM areas that are not above each other | Two links. The position is only on the one that is in the OpenBeta crag. |
| Made up: an area in its parent and in the parent of that one | Only in the parent |
| Made up: an area whose parent is not among the objects | Below the region area, and not placed |
| No OpenBeta data | OSM areas without an area above them have no `parent`, and are placed |
| Made up: a chain of 10,000 areas | No crash |
| The same input in another order | The same result |

**Names and grades** (step 1, in `route.rs` and `area.rs`):

| Case | Expected |
|---|---|
| "Jac Mac" and "Jac Mac (closed)" | The first is the name, and the second is in `other_names` |
| The first record has no name | The name of the second one |
| 5.10a in both sources; 5.12d and 5.10c | One grade with two sources; two grades |
| The same text in two systems | Two grades |

**Storing** (step 3, `crates/beta-ingest/tests/tree.rs`). As in Phase 1a, each test has its own database.

| Case | Expected |
|---|---|
| Import the same answer twice | The same rows |
| OSM first, and in another database OpenBeta first | The same tree, compared by the main objects |
| Only OSM; only OpenBeta | A tree of this source alone |
| A climb is gone, and returns | No link, and then the same link again |
| A match is lost, because the OSM climb is renamed | Two climbs, each with its own link |
| Made-up rows of another region that shares the areas above | They stay as they are |
| An import that a check stops | The tree is unchanged |
| The comment on the table | Names the license |

**Loading** (step 4, `crates/beta-db/tests/load.rs`):

| Case | Expected |
|---|---|
| All climbs and areas of `import.json` and `openbeta.json` | The same OSM records as from the join of the whole region, except the parents |
| An ID that is another name; one with two steps; two IDs that lead to each other (made up in the table) | The ID that counts; the last one; it ends |
| A climb with a current and a missing OSM object | Only the current one |
| A climb whose OSM objects are all gone, with a current OpenBeta object as a part | Both records, and `missing_since` only for OSM |
| A climb whose objects are all gone | All records, with `missing_since` |
| A relation with a line that was not imported | `pitches_may_be_missing` is true |
| An ID of an area given to `resolve` as a climb; an unknown ID | `None` |
| Two IDs in one call, and the same in the other order | The order of the call |

**Requests** (step 5, `crates/beta-server/tests/api.rs`):

| Case | Expected |
|---|---|
| `GET /v1/areas`, then each `id` further down | Reaches every climb of the test data |
| One area and one climb | The whole JSON is compared with the expected text, with the IDs replaced |
| Every successful request | Has `license` and `attribution`, and each record has its source, link, license and time |
| An ID that is another name | 200, with the ID that counts |
| Each row of [Errors](#errors) | The status, and no text of the database in the answer |
| An unreadable grade, and a length of 0 | The text, with `is_readable: false`; `metres` is `null` |
| A name with `<script>` | Unchanged, with the content type `application/json` |
| `POST` to each address | 405 |
| A connection of the server tries to write | The database refuses |

All tests that need a database have `#[ignore = "needs a database"]`, as in Phase 1a.

### Verification Plan

| Check | Expected result |
|---|---|
| `npm run check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `lint` | Pass, without a database. The `.wasm` file is at most 1 KB larger than before step 1, because nothing new is exported. |
| `npm run test:db`, on the development computer and in CI | All cases pass, also those of the earlier phases |
| Import the saved OSM answer into the existing database | No ID, link or match is new or changed. The report has [the counts above](#the-tree-in-red-river-gorge): 304 areas and 3,318 climbs, 36 and 12 not placed, none in several places, no loop. |
| `SELECT count(*) FROM tree_link` | 3,622 |
| Import the saved OpenBeta answer | The same tree |
| `GET /v1/areas` | Only USA, with 3,318 climbs |
| Red River Gorge | 44 areas, of which 36 are not placed, and 12 climbs that are not placed |
| Walk from USA to "Good Gravy" by hand | Through Kentucky, Red River Gorge, the areas above Chica Bonita Wall, Chica Bonita Wall and Right Side |
| "Jac Mac", by the ID of its OSM climb and by the ID of its OpenBeta climb | The same answer, with two records and "Jac Mac (closed)" in `other_names` |
| Time of a request for the area with 61 climbs, and for Red River Gorge, with a debug build | Below 200 ms. This is a goal and not a measured value. Written into file 36. |
| Memory of the server after 100 requests | Written into file 36 |
| Request areas in a loop while an import runs | Every answer is complete, with status 200 |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data was imported again before this step, the counts can differ. The author explains every difference.

### Notes for later steps

File 34 adds these to the build plan:

| Step | Note |
|---|---|
| 8, first screen | Decide how the app reaches the server: CORS or a proxy for development, and `adb reverse` for the phone. Decide how to show what is not placed, and climbs that are gone. The API has `is_placed` and `missing_since` for this. The tree starts at the country, so decide which area the app opens first. |
| 10, topo viewer | Import the photo credits from Commons, and add photos and topo lines to the API. **Red River Gorge has no photo in OSM,** so choose another area for testing, or add photos first. |
| 11, region packs | Decide whether a pack has the values that the server read, or the untouched source data. With values, a better parser only helps after a new download. |
| 25, accounts | Before the server is open to others: TLS, limits for requests, and a database user that can only read |
| Second region | A tree with many regions makes counting slower. Measure it, and store the counts if needed. |

## Open Questions

None of these block this phase.

*   **Climbs marked as closed (step 8):** the [question of Phase 1b](phase-1b-openbeta-import.md#open-questions) stays open. The API gives both names, so a screen can decide.
*   **Areas that only their position tells apart (step 8):** two areas called "Right Side" and two called "Left Side" are not placed, and are next to each other in the list of Red River Gorge.
*   **Photos for the test area (step 10):** the topo viewer has nothing to show in Red River Gorge. Does the test area change for that step, or does someone publish photos on Commons first?
