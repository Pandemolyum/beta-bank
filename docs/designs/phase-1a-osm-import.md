# Phase 1a: OSM Import

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-23
*   **Last updated:** 2026-12-23

--------------------------------------------------------------------------------

## Overview

This design fills a database with the climbing data that OpenStreetMap (OSM) has for Red River Gorge. It covers step 5 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

One command downloads the data, works out which OSM objects describe the same climb or area, gives each climb and area a permanent ID of our own, and stores everything in PostGIS. Running it again updates the data and keeps the IDs.

It uses the types and readers of [Phase 0b](phase-0b-data-types-grades-topo.md). Nothing new appears on screen. OpenBeta follows in step 6, the API in step 7 and the first screen in step 8.

**Decided by the author on 2026-12-23:** start with Overpass and use Geofabrik when it makes sense. PostGIS runs on the development computer for now.

## The Problem

### What OSM has for Red River Gorge

Fetched on 2026-12-23 with the [query below](#the-query). Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).

| What | Count | What it means for the import |
|---|---|---|
| Climbs | 1,607, all single points (`route_bottom`) | No joining is needed here. It is needed elsewhere, see below. |
| Areas and crags | 197 objects: 119 relations, 50 lines, 28 points | 28 pairs describe the same place twice, so there are about 169 real areas. |
| The same place as a relation and a cliff line inside it, with the same name | 20 pairs, such as "The Great Wall" | Without joining, the area would contain itself as a crag. |
| The same place as two separate objects of different types, with the same name | 8 pairs, 16 to 232 m apart. The only other such pair is 27.8 km apart. | Distance separates them clearly. |
| Climbs that no relation contains | 28 | 7 of them are a point on the line of a crag, so their crag is known. 21 have none. |
| Crags that no area contains | 93 of 93 crag relations | Eight are called "Right Side" and five "Main Wall". Their area tree must come from OpenBeta in step 6. |
| Climbs with the same name | 6 pairs. 5 are more than 4 km apart, and 1 pair, "Creep Show", is 45 m apart. | A name is no ID, but a name together with a short distance almost is. |
| Size of the answer | 1,804 objects, 921 KB (74 KB gzipped), in about 2 seconds | Overpass is enough for one region. |

### What other areas have

The Shawangunks, New York, have climbs with several objects (fetched on the same day):

*   10 route lines contain 8 bottom points and 9 top points as vertices. In all 17 cases, the names agree or one is missing. Some points have a grade that the line does not have.
*   14 more top points are on no line. For 4 of them, a bottom point with the same name is 6 to 23 m away. The others have no climb nearby with their name.

In Quebec, a relation groups the lines of the pitches ([Phase 0b](phase-0b-data-types-grades-topo.md#fields)).

### What can go wrong

*   **A cut-off answer looks like a good one.** When Overpass runs out of time or memory, it answers with HTTP 200 and the objects that it had so far. Only a `remark` in the text says so. We provoked both cases. An import that trusts this would mark hundreds of climbs as deleted.
*   **Overpass is not always available.** Our first request got HTTP 502, and the same request worked seconds later. Without a proper `User-Agent`, it answers 406.
*   **Mappers replace objects.** A point can be deleted and drawn again, or become a line. Ticks and notes ([step 16](PLAN-OVERVIEW.md#phase-3-personal-logbook-local-first-no-account-yet)) must stay with the climb.

## Goals

1.  **One command imports Red River Gorge** into an empty database, and the same command updates it.
2.  **IDs are permanent.** Importing the same data again changes no ID. A climb keeps its ID if its object is edited, gets a line, or is replaced nearby under the same name.
3.  **One climb or area has one ID,** even if several OSM objects describe it.
4.  **Nothing is deleted.** An object that is gone from OSM is marked and kept.
5.  **A bad answer changes nothing.** A cut-off, old or suspiciously small answer stops the import, and the database stays as it was.
6.  **Every stored value has its source,** ID, version, license and sync time, as the [spec](../FEATURES.md#23-data-strategy) requires.
7.  **The import says what it did:** counts, joins, climbs without an area, unreadable values.
8.  **Memory and storage are measured** with real data, as the build plan asks.

## Non-Goals

*   **OpenBeta,** and matching climbs between the sources (step 6).
*   **An API** (step 7) and decisions about what a screen shows (step 8).
*   **Outlines of areas on a map** (step 13). Only their centre is stored.
*   **Automatic updates.** The command is run by hand.
*   **Deciding about duplicates in OSM,** such as "Creep Show". Both climbs stay.
*   **Running on the home server.** The database can be moved later with `pg_dump`.

## Technical Plan (Architecture)

```text
  Overpass  or  saved file
        |
        v
  +--------------------+     reject: remark, no objects, older than the last
  | read the answer    |---> import, or too many objects gone
  +--------------------+
        |  OSM objects
        v
  +--------------------+
  | beta-core: join    |     which objects describe one climb or one area?
  +--------------------+     (pure function, no database)
        |  groups
        v
  +--------------------+     look up known sources, find replaced objects,
  | beta-ingest: IDs   |     create IDs for the rest
  +--------------------+
        |
        v
  +--------------------+
  | PostGIS            |     everything in one transaction
  +--------------------+
```

### Store what OSM says, not what we read from it

The database stores the OSM objects as they are: tags, position, version and members. It does **not** store our `RouteRecord`. Whoever needs a record loads the objects and calls [`osm::read`](phase-0b-data-types-grades-topo.md#rust-interface).

*   The [spec](../FEATURES.md#5-core-data-model-sketch) says that the original data is the authority. Here it is the only copy, so it can't differ from the values read from it.
*   When a parser improves, every climb improves without a new import.
*   `beta-core` needs no storage format, so no old format has to be supported.

### Tables

```text
import_run     id, region, data_time, started_at, report
osm_object     kind, osm_id, version, edited_at, tags, position, node_ids,
               synced_at, missing_since?
osm_member     relation_id, position, kind, osm_id, role
climbing_id    id (uuid), what (route | area), created_at, merged_into?
source_link    source, id, is_main
```

*   **`osm_object`** never contains the name or ID of a mapper. Overpass sends them, and the import ignores them.
*   **`source_link`** connects a source, such as `osm/node/7123582791`, to our ID. It uses the [text form of Phase 0b](phase-0b-data-types-grades-topo.md#records-and-sources), so OpenBeta and user records can use the same table later.
*   **`is_main`** marks the object that stands for the climb. A source can be the main object of only one ID, and a unique index checks this. A top point that two climbs share is linked to both, as a part.
*   **License:** it follows from the source, because all OSM objects are ODbL. It is set when a record is read.

### Which objects describe one climb

These rules go into `beta-core`, because step 6 and the app need the same answers. They are applied in this order:

| # | Rule | Main object |
|---|---|---|
| 1 | A route relation contains route lines: they are its pitches. | The relation |
| 2 | A route line contains a bottom or route point as a vertex: the same climb. If several lines share the point, it belongs to the one line with the same name. If there is none, the point is its own climb, unless it has neither a name nor a grade. Then it belongs to all of them. | The line, or its relation |
| 3 | A route line contains a top point as a vertex: the top belongs to every such line. | The line, or its relation |
| 4 | A top point is on no line, and exactly one climb without a top has the same name and is within 50 m: the same climb. | The climb |
| 5 | A top point that is still alone is stored and reported, but is not a climb. | |

And for areas:

| # | Rule | Main object |
|---|---|---|
| 6 | A relation contains a line or point of an area with the same name: the same area. | The relation |
| 7 | Two area objects of different types have the same name and are within 300 m, and no other area object within 300 m has that name: the same area. | Relation before line before point |

*   **The same name** means equal after removing everything except letters and digits and ignoring case. "Sam's Boy Toy" and "Sams Boy Toy" are equal. An empty name never matches.
*   **A joined climb keeps all its records.** If a line says 5.5 and its bottom point 5.6, both grades stay available, as Phase 0b requires.
*   **300 m** is between the largest real distance that we measured (232 m) and the next one (27.8 km). **50 m** is more than twice the largest distance for tops (23 m).

### Which area contains a climb

1.  Every area whose relation contains one of the climb's objects.
2.  Every area whose line has one of the climb's points as a vertex.

An area never contains itself, which rule 6 would otherwise cause in 20 cases. If areas contain each other in a loop, the link that closes the loop is left out and reported. A climb without an area is stored and reported. The import does not guess the nearest crag: for the 21 climbs here it is 100 m to 1.4 km away, and it may be the wrong one.

### How IDs stay the same

An ID is a random UUID that PostgreSQL creates (`uuidv7()`). It says nothing about the source. For each group of objects, the import looks at the IDs that are already linked to them:

| Case | What happens |
|---|---|
| None is linked | See "Replaced objects". Otherwise a new ID. |
| All are linked to one ID | The group keeps it. |
| They have several IDs, because a mapper connected objects that were separate | The oldest ID stays. The others get `merged_into`, so an old tick still finds its climb. |
| One ID is claimed by several groups, because a mapper separated objects | The group with the ID's main object keeps it. The others get new IDs. |

**Replaced objects:** a new climb takes over the ID of an old one if all of these are true:

*   All objects of the old climb are gone from OSM.
*   Both have the same name, and are at most 50 m apart.
*   Only one old and one new climb match.

Areas follow the same rule, with 300 m. Every takeover is in the report. Here a name is evidence together with a position, and never an ID by itself. If a replaced climb is also renamed, it gets a new ID, and the old one stays with its marked objects.

### When an object is gone

The object gets `missing_since` and stays. Its climb keeps its ID and its last known values. If the object comes back, the mark is removed. Step 8 decides how a screen shows such a climb.

Only objects inside the imported box can be marked, so importing one region never affects another. "Gone" also covers objects that lost their climbing tags.

### When the import stops

| Check | Why |
|---|---|
| The answer has a `remark`, no `osm3s` time, or is not complete JSON | It was cut off |
| Its data is older than the last import of the region | A slow mirror would undo newer edits |
| More than 10% of the region's known objects are gone, and more than 20 | More likely a fault than a real change. `--accept-missing` allows it after a look at the report. |

All changes are in one transaction, so a failure at any point changes nothing.

### The query

```text
[out:json][timeout:90][bbox:37.5,-83.95,38.0,-83.4];
nwr["climbing"~"^(area|crag|boulder|route|route_bottom|route_top)$"];
out meta center;
```

*   Lines arrive with the IDs of their vertices, and relations with their members. That is enough for every rule above.
*   One request per import, with `User-Agent: beta-bank-ingest/<version>`. HTTP 429, 502, 503 and 504 are tried again up to 3 times, after 15, 30 and 60 seconds. There is no fallback to another server, because its data can have a different age.

### When to change to Geofabrik

Use a [Geofabrik](https://download.geofabrik.de/) extract when one of these is true: we import a whole state or more, we update more than about 10 regions regularly, or a query needs more than 60 seconds. Kentucky alone is hundreds of times more data than the climbing objects in it, so it makes no sense for one region.

Only the first box of the diagram changes then. It must give the same list of OSM objects.

### The database

[`postgis/postgis:18-3.7-alpine`](https://hub.docker.com/r/postgis/postgis) in Docker, pinned by digest. It listens only on `127.0.0.1` and is limited to 512 MB of memory. Its data is in a Docker volume. PostgreSQL 18 is the first version with `uuidv7()`.

Until step 16, the database can be deleted and imported again. After that, ticks refer to our IDs, so **it needs backups before anyone stores a tick**. The build plan gets a note.

### What we have already tried

A throwaway container with these tables and the real data:

| What | Result |
|---|---|
| Memory of the container | 25 MB idle, 42 MB after the import |
| Loading 1,804 objects and creating 1,607 IDs | About 0.12 s |
| Importing the same data again | 0.08 s, with the same 1,607 IDs |
| Storage for the region | 1.5 MB with indexes, in a 17 MB database |

**Not tried yet:** the joining rules as code, replaced and merged objects, `sqlx`, and the memory that loaded records need. The counts for the rules above come from a throwaway script.

### How it is tested

| Kind | What it checks |
|---|---|
| Joining rules (no database) | Real objects from the Shawangunks, Quebec and Red River Gorge, plus made-up ones for shared points and loops |
| IDs (with a database) | Import twice; then edited, replaced, merged, separated, missing and returned objects. Each case changes a small saved answer. |
| Bad answers | A remark, cut-off JSON, old data, too many missing objects. The database must be unchanged. |
| The whole region | By hand, with the real server. The report is compared with [the table above](#what-osm-has-for-red-river-gorge). |

Tests with a database run in CI with a PostGIS service. They are separate from `check:rust`, so that nobody needs Docker to check the rest. No test calls Overpass.

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| Two different climbs are joined | The report lists every join by name or distance | Points on a line are safe evidence. The other rules need the same name, a short distance and a single match. Deleting a link undoes it. |
| A replaced climb gets a new ID, and its ticks stay with the old one | The report lists missing climbs next to new ones | Accepted for renamed climbs. A later step can merge them by hand with `merged_into`. |
| The distances fit Red River Gorge but not other areas | Report of the next region | They are named constants with a comment on how they were measured |
| Overpass changes or blocks us | The import fails with the server's answer | One request per run. A saved answer can be imported with `--file`. Geofabrik is the way out. |
| Development needs too much memory next to the database | Not measured | The container is limited to 512 MB and used 42 MB. `db:stop` ends it. |
| A copy of the database is passed on without its license | Not detected | The README says that it is ODbL and what the attribution must be |

## Alternatives Considered

### Alternative A: Calculate the ID from the OSM ID (UUIDv5)

*   **Pros**: A new database gives the same IDs, without a backup.
*   **Cons**: The ID would be wrong as soon as the climb moves to another object. If the old object later describes a different climb, both would have the same ID.
*   **Reason for Rejection**: Surviving replaced objects is the reason for having our own IDs.

### Alternative B: Store finished `RouteRecord`s as JSON

*   **Pros**: Reading is simpler and slightly faster.
*   **Cons**: `beta-core` would need `serde` and a versioned format. After each parser change, everything would have to be calculated again.
*   **Reason for Rejection**: Reading tags is cheap, and one copy can't contradict itself. Step 7 can add a cache if it is too slow.

### Alternative C: Start with Geofabrik

*   **Pros**: No dependence on a shared public server, and no limits.
*   **Cons**: Downloads all of Kentucky for 1,804 objects, and needs a reader for the PBF format.
*   **Reason for Rejection**: Overpass answers in 2 seconds. The change later is small.

### Alternative D: `osm2pgsql` or `imposm`

*   **Pros**: Mature tools that load OSM into PostGIS.
*   **Cons**: Made for drawing maps. They know nothing about joining climbs, permanent IDs or missing objects, and add a program to install.
*   **Reason for Rejection**: The hard part would still be ours.

### Alternative E: SQLite instead of PostGIS

*   **Pros**: No server and no Docker.
*   **Cons**: The backend in step 7 needs a server database, with several users and searches by position.
*   **Reason for Rejection**: We would change databases two steps later.

### Alternative F: Join everything by name and distance

*   **Pros**: One simple rule.
*   **Cons**: A line can be far longer than any safe distance, and unnamed points could never be joined.
*   **Reason for Rejection**: Shared points are better evidence, and OSM already has them.

## Detailed Implementation Plan

### Order of work

1.  **Joining rules** in `beta-core`, with tests.
2.  **Database:** container, tables, scripts and the CI service.
3.  **Import:** reading an answer, assigning IDs, storing, report.
4.  **Real run** of Red River Gorge, measurements, documentation.

Commit after each step.

### Target Files to Create/Modify

| # | File | Action | What and why |
|---|---|---|---|
| 1 | `crates/beta-core/src/osm.rs` | Modify | `OsmObject` gets `nodes: Vec<u64>` (vertices of a line) and `member_ids: Vec<(OsmKind, u64)>`. |
| 2 | `crates/beta-core/src/osm_join.rs` | Create | `join(objects: &[OsmObject]) -> Joined`: groups of climbs and areas with their main object, the area links, and what was left over. Holds the distances. |
| 3 | `crates/beta-core/tests/osm_join.rs`, `fixtures/osm/shawangunks.json`, `fixtures/osm/red-river-gorge-areas.json` | Create | The rules with real and made-up objects. `fixtures/README.md` describes the new files. |
| 4 | `crates/beta-ingest/Cargo.toml` | Modify | Adds [`sqlx`](https://crates.io/crates/sqlx) 0.9 (PostgreSQL, migrations), `tokio`, [`ureq`](https://crates.io/crates/ureq) 3, `serde` and `serde_json`. `beta-core` gets no new dependency. |
| 5 | `crates/beta-ingest/migrations/0001_osm.sql` | Create | The [tables](#tables) |
| 6 | `crates/beta-ingest/src/overpass.rs` | Create | The query, the retries, and the checks of an answer. Mapper names are not in its types. |
| 7 | `crates/beta-ingest/src/ids.rs` | Create | [How IDs stay the same](#how-ids-stay-the-same), as a function without a database |
| 8 | `crates/beta-ingest/src/store.rs` | Create | Reads and writes the tables, and loads a `Route` or `Area` |
| 9 | `crates/beta-ingest/src/report.rs`, `src/lib.rs`, `src/main.rs` | Create / Modify | The report and the command: `beta-ingest osm red-river-gorge [--file <answer>] [--dry-run] [--accept-missing]` |
| 10 | `crates/beta-ingest/tests/import.rs` | Create | The tests with a database. `sqlx` gives each test an empty one. Marked `#[ignore]`, so that `check:rust` needs no database. |
| 11 | `app/scripts/db.mjs`, `app/package.json` | Create / Modify | `db:start`, `db:stop`, `import:osm` and `test:db`. The computer has no `docker compose`, so the script calls `docker run`. |
| 12 | `.github/workflows/ci.yml` | Modify | A `database` job with a PostGIS service runs `test:db` |
| 13 | `README.md`, `CLAUDE.md`, `docs/FEATURES.md` §5, `docs/designs/PLAN-OVERVIEW.md`, `docs/research/osm-openbeta-data-coverage.md` | Modify | Commands, the tables, the license of the database, the note on backups before step 16, and the measurements |

### Verification Plan

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm` | Pass. The `.wasm` file does not grow by more than 1 KB, because nothing new is exported. |
| `test:db` | All cases of [How IDs stay the same](#how-ids-stay-the-same) and [When the import stops](#when-the-import-stops) pass |
| Import Red River Gorge into an empty database | About 1,607 climbs and 169 areas. The report explains any difference. |
| Import it again at once | No new, merged or missing IDs |
| Stop the import in the middle | The database is unchanged |
| `cargo tree -p beta-core -e normal` | No new dependencies |
| Memory of all loaded records, storage in the database | Measured and written down |
| `licensing-reviewer` on files 3, 6 and 8 | No open problems |

## Open Questions

None of these block this phase.

*   **Climbs that are gone from OSM (step 8):** show them with a note, or hide them?
*   **Crags called "Right Side" (steps 6 and 8):** if OpenBeta does not give them a parent area, how does a screen tell eight of them apart?
*   **Merging by hand:** which step gives someone a way to join or separate climbs that the rules get wrong?
