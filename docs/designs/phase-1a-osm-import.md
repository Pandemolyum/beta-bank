# Phase 1a: OSM Import

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-23
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

This design fills a database with the areas, crags, boulders and climbs that OpenStreetMap (OSM) has for Red River Gorge. It covers step 5 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

One command downloads the data, works out which OSM objects describe the same climb or area, gives each climb and area an ID of our own, and stores everything in PostGIS. Running it again updates the data and keeps the IDs, by the rules in [How IDs stay the same](#how-ids-stay-the-same):

```sh
npm run import:osm -- red-river-gorge
```

Nothing new appears on screen. OpenBeta follows in step 6, the API in step 7 and the first screen in step 8.

**The two crates:** `beta-core` is the Rust crate with the domain logic, shared by the app and the server. [Phase 0b](phase-0b-data-types-grades-topo.md) gave it `osm::read`, which turns one OSM object into a record (`RouteRecord` or `AreaRecord`). A `Route` or `Area` has our ID and one record per source object. `beta-ingest` is the crate for import programs, and is an empty stub today.

**Words in this document:**

| Word | Meaning |
|---|---|
| Point, line, relation | An OSM node, way and relation |
| Climb | One route in the real world, which becomes one `Route`. In OSM: `climbing=route` or `route_bottom`. |
| Top | A point with `climbing=route_top`. It is part of a climb, and never a climb by itself. |
| Area | One place, which becomes one `Area`. In OSM: `climbing=area`, `crag` or `boulder`. |
| Group | All OSM objects that describe one climb or one area |
| Main object, part | The object that stands for the group, and every other object in it |

**Decided by the author on 2026-12-23:** start with Overpass, and use Geofabrik under [these conditions](#when-to-change-to-geofabrik). PostGIS runs on the development computer for now.

**Decided by the author on 2026-12-24:**

*   IDs follow the main object of a group, not every object in it.
*   Recognising a replaced climb by its name and position waits until [step 16](PLAN-OVERVIEW.md#phase-3-personal-logbook-local-first-no-account-yet).
*   Loading records from the database waits until [step 7](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

## The Problem

### What OSM has for Red River Gorge

Fetched on 2026-12-23 with the [query below](#the-query). A second script on 2026-12-24 gave the same counts. Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).

| What | Count | What it means for the import |
|---|---|---|
| Climbs | 1,607, all single points (`route_bottom`) | No joining is needed here. It is needed elsewhere, see below. |
| Areas and crags | 197 objects: 119 relations, 50 lines, 28 points | 28 pairs describe the same place twice, so there are about 169 real areas. |
| The same place as a relation and a cliff line inside it, with the same name | 20 pairs, such as "The Great Wall". In 19 of them, the relation is an `area` and the line a `crag`. | Without joining, the area would contain itself as a crag. None of the 20 relations contains another crag or area, so joining moves no climb to the wrong place. |
| The same place as two separate objects of different types, with the same name | 8 pairs, 16 to 232 m apart. The only other such pair is 27.8 km apart. | Distance separates them clearly. |
| Climbs that no relation contains | 28 | 7 of them are a point on the line of a crag, so their crag is known. 21 have none. |
| Crags that no area contains | 93 of 93 crag relations | Eight are called "Right Side" and five "Main Wall". OSM has no area tree for them. We expect it from OpenBeta in step 6. |
| Climbs with the same name | 6 pairs. 5 are more than 4 km apart, and 1 pair, "Creep Show", is 45 m apart. | A name is not an ID, not even together with a short distance. |
| Size of the answer | 1,804 objects, 921 KB (74 KB gzipped), in about 2 seconds | Overpass is enough for one region. |

### What other areas have

The Shawangunks, New York, have climbs with several objects (box 41.65, -74.35 to 41.85, -74.10, fetched on 2026-12-23 and 2026-12-24):

*   10 route lines contain 8 bottom points and 9 tops as vertices. In all 17 cases, the names agree or one is missing. Some points have a grade that the line does not have.
*   14 more tops are on no line. For 4 of them, a bottom point with the same name is 6 to 23 m away. The others have no climb nearby with their name.
*   No point or top is on the lines of two climbs.

In Quebec, a relation groups the lines of the pitches, such as "Fantasme" in the [Phase 0b records](phase-0b-data-types-grades-topo.md#real-records).

### What can go wrong

*   **A cut-off answer looks like a good one.** When [Overpass](https://wiki.openstreetmap.org/wiki/Overpass_API) runs out of time or memory, it answers with HTTP 200 and the objects that it had so far. Only a `remark` in the text says so. We provoked both cases. An import that trusts this would mark every absent climb as gone.
*   **Overpass is not always available.** Our first request got HTTP 502, and the same request worked seconds later. On 2026-12-24, a request got 502 twice within half a minute and then worked. Without a proper `User-Agent`, it answers 406.
*   **Mappers change objects.** A point can become part of a line, or be deleted and drawn again. Two climbs can be connected by mistake and separated again. Ticks and notes ([step 16](PLAN-OVERVIEW.md#phase-3-personal-logbook-local-first-no-account-yet)) must stay with the climb.

## Goals

1.  **One command imports Red River Gorge** into an empty database, and the same command updates it.
2.  **IDs are stable within one database.** Importing the same data again changes no ID. A climb keeps its ID if its object is edited, gets a line, or is redrawn through the same bottom point. A climb that is deleted and drawn again without a shared point gets a new ID until step 16. A new database gives new IDs.
3.  **One climb or area has one ID,** even if several OSM objects describe it.
4.  **Nothing is deleted.** An object that is gone from OSM is marked and kept.
5.  **A bad answer changes nothing.** An answer that fails one of [the checks](#when-the-import-stops) stops the import, and the database stays as it was. A first import has nothing to compare with, so a person checks its counts.
6.  **Every stored object has its source,** ID, license and sync time, as the [spec](../FEATURES.md#23-data-strategy) requires, and its version.
7.  **The import says what it did,** see [The report](#the-report).
8.  **Memory and storage are measured** with real data, as the build plan asks.

## Non-Goals

*   **OpenBeta,** and matching climbs between the sources (step 6).
*   **Loading records from the database** (step 7), an API (step 7) and decisions about what a screen shows (step 8).
*   **Recognising a replaced climb by name and position** (step 16). The report lists the climbs that it concerns.
*   **Joining or separating climbs by hand,** see [Open Questions](#open-questions).
*   **Objects with `sport=climbing` but none of the six `climbing=*` values** in [the query](#the-query). They do not say if they are a climb or an area.
*   **Outlines of areas on a map** (step 13). Only their centre is stored.
*   **Automatic updates.** The command is run by hand.
*   **Deciding about duplicates in OSM,** such as "Creep Show". Both climbs stay.
*   **Regions that overlap.** The boxes of two regions must not overlap.
*   **Running on a server.** The database can be moved later with `pg_dump`.

## Technical Plan (Architecture)

```text
  Overpass  or  saved file
        |
        v
  +--------------------+
  | read the answer    |---> stop, see "When the import stops"
  +--------------------+
        |  OSM objects
        v
  +--------------------+
  | beta-core: join    |     which objects describe one climb or one area?
  +--------------------+     (pure function, no database)
        |  groups
        v
  +--------------------+
  | beta-ingest: IDs   |     which group keeps which ID?
  +--------------------+     (pure function, no database)
        |
        v
  +--------------------+
  | PostGIS            |     everything in one transaction
  +--------------------+
        |
        v
      report
```

### Store what OSM says, not what we read from it

The database stores the OSM objects as they are: tags, position, version and members. It does **not** store our `RouteRecord`.

*   The [spec](../FEATURES.md#5-core-data-model-sketch) says that the original data is the authority. Here it is the only copy, so it can't differ from the values read from it.
*   When a parser improves, the new reading applies to all stored objects without a new import.
*   `beta-core` needs no storage format, so no old format has to be supported.

In this phase, only the import reads records. After the join, it calls [`osm::read`](phase-0b-data-types-grades-topo.md#rust-interface) for the main object and the parts of each group, counts the values that can't be read, measures the memory, and drops the records. The lines of pitches are read only through their relation. Read on its own, a pitch would give its length as the length of the whole climb, and a length that is too short is dangerous.

### Tables

```text
import_run     id, region, data_time, imported_at
osm_object     kind, osm_id, version, edited_at, tags, place, node_ids,
               synced_at, missing_since?
osm_member     relation_id, position, kind, osm_id, role
climbing_id    id (uuid), what (route | area), created_at
source_link    source, id, is_main
```

A `?` marks a column that can be empty. The [SQL](#the-sql) has the types and keys.

*   **`osm_object`** never contains the name or ID of a mapper. Overpass sends them, and the import ignores them. `synced_at` is the time of the data that Overpass states, also when a saved file is imported, so old data never looks fresh.
*   **`source_link`** connects a source, such as `osm/node/7123582791`, to our ID. It uses the [text form of Phase 0b](phase-0b-data-types-grades-topo.md#records), so OpenBeta and user records can use the same table later.
*   **`is_main`** marks the main object of an ID. An object is the main object of at most one ID, and an ID has at most one main object. Unique indexes check both. A top that two climbs share is a part of both.
*   **License:** all OSM objects are ODbL, so `osm::read` sets it. Other sources that use `source_link` later must bring their own.

### Which objects describe one climb

These rules go into `beta-core`, because they are domain logic. They are applied in this order, and always to the objects of one answer:

| # | Rule | Main object |
|---|---|---|
| 1 | A route relation contains route lines: they are its pitches. | The relation |
| 2 | A bottom or route point is a vertex of the line of a climb. It belongs to the climb of that line if exactly one climb fits. A climb fits if its name and the name of the point are the same, or one of them is missing. | The line, or its relation |
| 3 | A top is a vertex of the line of a climb: it belongs to the climb of every such line. | The line, or its relation |
| 4 | A top on no such line is stored and reported, but is not a climb. | |
| 5 | Every other route relation, line or point is a climb of its own. If a point is on the line of a climb, but not exactly one climb fits, the report says so. | The object |

And for areas:

| # | Rule | Main object |
|---|---|---|
| 6 | An area relation contains a line or point of an area with the same name: the same area. If two relations fit, the first in the order below takes it. | The relation |
| 7 | Two groups of areas have main objects of different OSM types and the same name, are within 300 m, and no third group with that name is within 300 m of either: the same area. | Relation before line before point |

*   **The name** of a group is the `name` tag of its main object. Other names, such as `alt_name`, do not count. Two names are the same if they are equal after removing everything except letters and digits and ignoring case. "Sam's Boy Toy" and "Sams Boy Toy" are the same. Accents count: "Été" and "Ete" differ. A missing name is never the same as another, and a name without any letter or digit counts as missing.
*   **The distance** is measured between the stored positions. For a line or a relation, that is the centre that Overpass calculates. The 16 to 232 m above were measured this way.
*   **300 m** is between the largest real distance that we measured (232 m) and the next one (27.8 km).
*   **The order** of groups is always relations, lines, points, and then by OSM number. The same answer therefore always gives the same groups. Only pitches keep the order that they have in their relation.
*   **A joined climb keeps all its records.** If a line says 5.5 and its bottom point 5.6, both grades stay available, as [Phase 0b](phase-0b-data-types-grades-topo.md#records-and-sources) requires. Pitches are part of the relation's record, and not records of their own.

### Which area contains a climb

An area contains a climb or another area in two cases:

1.  A relation of the area contains one of its objects.
2.  A line of the area has one of its points as a vertex.

An area never contains itself, which rule 6 would otherwise cause in 20 cases. A climb without an area is stored and reported. The import does not guess the nearest crag: for the 21 climbs here it is 100 m to 1.4 km away, and it may be the wrong one.

In this phase, the links between areas and climbs are not stored. They follow from `osm_member` and `node_ids`, and only the report uses them. Since [Phase 1c](phase-1c-read-api.md#how-the-tree-is-made), both imports combine them with those of OpenBeta, and store the result in the table [`tree_link`](phase-1c-read-api.md#the-table-tree_link).

### How IDs stay the same

An ID is a UUID that PostgreSQL creates ([`uuidv7()`](https://www.postgresql.org/docs/18/functions-uuid.html)). It says nothing about the source.

For each group, the import goes through these steps. It finishes one step for all groups before the next step starts, in the fixed order above, and gives each ID to only one group:

1.  The group's main object is the main object of an ID: the group keeps this ID.
2.  An object of the group was a part of an ID that has no main object any more: the group takes this ID. Objects that are a top now, or were one in the last import, don't count.
3.  A part of the group is the main object of an ID: the group takes this ID.
4.  Otherwise, the group gets a new ID.

If several IDs fit in one step, the lowest one wins. A climb never takes the ID of an area, and an area never the ID of a climb.

Step 2 comes before step 3, because the last import used the ID in step 2 for this climb. The ID in step 3 may be an older one that already leads to another climb.

**The links after the import:**

*   The group's main object is the main object of the ID. All other objects of the group are parts, also a former main object.
*   Links of objects in the answer are replaced by the new ones. Links of missing objects stay.
*   An ID that no group received keeps its main object. If that object is now a part of another climb, the old ID is another name for that climb, and an old tick still finds it.
*   If an object changes from a climb to an area, its old link is removed. The old ID goes to a remaining part of the climb (step 2), and is reported if there is none.

**What this does in practice:**

| What a mapper does | Result |
|---|---|
| Nothing. Two climbs share a top or a pitch. | Both keep their IDs. |
| Moves a bottom point from one line to another | Both climbs keep their IDs. |
| Draws a line through a point that has an ID | The line takes the ID. |
| Deletes this line, or replaces it with a new one through the same point | The point, or the new line, takes the ID. |
| Draws a different climb to the top of a deleted one, or one that starts there | The new climb gets a new ID. |
| Changes a line from a climb to an area, and keeps its bottom point as a climb | The point takes the ID. |
| Deletes a relation and keeps its pitches | The pitch with the lowest OSM number takes the ID. The others get their old IDs back if they had one, and new ones otherwise. |
| Replaces a relation with a new one that has the same pitches | The new relation takes the ID, also if a pitch had an ID of its own before. |
| Connects two climbs by mistake, and separates them later | While connected, the ID of the main object counts, and the other ID leads to it. Afterwards, both have their old IDs again. |
| Deletes an object and restores it | It has its old ID. |
| Deletes a climb and draws a new one without a shared point | **A new ID,** until step 16. The report lists missing climbs next to new ones. |
| Swaps the names of two points | **The IDs stay with the points,** so they now stand for the other climb. See [Risks](#risks--mitigations). |

### When an object is gone

The object gets `missing_since` and stays, with its links. If it comes back, the mark is removed. A climb is missing if all its objects are missing. Step 8 decides how a screen shows such a climb.

"Gone" means that a stored object is not in the answer, although its position is inside the box of the region, or the last import of the region had it. This also covers objects that lost their climbing tags. The second condition is for an object that crosses the edge of the box, with its centre outside. All 1,804 objects of Red River Gorge have their centre inside.

The last import had an object if its `synced_at` is the time of the data of that import. This is safe while there is only one region. With a second one, two regions can have data of the same time, and then an import could mark objects of the other region: `osm_object` needs a column for the region first. The [matching with OpenBeta](phase-1b-openbeta-import.md) selects its objects in the same way.

**Changed on 2026-12-26:** `osm_object` has this column, and an import looks only for objects of its own region ([Phase 1f](phase-1f-topo-viewer.md#two-regions)). The two conditions above are gone.

### When the import stops

| Check | Why |
|---|---|
| The answer has a `remark`, no `osm3s` time, or is not complete JSON | It was cut off |
| The answer has no objects | On a first import, no other check would notice |
| The data is older than the last import of the region. The same time is allowed. | A slow mirror would undo newer edits |
| More than 10% of the region's objects are newly gone, and more than 20 objects. Objects that are already marked don't count, neither as gone nor in the total. | More likely a fault than a real change |

All changes are in one transaction, so a failure at any point changes nothing.

The answer is saved before it is checked, and the import prints the path when it stops. After a look at the report, `--accept-missing --file <path>` accepts exactly the data that the report describes. A first import, or a region with 20 objects or fewer, passes the last check in every case: compare its counts by hand.

### The report

The import prints the report to the terminal. If the last check stops the import, the report is complete too: the import goes through all steps, and then takes everything back.

*   the region, the time of the data and the path of the saved answer,

*   objects: read, new, changed (another `version`), newly gone, and back again (no longer missing),
*   objects without a position, which are skipped,
*   climbs and areas, with the number of groups for each joining rule,
*   every join of two areas by rule 7, with its distance,
*   points on the line of a climb that do not fit exactly one climb (rule 5), and tops on no line (rule 4),
*   climbs without an area,
*   IDs: kept, taken over, new, those that now lead to another climb, and those that lost their object because it changed from a climb to an area or back,
*   newly missing climbs, next to new climbs with the same name,
*   grades, lengths, bolts, pitch counts and topo lines that can't be read, also those of pitches and anchors,
*   the memory before and after building all records.

### The query

```text
[out:json][timeout:90][bbox:37.5,-83.95,38.0,-83.4];
nwr["climbing"~"^(area|crag|boulder|route|route_bottom|route_top)$"];
out meta center;
```

*   Lines arrive with the IDs of their vertices, and relations with their members. Vertices without a climbing tag have no position, so distances use the centre.
*   The import sends one query, and tries it again a few times if the server has a [temporary error](#the-request). There is no fallback to another server. `--file` imports an answer from elsewhere.

### When to change to Geofabrik

Use a [Geofabrik](https://download.geofabrik.de/) extract when we import a whole state or more, or when Overpass no longer answers our query in one request.

The rest of the import stays, because it needs only a list of OSM objects. The change needs a reader for the PBF format, a calculation of the centres, and its own check that the data is complete.

### The database

[`postgis/postgis:18-3.7-alpine`](https://hub.docker.com/r/postgis/postgis) in Docker, pinned by digest. PostgreSQL 18 is the first version with `uuidv7()`. The image's page recommends the Debian variant for new users. We use the Alpine one, because it is the one that we tried.

It listens only on `127.0.0.1` and is limited to 512 MB of memory. Its data is in a Docker volume at `/var/lib/postgresql`. Images before PostgreSQL 18 used `/var/lib/postgresql/data`: with that path, the data would be lost together with the container.

Until step 16, the database can be deleted and imported again, which creates new IDs. **It needs backups before anyone stores a tick, or before our IDs reach a phone in a region pack** (step 11). **Added on 2026-12-31:** [`db:backup` and `db:restore`](phase-2a-region-packs.md#backups) save and restore it. The [notes for later steps](#notes-for-later-steps) go into the build plan.

### What we have already tried

With throwaway scripts and containers, and the real data:

| What | Result |
|---|---|
| Memory of the container | 25 MB idle, 42 MB after the import |
| Loading 1,804 objects and creating 1,607 IDs for the climbs | About 0.12 s |
| Importing the same data again | 0.08 s, with the same 1,607 IDs |
| Storage for the region | 1.5 MB with indexes, in a 17 MB database. The tables were an earlier version. |
| The joining rules on both regions | Red River Gorge: 1,607 climbs and 169 areas. Shawangunks: 47 climbs, 30 areas, and 14 tops on no line. |
| The ID steps on every row of the table in [How IDs stay the same](#how-ids-stay-the-same) | As written there |
| The ID steps on 24,000 random imports, each repeated at once | The repetition changed no ID and no link. No ID was used twice. |
| The [SQL](#the-sql) with `sqlx` 0.9.1, and a transaction that is dropped | Works. The tests compile without a database. |
| The [container](#the-container-and-the-scripts), stopped, started, and created again with the same volume | The data is still there |

**Tried on 2026-12-24 with the finished import:** the rules as Rust code, IDs for areas, and the memory of the records. The counts are those of [the table above](#what-osm-has-for-red-river-gorge), and a second import kept all 1,776 IDs. The [measurements](../research/osm-openbeta-data-coverage.md#memory-and-storage) are with the other data.

### How it is tested

| Kind | What it checks |
|---|---|
| Joining rules (no database) | Real objects from the Shawangunks, Quebec and Red River Gorge, plus made-up ones for shared points |
| IDs (no database) | Every row of the table in [How IDs stay the same](#how-ids-stay-the-same), and random imports |
| Storing (with a database) | Import twice; edited, missing and returned objects; an interrupted import |
| Bad answers | Each row of [When the import stops](#when-the-import-stops). The database must be unchanged. |
| The whole region | By hand, with the real server. The author compares the report with [the table above](#what-osm-has-for-red-river-gorge). |

The [list of cases](#test-cases) is in the implementation plan. Tests with a database run in CI in their own job. They are separate from `check:rust`, so that nobody needs Docker to check the rest. No automated test calls Overpass.

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| Two different climbs or areas are joined | The report lists every join by distance, and the number of joins for each rule | Rules 1 and 3 need a shared object. Rules 2 and 6 need a shared object and names that don't differ. Rule 7 needs the same name, a short distance and a single match. In the 45 real cases that we have seen, no names differ. If the objects are separated in OSM or a rule is corrected, a climb that had its own ID gets it back. |
| A replaced climb gets a new ID, and its ticks would stay with the old one | The report lists missing climbs next to new ones | Accepted until step 16, because no ticks exist before |
| A mapper swaps the names of two climbs, and their ticks would show the wrong climb | Not detected | Accepted until step 16. Half of the routes are [within 2.9 m of the next one](phase-0b-data-types-grades-topo.md#what-climbers-need-to-know), so a wrong order is plausible. We don't know how often it is corrected this way. |
| The 300 m fit Red River Gorge but not other areas | Report of the next region | It is a named constant with a comment on how it was measured |
| Overpass changes or blocks us | The import fails with the server's answer | One query per import. A saved answer can be imported with `--file`. Geofabrik is the alternative source. |
| Development needs too much memory next to the database | The import prints its own memory. The memory of the whole computer is not measured. | The container is limited to 512 MB and used 42 MB. `db:stop` ends it. |
| Text from OSM contains something harmful | Not detected | Anyone can edit OSM, so tags are untrusted. They reach the database only as bound parameters, and [the report](#the-report) prints control characters escaped. Screens must treat them as plain text. |
| Someone else reads or changes the database | Not detected | It is reachable only from the development computer, so its password is not secret. It holds only public data. A server needs its own password. |
| A copy of the database is passed on without its license | Not detected | The [README](../../README.md) says that it is ODbL and what the attribution must be. So do comments on the tables, which a dump contains. |
| A larger region is too much for Overpass or for memory | Time of the query and the memory in the report | See [When to change to Geofabrik](#when-to-change-to-geofabrik) |

## Alternatives Considered

### Alternative A: Calculate the ID from the OSM ID (UUIDv5)

*   **Pros**: A new database gives the same IDs, without a backup.
*   **Cons**: The ID changes as soon as the climb gets another main object, for example when a mapper draws a line through its point.
*   **Reason for Rejection**: Surviving such changes is the reason for having our own IDs.

### Alternative B: Store finished `RouteRecord`s as JSON

*   **Pros**: Reading is simpler.
*   **Cons**: `beta-core` would need `serde` and a versioned format. After each parser change, everything would have to be calculated again.
*   **Reason for Rejection**: One copy can't contradict itself. We assume that reading tags is fast enough, and step 7 can add a cache if it is not.

### Alternative C: Start with Geofabrik

*   **Pros**: No dependence on a shared public server, and no limits.
*   **Cons**: Downloads all of Kentucky for 1,804 objects, and needs a reader for the PBF format.
*   **Reason for Rejection**: Overpass answers in 2 seconds.

### Alternative D: `osm2pgsql` or `imposm`

*   **Pros**: [`osm2pgsql`](https://osm2pgsql.org/) and [`imposm`](https://imposm.org/) already load OSM into PostGIS.
*   **Cons**: Made for drawing maps. They know nothing about joining climbs, permanent IDs or missing objects, and add a program to install.
*   **Reason for Rejection**: We would still have to write the joining and the IDs.

### Alternative E: SQLite instead of PostGIS

*   **Pros**: No server and no Docker.
*   **Cons**: The backend in step 7 needs a server database, with several users and searches by position.
*   **Reason for Rejection**: We would change databases two steps later.

### Alternative F: Join everything by name and distance

*   **Pros**: One simple rule.
*   **Cons**: A line can be far longer than any safe distance, and unnamed points could never be joined.
*   **Reason for Rejection**: Shared points are better evidence, and OSM already has them.

### Alternative G: Every object keeps its ID, and IDs are merged when they meet

*   **Pros**: The oldest ID survives when a mapper connects two climbs.
*   **Cons**: A top that two climbs share belongs to both IDs, so the next import would merge the climbs although nothing changed. A merge that was a mistake could not be undone.
*   **Reason for Rejection**: Only the main object says which climb an ID stands for.

### Alternative H: Join a top that is on no line by name and distance

*   **Pros**: 4 of the 14 loose tops in the Shawangunks have a climb with the same name within 23 m.
*   **Cons**: Needs a second distance, measured on 4 cases in a region that this phase does not import.
*   **Reason for Rejection**: Rule 4 stores and reports these tops, so nothing is lost. The rule can be added with the first region that needs it.

## Detailed Implementation Plan

### Order of work

1.  **Joining rules** (files 1 to 7). `check:rust` passes, with the join tests.
2.  **Database** (files 8 to 14). `db:start` and `test:db` pass on the development computer and in CI, with one test that applies the migration.
3.  **Import** (files 15 to 19, and the rest of files 10, 11 and 13). All [test cases](#test-cases) pass.
4.  **Real run and documentation:** import Red River Gorge, measure, and write it down (files 20 to 25).

Before step 1, check for new versions of the tools, as the [README](../../README.md#update-the-tools) asks at the start of a phase. Commit after each step. All commands run from `app/`.

### Target Files to Create/Modify

#### Step 1: Joining rules

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/source.rs` | Modify | `OsmKind` also derives `PartialOrd`, `Ord` and `Hash`, so that it can be in the key of a map. The derived order is node, way, relation. The order of groups is the reverse, so `osm_join.rs` sorts by `(Reverse(kind), id)`. |
| 2 | `crates/beta-core/src/osm_join.rs` | Create | The [types and functions](#the-join) for the joining rules, with the 300 m as a constant |
| 3 | `crates/beta-core/src/lib.rs` | Modify | `pub mod osm_join;` |
| 4 | `crates/beta-core/tests/osm_join.rs` | Create | The [cases for joining](#test-cases). Has its own small loader for the saved answers, with `serde_json`. The loader in `real_records.rs` stays, because it tests `osm::read` without the join. |
| 5 | `fixtures/osm/shawangunks.json`, `fixtures/osm/red-river-gorge-areas.json` | Create | The [real objects](#test-data), fetched by ID and without mapper data, as `fixtures/README.md` describes |
| 6 | `fixtures/README.md` | Modify | The new files, and the date when they were fetched |
| 7 | `.claude/rules/data-licensing.md` | Modify | Adds `crates/beta-core/src/osm_join.rs` to the paths |

`osm.rs` does not change. `coverage:rust` includes `osm_join.rs`, because its ignore pattern does not name it. That is intended: these rules decide what a climb is.

#### Step 2: Database

| # | File | Action | What |
|---|---|---|---|
| 8 | `crates/beta-ingest/migrations/0001_osm.sql` | Create | [The SQL](#the-sql) |
| 9 | `crates/beta-ingest/Cargo.toml`, `Cargo.lock` | Modify | The [dependencies](#dependencies). The description no longer says "stub". `beta-core` gets no new dependency. |
| 10 | `crates/beta-ingest/src/lib.rs` | Create | Empty in step 2. In step 3, it declares the modules of files 15 to 18, so that the tests can use them. |
| 11 | `crates/beta-ingest/tests/import.rs`, `tests/import.json` | Create | The tests with a database. In step 2: the migration. In step 3, with `tests/import.json`, a small [made-up answer](#test-data): the [cases for storing and stopping](#test-cases). |
| 12 | `app/scripts/db.mjs` | Create | Starts and stops [the container](#the-container-and-the-scripts), in the style of `build-wasm.mjs` |
| 13 | `app/package.json` | Modify | `config.postgisImage`, `db:start`, `db:stop` and `test:db`. In step 3: `import:osm`. |
| 14 | `.github/workflows/ci.yml` | Modify | [A `database` job](#ci) |

#### Step 3: Import

| # | File | Action | What |
|---|---|---|---|
| 15 | `crates/beta-ingest/src/overpass.rs` | Create | The regions with their boxes, the query, [the request](#the-request), and reading the answer with the two checks that need no database: a cut-off answer, and no objects. The names and IDs of mappers are not in its types. |
| 16 | `crates/beta-ingest/src/ids.rs` | Create | [`plan`](#the-ids), which follows [How IDs stay the same](#how-ids-stay-the-same) |
| 17 | `crates/beta-ingest/src/store.rs` | Create | [Reads and writes the tables](#storing) in one transaction, with the two checks that need the database: older data, and too many objects gone |
| 18 | `crates/beta-ingest/src/report.rs` | Create | [The report](#the-report) as a struct with a public field for each line, which prints itself. Escapes the characters for which `char::is_control` is true, and no others, so that "Été" stays readable. The count of unreadable values follows `unreadable` in `real_records.rs`. |
| 19 | `crates/beta-ingest/src/main.rs` | Modify | [The command](#the-command) |

#### Step 4: Real run and documentation

| # | File | Action | What |
|---|---|---|---|
| 20 | `README.md` | Modify | Docker in the table of tools. The commands `db:start`, `db:stop`, `import:osm` and `test:db`. The database is ODbL, with its attribution. `coverage:rust` also covers the joining rules. |
| 21 | `CLAUDE.md` | Modify | The same commands, and the same description of `coverage:rust`. `beta-ingest` is a stub only for OpenBeta. |
| 22 | [`docs/FEATURES.md`](../FEATURES.md#4-architecture-overview) | Modify | §4: the ingest crate is no longer a stub. [§5](../FEATURES.md#5-core-data-model-sketch): the tables, and that IDs follow the main object. |
| 23 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | The [notes for later steps](#notes-for-later-steps) |
| 24 | [`docs/research/osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements of this phase: memory, storage, and how areas and tops are mapped |
| 25 | [`docs/research/import-storage-and-sync-notes.md`](../research/import-storage-and-sync-notes.md) | Modify | The points for step 5 are decided: lookup from source to ID, `missing_since`, and numbered migrations as the schema version. The guard against loops moves to step 7. The status line no longer says that nothing is decided. |

### Component details

#### The join

In `osm_join.rs`. It has its own input type, because `OsmObject` contains its members as whole objects and needs the parents, which only the join can find.

All new types derive at least `Clone`, `Debug` and `PartialEq`. `What` also derives `Copy` and `Eq`.

```rust
pub type OsmId = (OsmKind, u64);

/// One object of an answer, as OSM has it.
pub struct OsmElement {
    pub kind: OsmKind,
    pub id: u64,
    pub version: u32,
    /// For a way or a relation, the centre.
    pub latitude: f64,
    pub longitude: f64,
    pub tags: BTreeMap<String, String>,
    /// For a way, its vertices.
    pub nodes: Vec<u64>,
    /// For a relation, its members in their order.
    pub members: Vec<OsmId>,
}

pub enum What { Route, Area }

/// Why an object is a part of a group.
pub enum Why { Pitch, PointOnLine, Top, AreaInRelation, AreaNearby { metres: f64 } }

pub struct Group {
    pub what: What,
    pub main: OsmId,
    pub parts: Vec<(OsmId, Why)>,
    /// The main objects of the areas that contain it. Never its own.
    pub areas: Vec<OsmId>,
}

pub struct Joined {
    /// Relations, ways, nodes, and then by number.
    pub groups: Vec<Group>,
    pub loose_tops: Vec<OsmId>,
    /// Points on the line of a climb that do not fit exactly one climb.
    pub kept_apart: Vec<OsmId>,
}

pub fn join(elements: &BTreeMap<OsmId, OsmElement>) -> Joined;

/// The objects of a group as `osm::read` expects them: the main object with its
/// pitches as `members`, in the order of the relation, then every other part.
/// All have the group's `parents`.
pub fn objects(group: &Group, elements: &BTreeMap<OsmId, OsmElement>) -> Vec<OsmObject>;

/// Two names are the same if this is equal. The report uses it too.
pub fn comparable_name(name: &str) -> Option<String>;
```

*   Members that are not in the answer do not join, such as a path in a relation. If one is a line, `objects` sets `has_unread_lines`, because it [could be a pitch](phase-0b-data-types-grades-topo.md#fields).
*   The distance is the great-circle distance with an Earth radius of 6,371 km.
*   For names, letters and digits are those of `char::is_alphanumeric`, and case is ignored with `str::to_lowercase`.

#### The SQL

```sql
-- A new database does not have the extension, also not in this image.
CREATE EXTENSION IF NOT EXISTS postgis;

CREATE TABLE import_run (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    region      text NOT NULL,
    data_time   timestamptz NOT NULL,
    imported_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE osm_object (
    kind          text NOT NULL CHECK (kind IN ('node', 'way', 'relation')),
    osm_id        bigint NOT NULL,
    version       integer NOT NULL,
    edited_at     timestamptz NOT NULL,
    tags          jsonb NOT NULL,
    place         geometry(Point, 4326) NOT NULL,
    node_ids      bigint[] NOT NULL,
    synced_at     timestamptz NOT NULL,
    missing_since timestamptz,
    PRIMARY KEY (kind, osm_id)
);
CREATE INDEX osm_object_place ON osm_object USING gist (place);

-- A member can be an object that is not in osm_object, so there is no foreign key.
CREATE TABLE osm_member (
    relation_id bigint NOT NULL,
    position    integer NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('node', 'way', 'relation')),
    osm_id      bigint NOT NULL,
    role        text NOT NULL,
    PRIMARY KEY (relation_id, position)
);

CREATE TABLE climbing_id (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    what       text NOT NULL CHECK (what IN ('route', 'area')),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE source_link (
    source  text NOT NULL,
    id      uuid NOT NULL REFERENCES climbing_id,
    is_main boolean NOT NULL,
    PRIMARY KEY (source, id)
);
CREATE UNIQUE INDEX source_link_main_source ON source_link (source) WHERE is_main;
CREATE UNIQUE INDEX source_link_main_id ON source_link (id) WHERE is_main;
```

A second migration, `0002_license.sql`, adds a comment with the license and the attribution to `osm_object` and `osm_member`. A dump contains it, so a copy of the data names its license.

The import applies the migrations when it starts, with `sqlx::migrate!`. A stored migration is never edited later. A change is a new file. `build.rs` tells Cargo to build again when a file is added, because it does not notice that by itself.

#### Dependencies

```toml
sqlx = { version = "0.9", default-features = false, features = ["postgres", "runtime-tokio", "macros", "migrate", "json"] }
tokio = { version = "1", features = ["macros", "rt"] }
ureq = "3"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

*   **Queries** use `sqlx::query`, never the checked macro `sqlx::query!`, which needs a database or saved query data to compile. `check:rust` must work without either.
*   **Times and UUIDs** cross as text, with casts in SQL (`$1::text::timestamptz`, `id::text`). `beta-core` needs `synced_at` as UTC text, and no date or UUID crate is needed.
*   **No TLS for the database,** because it is on the same computer.
*   **`ureq` blocks,** so the download and its checks end before the `tokio` runtime starts.

#### The request

*   `POST https://overpass-api.de/api/interpreter`, with the query in the form field `data`, `User-Agent: beta-bank-ingest/<version>`, and a limit of 120 seconds for the whole request.
*   HTTP 429, 502, 503 and 504, connection errors and timeouts are tried again up to 3 times, after 15, 30 and 60 seconds. Every other status except 200 fails at once.
*   `http_status_as_error(false)`, so that an error can show the server's text.
*   The delays are a parameter of the function, so that a test can use a local server and no delay.
*   The answer is saved as `target/osm/<region>-<seconds since 1970>.json` before it is checked, and the import prints the absolute path. `target/` is not in git. The file contains the names of mappers, so it must not be passed on.

#### Reading the answer

```rust
pub struct Region { pub name: &'static str, pub south: f64, pub west: f64, pub north: f64, pub east: f64 }

pub struct Answer {
    /// `osm3s.timestamp_osm_base`, UTC.
    pub data_time: String,
    pub elements: BTreeMap<OsmId, OsmElement>,
    /// What the tables need, but the join does not.
    pub details: BTreeMap<OsmId, Details>,
    pub without_position: Vec<OsmId>,
}

pub struct Details {
    pub edited_at: String,
    /// For a relation, one role for each member.
    pub roles: Vec<String>,
}

pub type Error = Box<dyn std::error::Error + Send + Sync>;

pub fn fetch(region: &Region, url: &str, delays: &[Duration]) -> Result<String, Error>;
pub fn read(text: &str) -> Result<Answer, Error>;
```

*   An object without a position is left out of `elements`, stored nowhere, and reported. If it is already in the database, it does not count as gone. We have not seen one, but a relation that contains only relations may come without a centre.

#### The IDs

```rust
/// One row of `source_link`, with what the import knows about its object.
pub struct Link {
    pub object: OsmId,
    pub id: String,
    pub what: What,
    pub is_main: bool,
    /// `missing_since` is set.
    pub is_missing: bool,
    /// An object can be neither missing nor in the answer.
    pub is_in_answer: bool,
    /// The object was a `route_top` when this link was made.
    pub was_top: bool,
}

pub enum Assigned { Kept(String), TakenOver(String), New }

pub enum LinkId {
    Known(String),
    /// The new ID of the group with this index.
    New(usize),
}

pub struct Plan {
    /// One result for each group, in the same order.
    pub assigned: Vec<Assigned>,
    /// All links after the import. They replace the ones that were given.
    pub links: Vec<(OsmId, LinkId, bool)>,
    /// IDs whose object changed from a climb to an area, or back.
    pub without_object: Vec<String>,
}

pub fn plan(groups: &[Group], links: &[Link]) -> Plan;
```

`plan` returns all links and not only the IDs, so that the tests check the same rules that the import uses. It follows "The links after the import" in [How IDs stay the same](#how-ids-stay-the-same):

1.  Start with the given links.
2.  Remove the links of every object in the answer. Keep one exception: the main link of an ID that no group received, unless the object is now in a group with another `What`.
3.  Links of all other objects to an ID that a group received become part links.
4.  Add the links of all groups.

An object can be neither missing nor in the answer, for example one without a position. Its links stay, so that it has its ID when it returns. An earlier version of this design would have removed them.

An ID "has no main object any more" if the object of its `is_main` link is missing, or is now in a group with another `What`. A part is a top now if its `Why` is `Top`. `was_top` comes from the stored tags, so `source_link` needs no column for it.

#### Storing

```rust
pub enum Outcome { Imported(Report), TooManyGone(Report) }

/// Begins a transaction, calls `write`, and commits, or takes everything back.
pub async fn import(pool: &PgPool, region: &Region, answer: &Answer, accept_missing: bool) -> Result<Outcome, Error>;

/// Steps 1 to 8, without the commit.
pub async fn write(tx: &mut Transaction<'_, Postgres>, region: &Region, answer: &Answer) -> Result<Report, Error>;
```

`write` does this, in this order:

1.  Get a lock (`pg_advisory_xact_lock(1)`), so that two imports can't run at the same time.
2.  Compare the time of the data with the last `import_run` of the region. If it is older, fail.
3.  Find the stored objects that are in the box (`place && ST_MakeEnvelope(...)`) or were in the last import, and are not in the answer. Note in the report if there are too many, and continue.
4.  Read the stored versions and marks of the objects in the answer, to count new, changed and returned objects. Load the links that step 6 needs, because `was_top` is in the old tags. Then insert or update all objects of the answer, and clear their `missing_since`. Replace the `osm_member` rows of its relations. `synced_at` changes for every object in the answer, also if its version did not change.
5.  Set `missing_since` for the objects found in step 3, to the time of the data. Marked objects keep their first time.
6.  Call `join` and `plan`, with the links of all objects that are in the answer, gone or in the box, and all other links of the same IDs. The query joins `source_link` with `osm_object` on `'osm/' || kind || '/' || osm_id`, so no parser for the text form is needed.
7.  Create the new IDs. Delete the links that were loaded, and insert those of the `Plan`.
8.  Insert the `import_run`, and build the records for the report, as one list of `RouteRecord`s and one of `AreaRecord`s.

`import` commits, unless too many objects are gone and `accept_missing` is false. Numbers are converted to the signed types of PostgreSQL with `try_from`, and a number that does not fit fails the import.

#### The command

```text
beta-ingest osm <region> [--file <answer>] [--accept-missing]
```

*   The arguments are read by hand from `std::env::args`. The only region is `red-river-gorge`. An unknown region or option prints the usage. A relative path for `--file` starts at the root of the repository, because `db.mjs` runs the command there.
*   `DATABASE_URL` is the address of the database. If it is missing or the database does not answer, the error names `npm run db:start`.
*   Exit code 0: imported. 1: stopped by a check, or failed. 2: wrong arguments.
*   The memory is `VmRSS` from `/proc/self/status`, before the records are built, and after, while all of them are still in memory. On other systems than Linux, the report leaves it out.

#### The container and the scripts

`db.mjs start` runs this, with the image from `config.postgisImage`:

```sh
docker run --detach --name beta-bank-db --memory 512m \
  --publish 127.0.0.1:5432:5432 \
  --volume beta-bank-db:/var/lib/postgresql \
  --env POSTGRES_PASSWORD=local --env POSTGRES_DB=beta_bank \
  postgis/postgis:18-3.7-alpine@sha256:ff98c115b17f2291395442fc1f376e20591a3e64f3c10758624532c4f2e2d7a6
```

*   If the container exists, it runs `docker start beta-bank-db` instead.
*   It then waits up to 60 seconds for `docker exec beta-bank-db pg_isready -h 127.0.0.1 -U postgres -d beta_bank`. The address matters: while the image sets itself up, it answers only on its socket.
*   `db.mjs stop` runs `docker stop beta-bank-db`. The container and the volume stay.
*   `db.mjs run <command>` runs a command from the root of the repository. It sets `DATABASE_URL` to `postgres://postgres:local@127.0.0.1:5432/beta_bank` unless it is already set, and it ends with the exit code of the command. No `.env` file is used.
*   One container does not need `docker compose`.

```json
"db:start": "node scripts/db.mjs start",
"db:stop": "node scripts/db.mjs stop",
"import:osm": "node scripts/db.mjs run cargo run -p beta-ingest --locked -- osm",
"test:db": "node scripts/db.mjs run cargo test -p beta-ingest --locked -- --ignored --test-threads=2"
```

Two tests at a time, because each one loads PostGIS into a new database. Four at once [need more than 512 MB](../research/osm-openbeta-data-coverage.md#memory-and-storage).

To change the image later, change the digest, remove the container by hand and start again. The volume stays.

#### CI

The job uses `db:start` and not a service of GitHub Actions, so that the digest is only in `package.json`. The actions are pinned to the same commits as in the `rust` job.

```yaml
  database:
    runs-on: ubuntu-24.04
    timeout-minutes: 20
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version-file: app/.nvmrc
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
      - run: npm run db:start
      - run: npm run test:db
```

### Test cases

**Joining** (`crates/beta-core/tests/osm_join.rs`). The names stand for the [real objects](#test-data). Each case loads only its own objects by ID, because the files also contain others.

| Rule | Case | Expected |
|---|---|---|
| 1 | Fantasme | 1 climb with 2 pitches. `objects` returns 1 object with 2 members. Its record has a length of 45 m and pitches of 30 m and 15 m. |
| 1 | Made up: a relation with one pitch in the answer, and a line that is not | The longest pitch is unknown and the length is not of the whole route, unless `climbing:pitches` is 1 |
| 1, 2 | Made up: a point with a grade but no name, where two pitches of one relation meet | It fits one climb, so it is a part of it |
| 2, 3 | Sixish | 1 climb with 2 parts and 2 records with a grade |
| 2 | Made up: a point on the lines of two climbs. Once with the name of one, once without a name. | With the name: a part of the climb with this name. Without: its own climb, and in `kept_apart`. |
| 2 | Made up: a point and a line with different names | 2 climbs, and the point is in `kept_apart` |
| 3 | Yum Yum Yab Yum (variation), whose top has no name | 1 climb with 1 part |
| 3 | Made up: a top on the lines of two climbs | A part of both |
| 4 | The Last Will Be First, 17 m from a climb with the same name | 1 climb, and the top is in `loose_tops` |
| 5 | Creep Show, 45 m apart | 2 climbs |
| 6 | Ash Branch, The Great Wall | 1 area each, which does not contain itself |
| 6 | Midnight Surf | 1 area that contains 3 climbs |
| 6 | Cascade and Cascade Été: different names | 2 areas. Cascade Été contains Cascade. |
| 7 | Fortress Wall (16 m), Coffin Ridge (232 m) | 1 area each. The main objects are the relation and the line. |
| 7 | Backside (27.8 km) | 2 areas |
| 7 | Made up: 299 m, 301 m, and a third area with the same name | Joined, not joined, not joined |
| Areas | Moots Madness, a point on the line of the crag Hideout | The climb is in Hideout |
| Names | "Sam's Boy Toy" and "Sams Boy Toy"; "Été" and "Ete"; two missing names; "???" and "!!!" | The same; not the same; not the same; not the same |
| Order | Made up: a point, a line and two relations | The groups are the relations by number, the line, the point |

**IDs** (in `ids.rs`, without a database): each row of the table in [How IDs stay the same](#how-ids-stay-the-same), and these:

*   Each case is imported twice, and the second import changes nothing.
*   A point with its own ID becomes part of a line that has another ID. The line is replaced by a new one through the same point: the new line takes the ID of the old line. The same with a relation and its pitches.
*   A group with several IDs takes the lowest.
*   A climb that becomes an area gets a new ID. If a part of it is still a climb, the part takes the old ID.
*   A point that was the top of a deleted climb, and is now the start of another one, gets a new ID.
*   An object that is neither missing nor in the answer keeps its ID.
*   2,500 sequences of 4 random answers, with the generator of `random_text.rs` and a fixed start value: no ID is used twice, and importing each answer a second time gives only `Kept` and the same links.

**Storing and stopping** (`crates/beta-ingest/tests/import.rs`). Each test gets its own database from `#[sqlx::test]`, with the migrations applied and no rows. It has `#[ignore = "needs a database"]`, so `check:rust` compiles it but does not run it.

| Case | Expected |
|---|---|
| Only the migrations | No error, and the five tables exist and are empty. The tables with OSM data name their license. |
| Import `import.json` twice | The same IDs and links. Nothing is new or gone. |
| A new version of an object, with another tag | The new tags, and the same ID |
| An object is gone, stays gone, and returns | `missing_since` is set, keeps its first time, and is empty again. The ID is the same. |
| A line with its centre outside the box is replaced by one through the same point, and another one is deleted | The old lines are marked, the new line takes the ID, and the deleted climb is reported |
| The top of a deleted climb becomes the start of another one | A new ID |
| A line replaces a point, two climbs are connected and separated | The links in the database are as in [How IDs stay the same](#how-ids-stay-the-same) |
| `write` runs to its end, and the transaction is dropped without a commit | The database is unchanged |
| A `remark`, no `osm3s` time, half of the text, no objects | Each stops, and the database is unchanged |
| Older data, the same time | Stops; passes |
| Of 100 objects, 20 are gone. Of 200, 20 or 21. Of 220, 22 or 23. | Passes; passes, stops; passes, stops. A stop gives a full report, and the database is unchanged. |
| The same with `--accept-missing`, and then another import | Passes, and the next import passes without the option |
| An object has no position | It is skipped and reported. If it was stored before, it is not marked as gone. |
| A name contains control characters | The printed report shows them escaped |
| The answer contains `user`, `uid` and `changeset` | They are in no table |

**The request** (in `overpass.rs`, with a local server): a 502 and then a good answer passes; four 502 fail and show the server's text; a 400 fails at once.

### Test data

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).

| File in `fixtures/` | Objects |
|---|---|
| `osm/quebec.json` (exists) | Fantasme (relation 22983527, ways 1592390282 and 1592390281) |
| `osm/single-cases.json` (exists) | Cascade (way 867765399), Cascade Été (relation 11864923), and the top of The Last Will Be First (10937117028) |
| `osm/shawangunks.json` | Sixish (way 1424649043, node 11875610988, top 13094894863); Yum Yum Yab Yum (variation) (way 1169773383, top 10876889770); the bottom of The Last Will Be First (node 10937117017) |
| `osm/red-river-gorge-areas.json` | Ash Branch (relation 22867492, way 1341148984); The Great Wall (relation 23147509, way 373888468); Midnight Surf (relation 22532884, way 652159296, nodes 14442275644, 14453603267 and 14453603269); Fortress Wall (relation 22867478, way 275859874); Coffin Ridge (way 377735310, node 13207378155); Backside (relation 21778182, node 13204853073); Creep Show (nodes 14453603266 and 14453603268); Moots Madness (node 3773189718) and Hideout (way 373888471) |
| `crates/beta-ingest/tests/import.json` | Made up, so it is not in `fixtures/` and is under the MIT license of the code. All positions are in the box of Red River Gorge. One relation with two pitches, two lines that share a top, one line with a bottom point, one crag relation that contains them, and mapper data that must be ignored. The test adds more points for the cases with 100 to 220 objects. |

Cascade Été contains the way of Cascade in the saved file. If the real objects have changed when they are fetched, choose others that show the same case, and correct this table.

### Verification Plan

| Check | Expected result |
|---|---|
| `npm run check:rust`, `coverage:rust`, `wasm`, `test:wasm` | Pass, without a database. The `.wasm` file is at most 1 KB larger than on `main` before step 1, because nothing new is exported. |
| `npm run lint` | Passes with the changed `package.json` and the new script |
| `npm run test:db`, on the development computer and in CI | All cases for storing and stopping pass |
| Import Red River Gorge into an empty database | About 1,607 climbs and 169 areas. The author compares the report with [the table](#what-osm-has-for-red-river-gorge) and explains every difference. |
| Import the saved answer of this run again with `--file` | All IDs are kept. Nothing is new, changed or newly gone. |
| `cargo tree -p beta-core -e normal` | No new dependencies |
| Memory of all records (from the report), storage (`pg_database_size` and `pg_total_relation_size`) | Written into file 24 |
| The agent [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) on files 5, 15, 17 and 20 | No open problems |

### Notes for later steps

File 23 adds these to the build plan:

| Step | Note |
|---|---|
| 6, OpenBeta import | Replace only the links of its own source. Decide if an OpenBeta object can be the main object of an ID, because an ID has only one. |
| 7, read API | Decide how a server loads a `Route`, and in which crate. Decide where the links between areas and climbs are kept, and guard every walk up the area tree against loops. If a climb still has objects in OSM, don't show values from its missing ones. An ID whose main object is a part of another climb is another name for that climb: answer with the climb, and don't list it twice. |
| 11, region packs | Our IDs may reach phones here, so the database needs backups from then on. Done in [Phase 2a](phase-2a-region-packs.md#backups). |
| 16, ticks | Before the first tick: backups; a rule for climbs that are deleted and drawn again (the same name and a short distance, if the old main object is gone and only one climb fits, also if the new climb already has an ID); a report of changed names; and a way for phones to learn that an old ID leads to another climb. "Creep Show" is two climbs with the same name, 45 m apart, so choose the distance with care. |
| Second region | Check that the boxes don't overlap, and that 300 m fits. Add a column for the region to `osm_object`, see [When an object is gone](#when-an-object-is-gone). Check if a source stores accents as separate characters: such an "Été" is not the same as one with combined letters, and is the same as "Ete". Normalizing the names needs a Unicode table, so it waits until real data has the problem. |

## Open Questions

None of these block this phase.

*   **Climbs that are gone from OSM (step 8):** answered on 2026-12-25. If OpenBeta still has the climb, the page shows only its values. If no source has it any more, the page says so and [shows the last values](phase-1d-area-and-climb-screens.md#the-climb-page). It is then in no list.
*   **Crags called "Right Side" (steps 6 and 8):** if OpenBeta does not give them a parent area, how does a screen tell eight of them apart? Six of the eight are [inside an OpenBeta crag](phase-1b-openbeta-import.md#how-the-two-sources-fit-together) that tells them apart. The other two are in the [section "Not sorted into an area yet"](phase-1d-area-and-climb-screens.md#the-area-page), with the names of their first climbs (answered on 2026-12-25).
*   **Joining by hand:** which step gives someone a way to join or separate climbs that the rules get wrong? The import would have to respect it every time. For matches with OpenBeta, this is planned for [step 32](PLAN-OVERVIEW.md#phase-6-v1-public-release-with-ios). For the joining rules of this design, it is still open.
