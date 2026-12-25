# Phase 1b: OpenBeta Import

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-24
*   **Last updated:** 2026-12-25

--------------------------------------------------------------------------------

## Overview

This design adds the areas and climbs that [OpenBeta](https://openbeta.io/) has for Red River Gorge to the database that [Phase 1a](phase-1a-osm-import.md) filled from OpenStreetMap (OSM). It covers step 6 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

One command downloads the data from the OpenBeta API, stores it next to the OSM data, and works out which climbs and areas are the same in both:

```sh
npm run import:openbeta -- red-river-gorge
```

A climb that both sources have is found under one ID, with a record from each source. A climb that only one source has is kept too. Nothing new appears on screen. The API follows in step 7 and the first screen in step 8.

**The two crates:** `beta-core` is the Rust crate with the domain logic. The server uses it, and it is compiled to WebAssembly (`.wasm`) for the app. It gets the rules that decide what is the same. `beta-ingest` is the crate for import programs. It gets the download, the tables and the links.

**Words in this document,** in addition to [those of Phase 1a](phase-1a-osm-import.md#overview):

| Word | Meaning |
|---|---|
| Object | One climb or area as a source has it, stored in the database |
| Record | What `beta-core` reads from an object: a `RouteRecord` or an `AreaRecord`. Records are not stored. |
| OSM climb, OSM area | One [group of OSM objects](phase-1a-osm-import.md#which-objects-describe-one-climb), with one main object |
| OpenBeta crag | An OpenBeta area without areas inside (`leaf` is true). It can be empty. |
| Match | An OSM climb or area and an OpenBeta climb or area that the [rules](#which-climbs-are-the-same) treat as the same |
| Inside | An OSM area is one part of a larger OpenBeta crag, for example its right side |
| Another name | An ID that leads to a climb or area that now has a different ID |

"Step" with a number from 5 on is a step of the build plan.

**Decided by the author on 2026-12-24:**

*   The import uses the API and not the export. Only the API has area IDs and the order of routes along the wall. This answers the [open question of Phase 0b](phase-0b-data-types-grades-topo.md#open-questions).
*   Every OpenBeta climb and area has its own ID, also if it has a match.
*   If it has a match, the ID of the OSM climb or area counts, and its own ID is another name for it.
*   An OpenBeta crag that covers several OSM areas contains them. It is not the same area. This is reported and not stored, because step 7 can derive it. Since [Phase 1c](phase-1c-read-api.md#how-the-tree-is-made), it is stored as a part of the area tree, in the table [`tree_link`](phase-1c-read-api.md#the-table-tree_link).
*   Unclear matches stay apart and are reported.

## The Problem

### What OpenBeta has for Red River Gorge

Fetched on 2026-12-24 with the [query below](#the-query).

| What | Count | What it means for the import |
|---|---|---|
| Areas | 226, on up to 4 levels, with "Red River Gorge" as the first | A full tree. Every parent is in the answer. |
| Crags | 208. 196 have climbs and 12 are empty. | Only crags contain climbs. |
| Climbs | 2,674, each in exactly one crag | More than OSM, which has 1,607 |
| Climbs with their own position | None. All have the position of their crag. | The distance to an OSM climb is only a rough check. |
| Lengths, bolts and pitches | None | These come from OSM or from users. |
| Descriptions | None, for climbs and for areas | |
| Climbs with a [known order along the wall](#the-order-along-the-wall) | 2,597. The other 77 have `999999`. | This value is a placeholder, and we would read it as a real order today. |

### How the two sources fit together

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured with throwaway scripts that follow the [rules below](#which-climbs-are-the-same), on the OSM answer that Phase 1a imported. Nobody checked the matches at the crag.

| What | Count |
|---|---|
| Climbs matched in both | 963 |
| OSM climbs without a match | 644 |
| OpenBeta climbs without a match | 1,711 |
| **Climbs after matching** | **3,318** |
| OSM areas that match an OpenBeta area | 93 of 169 |
| OSM areas inside a larger OpenBeta crag | 40, in 14 OpenBeta crags |
| OSM areas without a link | 36. 15 of them contain climbs. |

These counts replace the [earlier ones](../research/osm-openbeta-data-coverage.md#how-well-the-sources-match), which used other rules and data of 2026-12-14.

*   **Names and a rough position find climbs.** 955 OSM climbs have exactly the same name as an OpenBeta climb. For 949 of them, the closest one is at most 575 m away. For the other 6 it is 5.2 km or more, and 3 of those are called "Open Project" or "Unknown".
*   **Climbs show which crag an area belongs to.** 85 OSM areas contain a matched climb. In each of them, all matched climbs are in the same OpenBeta crag.
*   **A name alone does not identify an area.** OSM has eight areas called "Right Side". Six of them are inside an OpenBeta crag that tells them apart, such as "Chica Bonita Wall". For those six, this answers the [question of Phase 1a](phase-1a-osm-import.md#open-questions) how a screen can tell them apart.

### What can go wrong

*   **An answer with errors can look like a good one.** The API answers with HTTP 200 and puts its errors into the text. When we asked for `parent` inside `bulkAreas`, it gave 2,674 errors and an empty value for every climb.
*   **The API is not always available.** One of our requests got HTTP 502, and the next one worked. The requests for the whole region took between 11 and 22 s.
*   **The answer does not say how old it is,** and objects have no version number. OpenBeta has a time of the last edit for each object. We don't request it, because nothing uses it yet.
*   **Both sources change.** OSM gets climbs that so far only OpenBeta had, and mappers rename, delete and redraw them.
*   **A wrong match is worse than a missing one.** It shows the grade of another climb. A missing match only shows a climb twice.

## Goals

1.  **One command imports Red River Gorge from OpenBeta,** and the same command updates it.
2.  **A climb or area that the rules recognize in both sources is found under one ID,** with a record from each source. No value that the import requests is dropped.
3.  **Every OpenBeta climb and area has an ID,** also if OSM does not have it.
4.  **An ID that was given out is never removed or given to another object.** Importing the same data again changes nothing. [How IDs stay the same](#how-ids-stay-the-same) says where an ID leads, and names the exceptions.
5.  **The matches depend only on the current data,** and not on the order of imports or on earlier matches.
6.  **A bad answer changes nothing,** see [When the import stops](#when-the-import-stops).
7.  **OpenBeta data stays apart.** It has its own table, source and license ([spec](../FEATURES.md#23-data-strategy), point 3), so it can be told from OSM data at any time.
8.  **Every match can be checked.** The import writes all of them to [a file](#the-list-of-matches), with the names and grades of both sources.

## Non-Goals

*   **Photos.** They are [not under CC0](../FEATURES.md#21-usable-open-sources), and the query does not ask for them.
*   **Loading complete `Route`s and `Area`s for the app, and an API** (step 7). The matching loads only the objects that it compares.
*   **Choosing between grades that differ.** All values stay available, as [Phase 0b](phase-0b-data-types-grades-topo.md#records-and-sources) requires.
*   **Matching names with different spelling, and joining or separating climbs by hand,** see [Open Questions](#open-questions).
*   **Finding duplicates inside OpenBeta.**
*   **Recognizing a climb that a source deleted and created again** (step 16), see [the note for that step](#notes-for-later-steps).
*   **Sending OpenBeta data to OSM.** This needs a [discussion with the community](../FEATURES.md#23-data-strategy) first.
*   **Other regions, and automatic updates.**

## Technical Plan (Architecture)

```text
  OpenBeta API  or  saved file          Overpass  or  saved file
        |                                     |
        v                                     v
  +--------------------+             +--------------------+
  | check and store    |             | Phase 1a: check,   |
  | OpenBeta objects   |             | join, IDs, store   |
  +--------------------+             +--------------------+
        |                                     |
        +------------------+------------------+
                           v
                 +--------------------+
                 | load both sources  |     from the database
                 +--------------------+
                           |
                           v
                 +--------------------+
                 | beta-core: match   |     which are the same?
                 +--------------------+     (pure function, no database)
                           |
                           v
                 +--------------------+
                 | beta-ingest: link  |     give each OpenBeta object its
                 +--------------------+     ID, and connect the matches
                           |
                           v
              report and list of matches
```

Each import is one transaction, from the check to the links.

### Both imports run the matching

The matching needs both sources, and either can change first. So it is the last step of the OSM import and of the OpenBeta import, and it reads both sources from the database.

If the region has no OpenBeta data yet, the OSM import does what it does today.

### Tables

```text
openbeta_object   kind, uuid, parent?, region?, fields, place?,
                  synced_at, missing_since?
import_run        (new column) source
```

A `?` marks a column that can be empty. The [SQL](#the-sql) has the types and keys.

*   **`openbeta_object`** contains what OpenBeta says and not what we read from it, for the [reasons of Phase 1a](phase-1a-osm-import.md#store-what-osm-says-not-what-we-read-from-it). `fields` has the names and texts that [`OpenBetaObject`](../../crates/beta-core/src/openbeta.rs) uses.
*   **`synced_at`** is the time of the request, because the answer has no time.
*   **`region`** is the region that the object was imported for. It is empty for the areas above it, which are Kentucky and USA. Several regions can share those.
*   **License:** `openbeta_object` is CC0. The matches are calculated with OSM data, so [`source_link`](phase-1a-osm-import.md#tables) is ODbL. Comments on the tables say so.

### Which climbs are the same

An OSM climb and an OpenBeta climb **fit** if both are true:

1.  They have the same [compared name](#the-compared-name).
2.  The OSM climb is at most 1,000 m from the OpenBeta crag that contains the other climb.

They are a **match** if neither of them fits another climb. Otherwise they stay apart, and the report lists them. OSM has two climbs called "Creep Show", 45 m apart, and OpenBeta has one. All three stay apart.

*   **The rule is in `beta-core`,** because it is domain logic.
*   **1,000 m** is between the largest distance of the nearby pairs with the same name (575 m) and the next pair (5.2 km).
*   **Grades are not a condition.** Of the 935 matches with a YDS grade in both sources, 99 have grades that don't overlap. The list of matches shows them.
*   **The name of an OSM climb** is that of its main object. If that has none, it is the name of its first part that has one and is not a top. This matters when a mapper draws a line without a name through a point that has one.

### The compared name

The steps are applied in this order:

1.  Remove "(closed)" and "(closed project)", in upper or lower case, and a number in round brackets at the start. OpenBeta writes "Jac Mac (closed)" and "(5) Undertow Wall".
2.  Replace `&` with "and".
3.  Remove `, The` at the end. If there is none, remove the word "The" at the start.
4.  Keep only letters and digits, and ignore case. This is the [comparison of Phase 1a](phase-1a-osm-import.md#which-objects-describe-one-climb).

A name with nothing left counts as missing. So do placeholders, compared after step 4: "Unknown", "Unnamed", "Redacted", "Project", "Open Project" and "Closed Project". A missing name never fits another.

**Other text in brackets stays,** because it often names a different climb, such as "Table of Colors (original start)". Areas use the same steps.

### Which areas are the same

An OSM area **belongs** to an OpenBeta crag if at least one climb directly in it has a match, and all of those matches are in this crag. If they are in several crags, it belongs to none, and the report says so. No area is affected today. 8 of the 85 areas belong to a crag because of a single climb.

An OSM area and an OpenBeta area **fit** if all of this is true:

1.  They have the same [compared name](#the-compared-name).
2.  They are at most 1,000 m apart.
3.  If the OSM area belongs to a crag, the OpenBeta area is that crag or an area above it. If several of these have the name, only the closest one to the crag counts.

Rule 3 includes the areas above, because OSM can have one area where OpenBeta has a larger area with crags inside, such as "The Zoo". Without them, such a match would be lost when all matched climbs directly in the OSM area are in one of these crags, and would come back with the first match in a second crag.

As for climbs, they are a **match** if neither of them fits another. This gives 93 matches. They are at most 686 m apart, and the next area with the same name is 23.6 km away. For 48 of them, no matched climb supports the match.

An OSM area that belongs to a crag, but has no match itself, is **inside** that crag. An OSM area with neither gets no link, and the report lists it. The import does not guess the nearest crag.

"Half Moon" is therefore inside "Half Moon Rock", although they are probably the same. There are three such pairs. No climb is lost, and the area tree has one level more.

### The order along the wall

OpenBeta calls this value `leftRightIndex`. In the data, it starts at 0 in each crag, and we read the name as "from left to right". 77 climbs have `999999`, and 13 crags have nothing else. We conclude that it means "not set". `openbeta::read_climb` must read it as unknown, as it already does for `-1`.

This also explains the crags with a "repeated" order in the [measurements](../research/osm-openbeta-data-coverage.md#what-each-source-has): in all 17, only `999999` is repeated. Every other order is unique in its crag.

### How IDs stay the same

The table [`source_link`](phase-1a-osm-import.md#tables) connects source objects to our IDs. An object is linked to an ID in one of two ways:

*   as its **main object**, which says what the ID stands for. An ID has at most one, and an object is the main object of at most one ID.
*   as a **part**, which adds its record to the ID.

If the main object of an ID is also a part of another ID, the first ID is another name for the second. This rule exists since [Phase 1a](phase-1a-osm-import.md#how-ids-stay-the-same).

For OpenBeta objects, there are two rules:

1.  **Every object is the main object of its own ID.** The ID is created when the object is first imported, and this link is never changed.
2.  **An object with a match is also a part of the ID of the OSM climb or area.** Every import removes these part links and creates them again from the current matches.

An example, "Jac Mac", which both sources have:

| Object | Linked to ID A | Linked to ID B |
|---|---|---|
| `osm/node/7314110687` | Main object | |
| `openbeta/climb/91cca9ba-…` | Part | Main object |

ID A has both records. ID B is another name for A. If the match disappears, the part link is removed. A then has only the OSM record, and B leads to the OpenBeta climb again.

OpenBeta objects that are gone keep all their links, as in Phase 1a.

**What this does in practice:**

| What happens | Result |
|---|---|
| OSM is imported first, or OpenBeta is | The same matches, and the same links between objects |
| A mapper adds a climb that only OpenBeta had | The OSM climb gets an ID. The ID of the OpenBeta climb becomes another name for it. |
| That climb is renamed in OSM and no longer matches | Both IDs stay, and each leads to its own climb |
| A mapper deletes an OSM climb that has a match | The OpenBeta climb is alone under its own ID. **The ID of the OSM climb leads only to the missing climb,** until step 16. |
| The mapper draws it again without a shared point | The new OSM climb gets a new ID and the match. **The ID of the deleted climb does not lead to it,** until step 16. |
| OpenBeta deletes a climb and creates it again with a new UUID | The new object gets a new ID. **If only OpenBeta had the climb, the old ID leads only to the missing object,** until step 16. |
| A wrong match is corrected by a better rule | Both IDs stay, and each leads to its own climb |

The exceptions are accepted, because no ticks exist before [step 16](PLAN-OVERVIEW.md#phase-3-personal-logbook-local-first-no-account-yet).

**The ID rules of Phase 1a never see an ID of an OpenBeta object,** because no OSM object is ever linked to one. The [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path) asks to teach the OSM import about main objects of other sources. For OpenBeta that is not necessary, and [a test](#test-cases) checks this. For records of users, it stays open.

### When an object is gone

As in [Phase 1a](phase-1a-osm-import.md#when-an-object-is-gone): it gets `missing_since`, stays with its links, and loses the mark when it comes back. "Gone" means that a stored object of the region is not in the answer. Objects that are gone are not matched.

### When the import stops

| Check | Why |
|---|---|
| The answer has `errors`, no `bulkAreas`, or is not complete JSON | Some values are missing, even with HTTP 200 |
| The region is not in the answer, or its `ancestors` are not the expected path | The region has moved |
| An area names a child that is not in the answer, or its parent is not in the answer | The list was cut off, or the tree has a hole. With a limit of 100 areas, 22 children were missing. |
| Two areas or two climbs have the same UUID | We could not say which one is right |
| There are no climbs | On a first import with a wrong total, no other check would notice |
| The answer was requested before the last imported answer from OpenBeta | An old saved file would undo newer edits |
| The region has fewer climbs than its `totalClimbs` says: more than 10% and more than 20 are missing | The lists of climbs were cut off. This also protects a first import. |
| More than 10% of the region's objects are newly gone, and more than 20 objects | More likely a fault than a real change |

The last two use the limits of [Phase 1a](phase-1a-osm-import.md#when-the-import-stops). As there, the import goes through all steps, prints the full report, and then takes everything back. `--accept-missing --file <path>` accepts them, for exactly the data that the report describes. For the other checks there is no option.

Smaller differences from `totalClimbs` are only reported, because OpenBeta stores this number separately. Today, all 226 areas agree.

### The report

The OpenBeta import prints:

*   the region, the time of the request and the path of the saved answer,
*   areas and climbs: read, new, changed (other `fields`, parent or position), newly gone, and back again. The two areas above the region are not counted.
*   objects without a position, and areas whose `totalClimbs` disagrees,
*   grades and lengths that can't be read, and the memory, as in Phase 1a.

Both imports then print the result of the matching:

*   the path of the list of matches,
*   for climbs and for areas: matched, without a match in each source, and what changed since the last import: new, lost and moved matches. A match has moved if the OpenBeta object is now a part of a different ID.
*   climbs and areas that fit more than one, and OSM areas whose climbs are in several OpenBeta crags,
*   OSM areas inside an OpenBeta crag, and OSM areas without a link.

All text from OpenBeta is escaped, as text from OSM is.

### The list of matches

Each import writes all matches to a text file, also if a check stops it. One line is one match of climbs or areas: both sources, the distance, both names, and all grades of both. The lines are sorted by the source text, so two files can be compared with `diff`. The first line contains the license and the attribution, because the file contains OSM data.

### What we have already tried

With throwaway scripts and the real data, on 2026-12-24:

| What | Result |
|---|---|
| The [query](#the-query) exactly as written here | 1.6 MB, with USA, Kentucky, 226 areas and 2,674 climbs, in 15 s and without errors |
| Three pages of 100 areas | The same 226 areas, none twice |
| The rules for climbs and areas | The counts in this document |
| Deleting each matched climb from one source, for all 963 matches and both sources | No climb gets a different match |

**Tried on 2026-12-24 with the finished import:** the SQL, the rules as Rust code, and the memory. All counts are those of [the tables above](#how-the-two-sources-fit-together), and importing both sources again changed no ID and no link. The [measurements](../research/osm-openbeta-data-coverage.md#the-openbeta-import) and the [matches with very different grades](../research/osm-openbeta-data-coverage.md#with-the-rules-of-the-import) are with the other data.

### How it is tested

| Kind | What it checks |
|---|---|
| Matching (no database) | Real climbs and areas for each rule, plus made-up ones for unclear cases |
| Storing and linking (with a database) | Import twice; both orders; edited, missing and returned objects; each row of the table in [How IDs stay the same](#how-ids-stay-the-same) |
| Bad answers | Each row of [When the import stops](#when-the-import-stops). The database must be unchanged. |
| The whole region | By hand, with the real server. The author compares the report with [the counts above](#how-the-two-sources-fit-together). |

No automated test calls OpenBeta.

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| Two different climbs are matched, and one shows the grade of the other | The list of matches has both grades | The rule needs the same name, a place, and one candidate on each side. Both records stay complete, so a corrected rule separates them again. "Table of Colors" may be such a case, see [Verification Plan](#verification-plan). |
| The same climb is shown twice, because its names differ | Not detected | Accepted. 22 such pairs are known, see [Alternative G](#alternative-g-also-match-similar-names). |
| Many matches are lost at once, for example because a crag has moved | The report counts lost matches | No ID is lost, and the next import of good data restores the matches |
| One wrong match hides which crag an OSM area belongs to | The report lists areas whose climbs are in several crags | No area is affected today. Climbs don't depend on it. A majority rule can be added with the first real case. |
| 1,000 m does not fit another region | Report of the next region | It is a named constant with a comment on how it was measured |
| The API changes, or is switched off | The import fails with the server's answer | A saved answer can be imported with `--file`. The export is the alternative source, but without area IDs and order. |
| A lasting fault in OpenBeta, such as an area that names a deleted child, blocks every update | The import stops and names the fault | Accepted. The stored data stays usable, and the fault can be corrected in OpenBeta. |
| A fault in the matching also blocks the OSM import | The import fails, and the database is unchanged | Accepted, see [Alternative F](#alternative-f-a-separate-command-for-the-matching) |
| Text from OpenBeta contains something harmful | Not detected | Anyone can edit OpenBeta. As in [Phase 1a](phase-1a-osm-import.md#risks--mitigations), text reaches the database only as bound parameters, the report escapes it, and screens must treat it as plain text. |
| OpenBeta contains text that it had no right to publish | Not detected | The [dispute with Mountain Project](../FEATURES.md#22-closed-or-restricted-do-not-use-as-data-sources) is known. No climb or area of the region has a description today. Every object can be found and removed by its source. |
| Development needs too much memory | The import prints its own memory | [Measured](../research/osm-openbeta-data-coverage.md#the-openbeta-import): 34 to 37 MB, and 22 MB for the OSM import with the matching. |

## Alternatives Considered

### Alternative A: The weekly Parquet export

*   **Pros**: One file for all regions, and no load on the API.
*   **Cons**: It has no order along the wall and no area IDs, and names only 5 levels of areas. It needs a reader for Parquet, which is a new dependency.
*   **Reason for Rejection**: Without area IDs, areas could only be recognized by name. The order along the wall is one of the main things that OpenBeta adds.

### Alternative B: Only add OpenBeta values to OSM climbs

*   **Pros**: Every ID has an OSM main object.
*   **Cons**: 1,711 of 3,318 climbs would be left out.
*   **Reason for Rejection**: Filling gaps is the reason for [using OpenBeta](../FEATURES.md#23-data-strategy).

### Alternative C: An OpenBeta object gets its own ID only without a match

*   **Pros**: About 1,000 fewer IDs. If a mapper deletes an OSM climb, its ID could keep the OpenBeta climb.
*   **Cons**: Which IDs exist depends on which source was imported first. Four cases are needed instead of two rules. In some orders of edits, two different OpenBeta climbs share one ID.
*   **Reason for Rejection**: More rules and more faults, to protect ticks that don't exist before step 16. An earlier version of this design had it.

### Alternative D: The older ID always wins

*   **Pros**: A climb that OpenBeta had first never changes its ID.
*   **Cons**: OSM objects would have to join IDs of other sources, so the ID rules of Phase 1a and their tests would change. A wrong match would then also move the OSM climb.
*   **Reason for Rejection**: Another name gives the same result for ticks, and that rule exists.

### Alternative E: A larger OpenBeta crag is the same area as all its OSM areas

*   **Pros**: Every OSM area with a matched climb gets a match.
*   **Cons**: "Left Side", "Main Wall" and "Right Side" would become one area with three names, although a climber needs to know which one a climb is on.
*   **Reason for Rejection**: It would throw away detail that only OSM has.

### Alternative F: A separate command for the matching

*   **Pros**: A fault in the matching would not block an import.
*   **Cons**: After an import, the matches would be older than the data until someone runs the command.
*   **Reason for Rejection**: The matching is a part of having correct data, and not an extra.

### Alternative G: Also match similar names

*   **Pros**: 22 more matches: 18 with small differences in spelling, such as "Relaxed Atmosphere" and "Relaxed Atmoshere", and 4 with other text in brackets. All look right.
*   **Cons**: When a mapper deletes a climb, its OpenBeta climb can move to a neighbor with a similar name. "Tower of Power" would become "Shower of Power". On the real data this can happen in 9 cases, counting both directions. It would also need a threshold and exceptions for numbers.
*   **Reason for Rejection**: A wrong match is worse than a missing one.

### Alternative H: Keep an existing match until something contradicts it

*   **Pros**: Matches would survive a small change of a name.
*   **Cons**: The result would depend on earlier imports, so two databases with the same data could differ, and a wrong match would stay.
*   **Reason for Rejection**: Goal 5. The matching can be tested as a pure function.

## Detailed Implementation Plan

### Order of work

1.  **Matching rules** (files 1 to 9). `check:rust` and `coverage:rust` pass.
2.  **Download and tables** (files 10 to 19). `check:rust` and `test:db` pass, with the [cases for storing](#test-cases). OpenBeta data can be imported, without IDs and links.
3.  **Matching in both imports** (files 20 to 24). All [test cases](#test-cases) pass.
4.  **Real run and documentation:** import Red River Gorge, compare the report with the [Verification Plan](#verification-plan), measure, and write it down (files 25 to 31).

Commit after each step. All commands run from `app/`.

### Target Files to Create/Modify

#### Step 1: Matching rules

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/source_match.rs` | Create | The [types and functions](#the-matching), with the 1,000 m and the placeholders as constants |
| 2 | `crates/beta-core/src/osm_join.rs` | Modify | The distance takes two positions and is visible inside the crate |
| 3 | `crates/beta-core/src/openbeta.rs` | Modify | An order of `999999` is unknown |
| 4 | `crates/beta-core/src/lib.rs` | Modify | `pub mod source_match;` |
| 5 | `crates/beta-core/tests/common/mod.rs`, `tests/osm_join.rs`, `tests/real_records.rs` | Create, modify | The functions that load `OsmElement`s and `OpenBetaObject`s from the fixtures move to the shared module. `real_records.rs` also gets the case for `999999`: a real climb with a changed value, so no fixture changes. |
| 6 | `crates/beta-core/tests/source_match.rs` | Create | The [cases for matching](#test-cases) |
| 7 | `fixtures/osm/matching.json`, `fixtures/openbeta/matching.json` | Create | The [real objects](#test-data) |
| 8 | `fixtures/README.md` | Modify | The new files, and their dates |
| 9 | `.claude/rules/data-licensing.md` | Modify | Adds `source_match.rs` to the paths |

`coverage:rust` includes `source_match.rs`, because its ignore pattern does not name it. That is intended.

#### Step 2: Download and tables

| # | File | Action | What |
|---|---|---|---|
| 10 | `crates/beta-ingest/migrations/0003_openbeta.sql` | Create | [The SQL](#the-sql) |
| 11 | `crates/beta-ingest/src/region.rs` | Create | `Region` and `REGIONS`, moved from `overpass.rs`, with the new OpenBeta path. The Overpass query stays in `overpass.rs`, with its test. |
| 12 | `crates/beta-ingest/src/http.rs`, `src/overpass.rs` | Create, modify | [The request](#the-request) with its repeated tries, for both sources |
| 13 | `crates/beta-ingest/src/openbeta.rs` | Create | The query, and [reading the answer](#reading-the-answer) with all checks that need no database |
| 14 | `crates/beta-ingest/src/store.rs` | Modify | Writes and compares `import_run.source`. The lock, the limits and the check of the age become visible inside the crate, so that both imports use the same ones. `Outcome` becomes `Outcome<R>`. |
| 15 | `crates/beta-ingest/src/openbeta_store.rs` | Create | [Stores OpenBeta](#storing), with the checks that need the database |
| 16 | `crates/beta-ingest/src/report.rs` | Modify | [`OpenBetaReport`](#the-report-types) without its matching part |
| 17 | `crates/beta-ingest/src/main.rs`, `src/lib.rs`, `app/package.json` | Modify | [The command](#the-command), and the modules of files 11, 12, 13 and 15 |
| 18 | `crates/beta-ingest/tests/common/mod.rs`, `tests/import.rs` | Create, modify | The helpers of `import.rs` that other test files need move to the shared module. `REGIONS` is imported from its new place. The new table and column. |
| 19 | `crates/beta-ingest/tests/openbeta.rs`, `tests/openbeta.json` | Create | The [cases for storing](#test-cases), with a made-up answer |

#### Step 3: Matching in both imports

| # | File | Action | What |
|---|---|---|---|
| 20 | `crates/beta-ingest/src/link.rs`, `src/lib.rs` | Create, modify | [Loads both sources, matches them and writes the links](#linking) |
| 21 | `crates/beta-ingest/src/store.rs`, `src/openbeta_store.rs` | Modify | Both call `link` after they have written their `import_run`. The functions of `store.rs` that change an `OsmId` to columns and back become visible inside the crate, for `link.rs`. |
| 22 | `crates/beta-ingest/src/report.rs` | Modify | [`MatchReport`](#the-report-types), for both imports |
| 23 | `crates/beta-ingest/src/main.rs` | Modify | Writes the [list of matches](#the-list-of-matches) |
| 24 | `crates/beta-ingest/tests/link.rs` | Create | The [cases for linking](#test-cases) |

#### Step 4: Real run and documentation

| # | File | Action | What |
|---|---|---|---|
| 25 | `README.md`, `CLAUDE.md` | Modify | The command `import:openbeta`. `beta-ingest` is no longer a stub for OpenBeta, and uses the API and not Parquet. `coverage:rust` also covers the matching rules. |
| 26 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | §4: the API and not Parquet. §5: the table, and that every OpenBeta object has its own ID. |
| 27 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | A link to this design. The decision before step 6 is made. The [notes for later steps](#notes-for-later-steps). |
| 28 | [`docs/designs/phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md) | Modify | The order rule includes `999999`. The question about the export is answered. |
| 29 | [`docs/designs/phase-1a-osm-import.md`](phase-1a-osm-import.md) | Modify | The question about "Right Side" links to this design |
| 30 | [`docs/research/osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The counts of the finished import, the meaning of `999999`, memory and storage, and the 22 pairs of [Alternative G](#alternative-g-also-match-similar-names) |
| 31 | [`docs/research/import-storage-and-sync-notes.md`](../research/import-storage-and-sync-notes.md) | Modify | The two points of step 6 are decided: IDs when climbs merge, and the order along the wall |

### Component details

All new types derive at least `Clone`, `Debug` and `PartialEq`.

#### The matching

In `source_match.rs`. It uses the groups of [`osm_join::join`](phase-1a-osm-import.md#the-join), so one OSM climb is one group.

```rust
/// The main object of an OSM group, and the UUID of an OpenBeta object.
pub type Pair = (OsmId, String);

pub struct Matches {
    pub climbs: Vec<Pair>,
    pub areas: Vec<Pair>,
    /// OSM areas inside an OpenBeta crag that is not the same area.
    pub inside: Vec<Pair>,
    /// Pairs that fit, but not one to one.
    pub unclear_climbs: Vec<Pair>,
    pub unclear_areas: Vec<Pair>,
    /// OSM areas with matched climbs in several OpenBeta crags.
    pub split_areas: Vec<(OsmId, Vec<String>)>,
}

pub fn match_sources(
    groups: &[Group],
    elements: &BTreeMap<OsmId, OsmElement>,
    areas: &[OpenBetaObject],
    climbs: &[OpenBetaObject],
) -> Matches;

/// The name after the steps of "The compared name". `None` if nothing is left,
/// or if it is a placeholder.
pub fn compared_name(name: &str) -> Option<String>;

/// The metres between the main object and the OpenBeta object, for the list.
pub fn distance(osm: &OsmElement, openbeta: &OpenBetaObject) -> Option<f64>;
```

*   Names are read from `tags["name"]` for OSM, and from the fields `name` and `areaName` for OpenBeta.
*   `compared_name` ends with a call of `osm_join::comparable_name`. "The" counts only as a whole word, in upper or lower case. Only the exact texts of step 1 are removed, so brackets that are not closed or are inside others stay as they are.
*   The areas of an OSM climb are `Group::areas`. The crag of an OpenBeta climb is its `parent`.
*   The position of an OSM climb or area is that of its main object. The position of an OpenBeta climb is that of its crag. Without a position, nothing fits.
*   All lists are sorted, so the same input always gives the same output.

#### The SQL

```sql
CREATE TABLE openbeta_object (
    kind          text NOT NULL CHECK (kind IN ('area', 'climb')),
    uuid          uuid NOT NULL,
    -- The area that contains it. Empty for a country.
    parent        uuid,
    -- Empty for the areas above a region.
    region        text,
    fields        jsonb NOT NULL,
    place         geometry(Point, 4326),
    synced_at     timestamptz NOT NULL,
    missing_since timestamptz,
    PRIMARY KEY (kind, uuid)
);

ALTER TABLE import_run ADD COLUMN source text NOT NULL DEFAULT 'osm'
    CHECK (source IN ('osm', 'openbeta'));
ALTER TABLE import_run ALTER COLUMN source DROP DEFAULT;

COMMENT ON TABLE openbeta_object IS
    'OpenBeta, CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/';
COMMENT ON TABLE source_link IS
    'Contains matches calculated from OpenBeta and © OpenStreetMap contributors, ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/';
```

`parent` has no foreign key, because the primary key also contains `kind`. The [checks of the answer](#when-the-import-stops) make sure that every parent is there.

#### The query

One request to the [OpenBeta API](https://api.openbeta.io):

```graphql
{
  above0: area(uuid: "1db1e8ba-a40e-587c-88a4-64f5ea814b8e") { ...area }
  above1: area(uuid: "8677a1b5-08b9-5ce8-b15f-0653205bbc48") { ...area }
  bulkAreas(ancestors: [
    "1db1e8ba-a40e-587c-88a4-64f5ea814b8e",
    "8677a1b5-08b9-5ce8-b15f-0653205bbc48",
    "78da26bc-cd94-5ac8-8e1c-815f7f30a28b"
  ]) {
    ...area
    totalClimbs
    children { uuid }
    climbs {
      uuid name fa length boltsCount safety
      grades { yds vscale french font uiaa ewbank brazilianCrux wi }
      type { trad sport bouldering deepwatersolo alpine snow ice mixed aid tr }
      metadata { lat lng leftRightIndex }
      content { description location protection }
      pitches { id }
    }
  }
}
fragment area on Area {
  uuid areaName ancestors
  metadata { leaf isBoulder isDestination lat lng leftRightIndex }
  content { description }
}
```

*   The three UUIDs are USA, Kentucky and Red River Gorge. `bulkAreas` returns the last one and everything inside it. Its description in the API says "Bulk download an area and its children". The import adds `above0` and `above1` so that the tree reaches the country ([B1](../FEATURES.md#31-browse-and-discover)).
*   **`parent` must not be in this query,** see [What can go wrong](#what-can-go-wrong). The parent of a climb is the area that lists it. The parent of an area is the second to last entry of `ancestors`, which ends with the area itself.
*   There is no `limit`. Without one, the API returned all 226 areas, and the check of the children notices if that changes. The API also has an `offset`, for a region that is too large for one request.
*   Names of OpenBeta users (`authorMetadata`) are not requested. First-ascent names are, because they are [part of the route data](../../fixtures/README.md#openbeta).

#### The request

```rust
pub enum Body<'a> {
    /// The form field `data`, for Overpass.
    Form(&'a str),
    /// For OpenBeta.
    Json(&'a str),
}

/// `server` is the name in error messages. Tries again after each of the
/// `delays` if the server has a temporary error.
pub fn fetch(server: &str, url: &str, body: &Body, delays: &[Duration]) -> Result<String, Error>;
```

*   The `User-Agent`, the statuses that are tried again, the delays and the limit of 120 s are those of [Phase 1a](phase-1a-osm-import.md#the-request). An answer with `errors` is not tried again.
*   The JSON is made with `serde_json` and sent as text with the content type `application/json`. The `json` feature of `ureq` is not needed.
*   The two tests of repeated tries move to `http.rs`. Their local server then reads as many bytes as `Content-Length` says, because it can't wait for the end of an Overpass query any more. One more test sends JSON.

#### Reading the answer

```rust
pub struct Region {
    pub name: &'static str,
    pub south: f64, pub west: f64, pub north: f64, pub east: f64,
    /// UUIDs in OpenBeta, from the country to the region.
    pub openbeta_path: &'static [&'static str],
}

pub struct OpenBetaAnswer {
    /// Seconds since 1970.
    pub fetched_at: u64,
    pub above: Vec<OpenBetaObject>,
    pub areas: Vec<OpenBetaObject>,
    pub climbs: Vec<OpenBetaObject>,
    /// What the region says about itself.
    pub total_climbs: u64,
    /// Areas whose `totalClimbs` disagrees.
    pub other_totals: Vec<OtherTotal>,
}

/// `counted` includes the climbs of all areas inside.
pub struct OtherTotal { pub area: String, pub stated: u64, pub counted: u64 }

pub fn query(region: &Region) -> String;
/// The text of the saved file.
pub fn wrap(fetched_at: u64, answer: &str) -> String;
/// Reads the text of the saved file.
pub fn read(file: &str, region: &Region) -> Result<OpenBetaAnswer, Error>;
```

*   **The saved file** is `{"fetched_at": <seconds>, "answer": "<text>"}`. The answer is a JSON string, so an answer that is not JSON can be saved too. Its path is `target/openbeta/<region>-<seconds>.json`. As in Phase 1a, it is saved before it is checked.
*   **The time** is changed to UTC text by PostgreSQL, because `beta-core` needs text such as `2026-12-24T08:58:23Z` and no crate for dates is needed: `to_char(to_timestamp($1) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')`.
*   **`fields`** are made as in the [tests of Phase 0b](../../crates/beta-core/tests/real_records.rs): the keys of nested values are joined with a dot, such as `grades.yds`, and `null` is left out. A list, such as `pitches`, is kept as JSON text. The character U+0000 is removed from texts, because [PostgreSQL can't store it in `jsonb`](https://www.postgresql.org/docs/18/datatype-json.html), and one such text would stop the import of the whole region. `ancestors`, `children` and `climbs` are left out, because `parent` says the same. `totalClimbs` is left out, because only the checks use it.
*   An error of the API shows its first message and the number of errors.

#### Storing

```rust
pub enum Outcome<R> { Imported(R), TooManyGone(R) }

pub async fn import(pool: &PgPool, region: &Region, answer: &OpenBetaAnswer, accept_missing: bool)
    -> Result<Outcome<OpenBetaReport>, Error>;
/// Everything without the commit.
pub async fn write(tx: &mut Transaction<'_, Postgres>, region: &Region, answer: &OpenBetaAnswer)
    -> Result<OpenBetaReport, Error>;
```

`write` does this, in this order:

1.  Get the lock of the OSM import.
2.  Compare the time with the last `import_run` of the region and of the source `openbeta`. If it is older, fail.
3.  Find the stored objects of the region that are not in the answer and have no `missing_since` yet. Note in the report if there are too many, or if the answer has too few climbs, and continue.
4.  Count new, changed and returned objects. Insert or update all, and clear their `missing_since`.
5.  Set `missing_since` for the objects of step 3 of this list, to the time of the data. Objects that are already marked keep their first time.
6.  Insert the `import_run`, and build all records to count unreadable values and to measure the memory.
7.  [Link](#linking).

`import` commits, unless one of the two notes of step 3 of this list is set and `accept_missing` is false. `TooManyGone` covers both.

#### Linking

```rust
/// `None` if the region has no OpenBeta data.
pub async fn link(tx: &mut Transaction<'_, Postgres>, region: &Region)
    -> Result<Option<MatchReport>, Error>;
```

Both imports call it as their last step, after they have inserted their `import_run`:

1.  Load the OpenBeta objects of the region that are not missing. If there are none, end here.
2.  Load the objects of the last OSM answer: those that are not missing and whose `synced_at` is the last `data_time` of the region from `osm`. Load their members, and run `join`. These are exactly the objects that the OSM import joined, so every group has an ID. An OSM region that was imported in the same minute is loaded too, and is too far away to fit.
3.  Run `match_sources`.
4.  Create an ID for each OpenBeta object that has none, also for the areas above the region, and link it as the main object. Objects of the kind `climb` get IDs for routes, and objects of the kind `area` get IDs for areas.
5.  Load the part links of the objects from step 1 of this list, to compare them. Delete them, and insert one for each match, with the ID that has the OSM climb or area as its main object.

It never writes a link of an OSM object, and never deletes a main link.

#### The report types

```rust
/// Climbs and areas are counted separately.
pub struct Changes {
    pub read: usize, pub new: usize, pub changed: usize,
    pub newly_gone: usize, pub back: usize, pub known: usize,
}

pub struct OpenBetaReport {
    pub region: String,
    pub data_time: String,
    pub file: Option<String>,
    pub areas: Changes,
    pub climbs: Changes,
    pub too_many_gone: bool,
    pub too_few_climbs: bool,
    /// The text form of their source.
    pub without_position: Vec<String>,
    pub other_totals: Vec<OtherTotal>,
    pub unreadable: Unreadable,
    pub memory: Option<Memory>,
    pub matching: Option<MatchReport>,
}

pub struct MatchCounts {
    pub matched: usize, pub only_osm: usize, pub only_openbeta: usize,
    /// Compared with the links before this import.
    pub new: usize, pub lost: usize, pub moved: usize,
}

pub struct MatchReport {
    pub climbs: MatchCounts,
    pub areas: MatchCounts,
    /// Climbs and areas that fit, but not one to one.
    pub unclear: Vec<MatchLine>,
    pub inside: Vec<MatchLine>,
    pub split_areas: Vec<(Named, Vec<String>)>,
    pub areas_without_link: Vec<Named>,
    /// The lines of the list of matches.
    pub matches: Vec<MatchLine>,
    pub list: Option<String>,
}

/// Prints itself as one line, with tabs between the columns.
pub struct MatchLine {
    pub osm: OsmId, pub openbeta: String,
    pub metres: Option<f64>,
    pub osm_name: String, pub openbeta_name: String,
    /// All grades, as the sources write them. Empty for areas.
    pub osm_grades: String, pub openbeta_grades: String,
}
```

*   The existing `Report` gets the field `matching: Option<MatchReport>`. Without OpenBeta data it prints nothing new.
*   `matched` counts pairs. `only_osm` and `only_openbeta` count objects of the last answers without a match, and not the two areas above the region.
*   The [list of matches](#the-list-of-matches) is `target/matches/<region>-<seconds>.txt`. `main.rs` writes it after the import has ended, and sets `list` before it prints the report. `target/` is not in git.
*   The report of Phase 1a prints the numbers of its joining rules. The rules of this design have no numbers, so they can't be confused.

#### The command

```text
beta-ingest osm      <region> [--file <answer>] [--accept-missing]
beta-ingest openbeta <region> [--file <answer>] [--accept-missing]
```

```json
"import:openbeta": "node scripts/db.mjs run cargo run -p beta-ingest --locked -- openbeta"
```

Exit codes are those of [Phase 1a](phase-1a-osm-import.md#the-command). The messages that name `npm run import:osm`, and the folder of the saved answer, depend on the source. There are no new dependencies.

### Test cases

**Matching** (step 1, `crates/beta-core/tests/source_match.rs`), with [real objects](#test-data) unless it says "made up":

| Case | Expected |
|---|---|
| Golden Snow Cone | Matched, although the grades are 5.12d and 5.10c |
| Jac Mac and "Jac Mac (closed)" | Matched |
| Creep Show, twice in OSM | No match, and two unclear pairs |
| Open Project | No match |
| Tower of Power, and the same without the OSM climb of this name | Matched. Without it, no match with "Shower of Power". |
| Made up: the same name at 999 m and at 1,001 m; no position | Matched; not matched; not matched |
| Made up: a line without a name, with a named point and a named top as parts | Matched by the name of the point |
| Undertow Wall and "(5) Undertow Wall" | The same area |
| Main Wall (relation 21778130) and the OpenBeta "Main Wall", over 23 km away | No link |
| Right Side, Main Wall and Left Side of Chica Bonita Wall | Three areas inside it |
| Made up: two OSM areas with the same name near an OpenBeta area, and one of them belongs to a different crag | The other one matches |
| Made up: an OSM area with the name of a larger OpenBeta area, and climbs that match in one or in two of the crags inside it | The same area as the larger one, and not inside a crag |
| Made up: the same, but the crag of the climbs has the name too | The same area as the crag |
| Made up: an OSM area with the name of the crag next to the one of its climbs, also with OpenBeta areas above each other in a loop | Inside the crag of its climbs |
| Made up: an OSM area whose climbs match in two OpenBeta crags | In `split_areas`, and not inside. The climbs stay matched. |
| Made up: the same input in another order | The same result |

**Compared names** (step 1, in `source_match.rs`):

| Names | Expected |
|---|---|
| "The Hideout", "Hideout, The" and "hideout, the (Closed)" | All give `hideout` |
| "Ralph & Bob's" and "Ralph and Bob's" | The same |
| "Theobroma Wall" | `theobromawall`: "The" is not a whole word |
| "Table of Colors" and "Table of Colors (original start)" | Different |
| "Calypso I" and "Calypso II" | Different |
| "(closed", "((closed))" | No error |
| "Open Project (closed)", "[Redacted]", "???", "(closed)" | Missing |

**Storing** (step 2, `crates/beta-ingest/tests/openbeta.rs`). As in Phase 1a, each test has its own database.

| Case | Expected |
|---|---|
| Migrations 1 and 2, an `import_run`, and then migration 3 | The old row has the source `osm`. The tables name their licenses. The test applies the migrations itself with `Migrator::run_to`. |
| Import the same answer twice | Nothing is new or changed |
| Another grade, another parent | Counted as changed |
| An object is gone, stays gone, and returns | `missing_since` is set, keeps its first time, and is empty again |
| Each row of [When the import stops](#when-the-import-stops) | Stops, and the database is unchanged |
| 20 of 100 climbs less than `totalClimbs`; 21 of 200; 22 and 23 of 220 | Passes; stops; passes; stops. With `--accept-missing`, all pass. |
| Older data than the last OSM import | Passes, because the times are compared for each source |
| A name with control characters | The report shows them escaped |
| A name with the character U+0000 | It is stored without the character |

**Linking** (step 3, `crates/beta-ingest/tests/link.rs`):

| Case | Expected |
|---|---|
| Import OpenBeta twice | The same IDs and links. No match is new, lost or moved. |
| OSM first, and in another database OpenBeta first | Every OpenBeta object has its own ID, and the same objects are linked with each other |
| OSM adds a climb that OpenBeta had | The OSM climb has a new ID, and the OpenBeta climb is a part of it |
| The OSM climb is renamed, and then named as before | Counted as lost, and then as new. No ID is created by either. |
| The OSM climb is deleted | The part link is gone. Both IDs stay. |
| The OSM climb is deleted and drawn again in one import | Counted as moved |
| OpenBeta replaces a climb by a new UUID | The new climb has a new ID and the match. The old one keeps its links. |
| An OSM climb becomes an area | The climb loses its match, and nothing fails |
| An OSM object whose center is outside the box, with a part inside | The match has the ID of the whole climb |
| Every import in these cases | No main link of an OpenBeta object is changed or removed, and no OSM object is linked to its ID |
| An OSM import without OpenBeta data, and OpenBeta without OSM data | As before this phase; every object has its own ID, and there is no match |

### Test data

| File in `fixtures/` | Objects |
|---|---|
| `osm/red-river-gorge.json` and `osm/red-river-gorge-areas.json` (exist) | Golden Snow Cone (node 7123582791); Creep Show (nodes 14453603266 and 14453603268) |
| `openbeta/red-river-gorge.json` (exists) | Golden Snow Cone and its crag |
| `osm/matching.json` | Jac Mac (node 7314110687), Open Project (node 7113006885), Tower of Power (node 7321847088), Shower of Power (node 7321846797), Undertow Wall (relation 21776496), Main Wall (relation 21778130). Chica Bonita Wall: Right Side, Main Wall and Left Side (relations 21785769, 21785770 and 21785771), and one climb of each: Good Gravy (node 7193205487), That's What She Said (node 7193205488) and Tiger Lily (node 7193205495). |
| `openbeta/matching.json` | The [objects below](#openbeta-objects), in the format of the file that exists: `{"climbs": […], "areas": […]}` |
| `crates/beta-ingest/tests/openbeta.json` | Made up, and under the MIT license of the code. It has the format of `bulkAreas`: a region with one crag that contains two OSM areas and a climb for each climb of `import.json` that has a name, and a second crag with a climb that OSM does not have. The tests make the second OSM area. |

The objects are fetched by ID with the queries in [`fixtures/README.md`](../../fixtures/README.md), so no saved answer is needed. Names and IDs of mappers are removed. If a real object has changed when it is fetched, choose another one that shows the same case, and correct this table.

#### OpenBeta objects

| Name | UUID |
|---|---|
| Jac Mac (closed) | `91cca9ba-74ca-55e8-8df1-ffb45f805227` |
| Creep Show | `e1141a28-d14e-57bd-a6a4-5c58dbc8ed2c` |
| Open Project | `b61e6cb0-7948-540a-ac05-d61ece403fb0` |
| Tower of Power | `5c797672-6398-50a8-b23b-7859c3ae8e57` |
| Good Gravy | `4056e3e4-ae22-5512-bac8-e577a128f649` |
| That's What She Said | `2ba7f2f8-ba5b-5367-98d3-1e468f21157b` |
| Tiger Lily | `a5df339a-e461-5d8e-a1e0-01f41c183c63` |
| Military Wall, the crag of Jac Mac | `e27049c2-69b8-50c5-97ad-c9a630cd69a0` |
| Phantasia, the crag of Creep Show | `f89cbfdd-035f-5dc7-8d30-38e5840291fd` |
| Mega Cave, The, the crag of Open Project | `3ee61192-b619-5bbb-a902-fd5230b01a4c` |
| Tower Rock, the crag of Tower of Power | `2f860abb-58cd-5c6d-8192-183022ae0867` |
| Chica Bonita Wall | `c04f1589-062e-5259-bb95-e3751af2151d` |
| (5) Undertow Wall | `2496123b-7080-5b5f-8d4d-f26c6abc5c32` |
| Main Wall | `f059c984-ce1f-580c-8a85-d75ff6ccce7b` |

### Verification Plan

| Check | Expected result |
|---|---|
| `npm run check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `lint` | Pass, without a database. The `.wasm` file is at most 1 KB larger than before step 1, because nothing new is exported. |
| `npm run test:db`, on the development computer and in CI | All cases pass, also those of Phase 1a |
| Import OpenBeta after the saved OSM answer of Phase 1a | 963 matched climbs and 3,318 in total. 93 areas match, 40 are inside a crag, and 36 have no link. The author explains every difference. |
| The new IDs of this import | 2,674 for climbs and 228 for areas, which are 226 in the region and 2 above it |
| Import the saved OpenBeta answer again, and then the saved OSM answer | Nothing is new or changed, no match is new, lost or moved, and the lists of matches are the same |
| The list of matches | The author reads the 10 matches whose grades are at least a full number apart, such as 5.6 and 5.10a, and "Table of Colors". There, OSM has 5.13b, and 5.13a for "(original start)". OpenBeta has 5.13a, and 5.13b for "Table of Colors Direct". |
| Memory and storage | Written into file 30 |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

### Notes for later steps

File 27 adds these to the build plan:

| Step | Note |
|---|---|
| 7, read API | An ID can be another name for a second one, and that one for a third: follow the links to the end. If a climb still has objects in a source, don't show values from its missing ones, in both sources. An OSM area is inside an OpenBeta crag if all matched climbs directly in it are in that crag, and the area has no match itself: derive this from the part links, or decide there to store it. A matched climb is in an OSM area and in the OpenBeta crag around it, so don't list it twice. |
| 8, first screen | A crag such as Chica Bonita Wall contains OSM areas and also climbs that only OpenBeta has, whose side is unknown. Decide how to show them. The position of an OpenBeta climb is that of its crag. |
| 11, region packs | If phones keep our IDs from here on, the note for step 16 must be done first. |
| 16, ticks | Before the first tick: cover climbs that either source deleted and created again. If a match moves from a deleted OSM climb to a new one, both have matched the same OpenBeta climb. Keep the old link then, because it shows where the old ID should lead. |
| User records | The OSM import must learn about main objects from users before one exists. |
| Second region | Check that 1,000 m fits, and that the OpenBeta area covers the same ground as the box. |

## Open Questions

None of these block this phase.

*   **Joining by hand:** Phase 1a asks which step lets a person correct the joining rules. The same step must cover matches between the sources, such as "Creep Show" and the 22 pairs with similar names. Planned on 2026-12-24 for the review queue in [step 32](PLAN-OVERVIEW.md#phase-6-v1-public-release-with-ios).
*   **Climbs marked as closed (step 8):** OpenBeta writes "(closed)" into the names of some climbs, such as "Jac Mac (closed)". In OSM, the name of this climb is only "Jac Mac". Answered on 2026-12-25: yes, as ["May be closed"](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core), if any name contains the word "closed".
*   **OSM areas without a link (step 8):** 15 of the 36 contain climbs, among them two called "Right Side" and two called "Left Side". Answered on 2026-12-25: they have [their own section](phase-1d-area-and-climb-screens.md#the-area-page), and each is listed with the names of its first climbs. A position says nothing without a map.
