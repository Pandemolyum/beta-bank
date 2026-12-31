# Phase 2a: Region Packs

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-31
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

This design lets the server put everything about an area into one download, a **pack**: its climbs, the areas in it, and its photos with their lines and credits. It covers step 11 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise). The app does not use packs yet: downloading and storing them is step 12.

A pack holds the **source data**, as OpenStreetMap (OSM), OpenBeta and Wikimedia Commons sent it, and not the finished answers of the server. A new WebAssembly (WASM) package reads a pack and gives the same answers as the server, without a network. So an update of the app also improves packs that are already on the phone.

To try it, from `app/`, with both regions imported as in [Phase 1f](phase-1f-topo-viewer.md#overview):

```sh
npm run import:commons -- falls-of-lana   # now also saves copies of the photos
npm run server                            # in one terminal
npm run check:packs                       # in another one: compares packs with the server
npm run db:backup                         # saves the database in a file
```

**What exists today:** the server answers questions about [areas, climbs](phase-1c-read-api.md#the-json-format) and [photos](phase-1f-topo-viewer.md#the-json-format). The rules are in the Rust crate `beta-core`. The code that puts stored objects together into a climb is in `beta-db`, and the code for the JSON answers is in `beta-server`. The app has one WASM package, made from `beta-core`, and loads photos directly from Commons.

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack | The answer to `/v1/packs/{area}`: one JSON text. The images are separate downloads. |
| Inside | The chosen area, and every area and climb below it at any depth |
| Around | What a pack also needs in order to show what is inside: the areas above, and climbs from elsewhere on the same photos |
| Reader | The code that answers questions from a pack |
| Copy | The file of a photo that our server keeps, at most 1920 pixels wide |
| Old ID | An ID that leads to another one, because [two sources have the same climb](phase-1b-openbeta-import.md#how-ids-stay-the-same) or [OSM objects were joined](phase-1a-osm-import.md#how-ids-stay-the-same) |

Steps 0 to 5 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-31:**

*   **A pack has the untouched source data,** and the app applies the rules.
*   **The reader is a second WASM package,** which the app loads only when it opens a downloaded area. The author decided this after a trial had shown that the reader is [much larger than expected](#what-we-have-already-tried).
*   **Our server keeps copies of the photos,** 1920 pixels wide, and packs use them.
*   **Every area can be a pack,** from a single crag to a whole region. The server makes it when it is asked.
*   **This step adds backups of the database.** The rule for climbs that are deleted and drawn again stays in [step 16](PLAN-OVERVIEW.md#phase-3-personal-logbook-local-first-no-account-yet).

**Small decisions in this document,** which the review can question: the [limit of 10,000 climbs](#the-requests), [separate downloads for images](#alternative-c-one-file-with-everything), [online pages still load photos from Commons](#copies-of-the-photos), and [backups only on command](#backups).

## The Problem

At many crags there is no network. The app then shows nothing, because every page asks the server. A download needs an answer to three questions: what is in it, who applies the rules to it, and where its photos come from.

### What a pack has to hold

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-31 with the development database:

| | Kentucky (Red River Gorge) | Vermont (Falls of Lana) |
|---|---|---|
| Areas and climbs inside | 303 and 3,318 | 10 and 38 |
| All answers of the server together | 7.1 MB, compressed 479 KB | 158 KB, compressed 10 KB |
| Source data | 3.7 MB, compressed 566 KB | 57 KB, compressed 8 KB |
| Photos | None | 4 |
| Photos at 960, 1920 and 3840 pixels | | 2.2, 6.8 and 14.9 MB together |

**The photos decide the size of a pack,** and not the choice between answers and source data.

### What can go wrong

*   **The app shows something else offline than online,** because two versions of a rule differ. For a hazard or a warning, that is dangerous.
*   **An old app gets a pack from a newer server,** and fails or shows wrong values.
*   **A photo is replaced on Commons after the import.** The phone would load the new photo with the old lines and the old credit.
*   **A pack loses its credits or licenses** on the way to the phone.
*   **A large area overloads the server or the phone.** "USA" is an area too. It has 3,356 climbs today, and gets more with each region.
*   **The database is lost.** After a new import, all IDs are new, and phones have IDs that nobody knows.

## Goals

1.  **A pack gives the same answers as the server** for every area, climb and photo inside, byte for byte, except for the addresses of the images. Old IDs lead to the same climb as online.
2.  **There is one version of each rule.** The server and the reader use the same code.
3.  **Every object in a pack has its source, license and time of synchronization,** and every photo has a complete credit. A photo without one is never in a pack.
4.  **The photo in a pack is the version that its credit and its warning describe,** as far as Commons lets us know it.
5.  **The size of a download is known before it starts.**
6.  **A pack that the reader does not understand gives an error,** and never wrong values. A new kind of tag or object in the sources is no reason to fail.
7.  **The start of the app does not get slower.** The existing WASM package stays as it is.
8.  **The database can be saved and restored with one command each,** with the same IDs.

## Non-Goals

*   **Downloading, storing and showing packs in the app,** and what happens when two downloads overlap ([step 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)).
*   **Map tiles** (step 13, [open question 6](../FEATURES.md#6-open-questions)). They will be a separate file, as the images are, so the format does not wait for them.
*   **The search index** (step 14).
*   **Downloading only what changed** ([O3](../FEATURES.md#32-offline), step 29).
*   **Stable IDs for climbs that are deleted and drawn again** (step 16). Until then, no data of a climber depends on an ID, and a new download replaces the old pack.
*   **Backups by a timer, or on another computer.** Both come with the first deployment.

## Technical Plan (Architecture)

```text
 Commons --> import:commons --+--> commons_photo   credit, sizes, addresses (as today)
     images, 1920 pixels      +--> photo_copy      which file shows which photo
                              +--> data/photos/    the files
                                        |
 database --> beta-db --> beta-server --+
                              |   /v1/areas, /v1/routes, /v1/photos   as today
                              |   /v1/packs/{area}         source data
                              |   /v1/packs/{area}/size    how large is it?
                              |   /v1/images/{name}        one copy
                              v
               beta-pack: objects -> climb -> JSON answer
                  |                           |
           native, in the server       WASM, in the app (from step 12)
```

### One version of each rule

A new crate, **`beta-pack`**, gets the code between the stored objects and the JSON answer. Most of it exists today and only moves:

| Code | Today in | Then in |
|---|---|---|
| Putting the objects of an ID together into a climb or an area, and leaving out those that are gone | `beta-db/load.rs` | `beta-pack` |
| Finding the paths above an area | `beta-db/tree.rs` | `beta-pack` |
| The order of lists, the first climbs of an area that is not placed, and the photos of a page | `beta-server/lib.rs` | `beta-pack` |
| The JSON format, the license and the links to the sources | `beta-server/json.rs`, `credit.rs` | `beta-pack` |
| Queries | `beta-db` | `beta-db` |
| The format of a pack, and the reader | | `beta-pack`, new |

`beta-db` and `beta-server` use `beta-pack`, and `beta-pack` uses `beta-core`. The parsers and the rules about climbs stay in `beta-core`, which stays without `serde`.

**Two things still exist twice,** because the server does them in SQL and the reader in memory: following an old ID, and counting the climbs below an area. The reader gets the old IDs already resolved. The counts are compared in the [tests](#how-it-is-tested).

### What is in a pack

*   **All objects of every ID inside,** also those that are gone from their source, so that the reader applies the same rule to them as the server.
*   **The members of relations.** A pitch that has no ID of its own is an object of the pack too.
*   **All areas above,** of every area and climb inside and not only of the chosen one: a crag can be in two areas. The pages show these paths with their names and hazards.
*   **Every climb that shares a photo** with a climb inside, because the photo shows all lines.
*   **The links of the tree** for what is inside, and for the areas above.
*   **Old IDs** that lead to something inside. Kentucky has 1,056.
*   **Photos** that have a complete credit, are not gone, and have a [current copy](#copies-of-the-photos).

**The reader answers only for what is inside.** An area above is only partly in the pack: "USA" would show one state. For those, and for climbs from elsewhere, it says "not in this pack". Step 12 decides what the app shows then.

### If the app and the server have different versions

A pack starts with the number of its format, `1`. The reader refuses a pack with a higher number, and says that it is newer. **The number goes up only if an older reader would show something wrong.** A new field does not change it, because the reader ignores fields that it does not know.

Objects of an unknown kind and links to an unknown source are skipped. Unknown tags and values are no problem: `beta-core` already keeps the texts that it does not know. This answers the open point in the [notes for storage and sync](../research/import-storage-and-sync-notes.md).

### Copies of the photos

`import:commons` first does what it does today. Then it loads the image of each photo that is new or was replaced, and stores it:

*   **Which size:** the largest one that is at most 1920 pixels wide. If the original is narrower, that is the original.
*   **Only photos with a complete credit** and with a line.
*   **The file is named after its content:** the SHA-256 value and the ending of its type. A file never changes, so a phone can keep it and check it.
*   **A copy belongs to one version of a photo.** The table keeps the upload time that the copy was made for. If the photo has another upload time now, the copy is not used, and the photo is not in packs until the next successful import.
*   **An image that can't be loaded** does not stop the import. The report lists it, and the next import tries again.
*   **A photo that is gone from Commons** is no longer sent, although we still have the file. The usual reason is a violation of a copyright.
*   Images are loaded one after the other, with the [User-Agent](phase-1f-topo-viewer.md#asking-commons) that names our repository.

**The pages online don't change:** they load photos from Commons, up to 3840 pixels wide. Copies serve packs only, so zooming offline is less sharp. The copies are not merged with the lines and get no other change than the size that Commons made. The credit already says "May be resized."

The files are in `data/photos/` in the root of the repository, which Git ignores. `BETA_PHOTOS` sets another folder. It is not in `target/`, because `cargo clean` would delete it.

### The requests

| Address | Answer |
|---|---|
| `/v1/packs/{area}` | The [pack](#the-format-of-a-pack), compressed with gzip if the client accepts it |
| `/v1/packs/{area}/size` | The name of the area, the number of climbs and photos, and the bytes to download |
| `/v1/images/{name}` | The file of a copy. It may be kept forever. |

*   An unknown ID, and the ID of a climb, give 404. An old ID of an area works.
*   **An area with more than 10,000 climbs gives 422** and "the area is too large", also for its size. Three times Kentucky would need about 1.7 MB of download and 35 MB of memory in the reader.
*   **The size** is that of the compressed pack and of all its images. The server makes the pack to know it.
*   **If an image gives 404,** its photo was replaced or is gone since the pack was made. The phone then has to load the pack again.

### Backups

`npm run db:backup` writes the whole database into `backups/beta_bank-<time>.dump`, with `pg_dump` inside the container. `BETA_BACKUPS` sets another folder, for example on another disk. The file appears under its name only once it is complete.

`npm run db:restore -- <file>` restores it **next to** the current database, and then swaps the names. The old one stays as `beta_bank_before_<time>`, and the command says how to delete it. If anything fails, the current database is unchanged.

The photos are not in the backup. `import:commons` loads those that are missing. A photo that is gone from Commons can't be loaded again, but it is not sent any more either.

Backups are made only on command. The database has only public data so far. What a backup saves is the IDs. A [note](#notes-for-later-steps) says that a timer and another computer are needed before the server is open to others.

### What we have already tried

On 2026-12-31, with a throwaway reader made from the code of today, and packs made with one SQL query from the real database. The two packs were Kentucky and Vermont.

| What | Result |
|---|---|
| Every answer of the WASM reader for every ID in both packs, also the 1,057 old ones and the 4 photos, compared with the server as text | 4,730 are the same. The only other one is the page of USA, which is only partly in each pack: that is why the reader [does not answer for areas above](#what-is-in-a-pack). |
| Making the pack of Kentucky in PostgreSQL | 0.3 s |
| Reading it with WASM, in Node on the development computer | 24 ms the first time, and 14 to 17 ms in the median. About 11 MB of memory. |
| One area or climb from the reader | 0.2 and 0.1 ms in the median, 2.6 ms at most |
| Size of the WASM package of the reader | 750 KB with the settings of today, 585 KB optimized for size (`s`), 471 KB with `z`. Compressed 257, 217 and 194 KB. The package of today has 69 KB. |
| The 4 photos at the chosen size | JPEG, HTTP 200, 1.7, 0.8, 2.2 and 2.4 MB |
| Backup and restore through a file on Windows | 0.6 MB. 0.3 and 0.7 seconds. Six tables are the same, and renaming a database works. |

**Not tried:**

*   **The reader on a phone.** [Step 4](#order-of-work) measures it.
*   **A crag in two areas.** The development database has none, and the trial took only the areas above the chosen one. The [tests](#test-cases) have this case.
*   **Swapping the names of the real database.** The trial renamed only its own.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | The reader with broken, newer and strange packs |
| Database | For the made-up and the real test data: every answer of a pack is that of the server. Copies, their versions, and the requests. |
| WASM | The reader gives the answers in `fixtures/api/` for a pack in the same folder |
| `check:packs` | The same comparison for all data in the development database, with the WASM package |
| By hand | Backup and restore, and the reader on the phone |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| The reader and the server give different answers | The tests, and `check:packs` for each new region | One version of the code, apart from the counts |
| Moving the code changes an answer | `fixtures/api/` and the tests of the server must pass without a change | Step 1 only moves code, and is its own commit |
| The reader is too slow on a phone, or needs too much memory | Step 4 | If Kentucky needs more than 500 ms, ask the author. The reader could then read only parts of a pack. |
| A photo is replaced between the answer of Commons and the download of its image | Not detected | The next import sees the new upload time and replaces the copy. Accepted: 1 of 400 photos [was ever replaced](phase-1f-topo-viewer.md#what-the-sources-have). |
| A deleted photo stays on phones that have the pack | Certain | It leaves with the next download. A pack should not be kept forever: a [note](#notes-for-later-steps) for step 12. |
| `data/photos/` grows, because old files stay | The size of the folder | Accepted: about 2 MB for each photo. Cleaning up comes with the first deployment. |
| The database names a file that is not there, for example after a restore on another computer | The image gives 500, and the log names the file | Run `import:commons` |
| Many requests for large packs slow the server down | Not detected | It is reachable only from this computer. Limits come with [step 25](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp). |
| Reading numbers changes the last digit, so a position differs | The comparison of answers | The feature `float_roundtrip` of `serde_json` |

## Alternatives Considered

### Alternative A: A pack has the finished answers of the server

*   **Pros**: No reader and no larger WASM package. Step 12 would only store the answers.
*   **Cons**: A better parser helps only after a new download. A list can't prefer a grade that was recorded in the chosen system.
*   **Reason for Rejection**: The author prefers packs that improve with the app, and confirmed it after the trial had shown the size of the reader.

### Alternative B: The reader is a part of the existing WASM package

*   **Pros**: One package to build and to test.
*   **Cons**: Each start of the app would load eight times as much code, also without a download.
*   **Reason for Rejection**: Goal 7. The second package contains `beta-core` once more, about 69 KB, which is accepted.

### Alternative C: One file with everything

A ZIP file with the data and the images.

*   **Pros**: One request, and the size is the length of the file.
*   **Cons**: After a lost connection, everything starts again. Two packs with the same photo contain it twice. The phone needs code to unpack it.
*   **Reason for Rejection**: At a crag with a weak network, single files that can be loaded one after the other matter more.

### Alternative D: The phone loads the photos of a pack from Commons

*   **Pros**: No storage, and no new import.
*   **Cons**: A photo that was replaced arrives with the old lines and the old credit.
*   **Reason for Rejection**: The author chose copies. Commons itself [recommends](https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia) them.

### Alternative E: Prepared packs for whole regions

*   **Pros**: Nothing is calculated for a request, and any file server could send them.
*   **Cons**: No single crags, and each import must make them again.
*   **Reason for Rejection**: [O1](../FEATURES.md#32-offline) asks for a crag or an area. Making a pack takes less than a second.

### Alternative F: The copies are in the database

*   **Pros**: One backup has everything.
*   **Cons**: Backups grow from 0.6 MB to gigabytes with more regions, and each image goes through the database.
*   **Reason for Rejection**: The spec plans [object storage](../FEATURES.md#4-architecture-overview) for images. Files named after their content can move there without a change of the format.

## Detailed Implementation Plan

### Order of work

1.  **The crate `beta-pack`** (files 1 to 11). Code only moves, and no answer changes: `fixtures/api/` stays the same. `check:rust` and `test:db` pass.
2.  **Copies of the photos** (files 12 to 23). `check:rust` and `test:db` pass. Then run `import:commons -- falls-of-lana`.
3.  **Packs, sizes and images from the server, and the reader** (files 24 to 33). `check:rust` and `test:db` pass.
4.  **The WASM package** (files 34 to 40). `lint`, `wasm`, `test:wasm`, `test`, `build`, `test:e2e` and `check:packs` pass. Measure the reader [on the phone](#the-trial-on-the-phone), not committed. Show the author the result.
5.  **Backups and documentation** (files 41 to 52): the rest of the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them.

**New dependencies.** All are already in `Cargo.lock`, because other crates use them:

| Crate | Used by | For |
|---|---|---|
| `serde`, `serde_json` (with `float_roundtrip`), `uuid` (with `serde`) | `beta-pack` | Reading and writing JSON |
| `sha2` | `beta-ingest` | The name of a copy |
| `flate2` | `beta-server` | Compressing a pack |

### Target Files to Create/Modify

#### Step 1: The crate `beta-pack`

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-pack/Cargo.toml` | Create | `cdylib` and `rlib`, as `beta-core` |
| 2 | `crates/beta-pack/src/lib.rs` | Create | The modules, with the same `deny` list as `beta-core`: a pack can be damaged, so the reader must not crash |
| 3 | `crates/beta-pack/src/object.rs` | Create | From `beta-db/src/load.rs`: `Loaded`, `Stored`, `Links`, `objects_of`, and reading a climb or an area from them |
| 4 | `crates/beta-pack/src/tree.rs` | Create | From `beta-db/src/tree.rs`: `Child`, `Step`, `Above` and `walk` |
| 5 | `crates/beta-pack/src/photo.rs` | Create | From `beta-db/src/photo.rs`: `Image` and `LoadedPhoto` |
| 6 | `crates/beta-pack/src/json.rs`, `credit.rs` | Create | From `beta-server`, with their tests |
| 7 | `crates/beta-pack/src/answer.rs` | Create | From `beta-server/src/lib.rs`: [the functions that make an answer](#making-an-answer) |
| 8 | `crates/beta-db/Cargo.toml`, `src/load.rs`, `tree.rs`, `photo.rs` | Modify | Keep only the queries. `pub use` of the moved types, so that the imports and tests don't change. |
| 9 | `crates/beta-server/Cargo.toml`, `src/lib.rs` | Modify | Use `beta-pack` |
| 10 | `crates/beta-server/src/json.rs`, `credit.rs` | Delete | Moved |
| 11 | `app/package.json` | Modify | `check:rust` also runs clippy for `beta-pack` and WASM |

#### Step 2: Copies of the photos

| # | File | Action | What |
|---|---|---|---|
| 12 | `crates/beta-ingest/migrations/0007_photo_copies.sql` | Create | [`photo_copy`](#the-table-photo_copy) |
| 13 | `crates/beta-ingest/Cargo.toml` | Modify | `sha2` |
| 14 | `crates/beta-ingest/src/http.rs` | Modify | [`fetch_image`](#loading-the-images). It shares the loop for new tries with `fetch`. |
| 15 | `crates/beta-ingest/src/copies.rs` | Create | [Which copies are missing, and storing them](#loading-the-images) |
| 16 | `crates/beta-ingest/src/lib.rs` | Modify | The new module |
| 17 | `crates/beta-ingest/src/commons.rs` | Modify | The comment at the top: images are loaded now |
| 18 | `crates/beta-ingest/src/main.rs` | Modify | Loads the copies after the import. Reads `BETA_PHOTOS`. |
| 19 | `crates/beta-ingest/src/report.rs` | Modify | How many copies are new, and which images could not be loaded, with the reason |
| 20 | `app/scripts/db.mjs` | Modify | Sets `BETA_PHOTOS` to `data/photos` in the repository, if it is not set |
| 21 | `.gitignore` | Modify | `/data/` and `/backups/` |
| 22 | `crates/beta-ingest/tests/common/mod.rs` | Modify | `photo_copy` in `TABLES` |
| 23 | `crates/beta-ingest/tests/copies.rs` | Create | The [cases for copies](#test-cases) |

#### Step 3: The server and the reader

| # | File | Action | What |
|---|---|---|---|
| 24 | `crates/beta-pack/src/format.rs` | Create | [The format](#the-format-of-a-pack), for writing and reading |
| 25 | `crates/beta-pack/src/reader.rs` | Create | [The reader](#the-reader), with unit tests |
| 26 | `crates/beta-db/src/pack.rs`, `lib.rs` | Create, modify | [Loads a pack](#loading-a-pack) |
| 27 | `crates/beta-db/src/load.rs` | Modify | `resolve_all` for many IDs. `resolve` uses it. |
| 28 | `crates/beta-server/Cargo.toml` | Modify | `flate2`, and `fs` for `tokio` |
| 29 | `crates/beta-server/src/packs.rs`, `lib.rs` | Create, modify | The [three requests](#the-requests). `router` also gets the folder of the photos. `check` also reads `photo_copy`. |
| 30 | `crates/beta-server/src/error.rs`, `main.rs` | Modify | `TooLarge` with 422. Reads `BETA_PHOTOS`. |
| 31 | `crates/beta-server/tests/common/`, `api.rs` | Create, modify | The helpers and data sets that `api.rs` and `packs.rs` share |
| 32 | `crates/beta-server/tests/packs.rs` | Create | The [cases for packs](#test-cases) |
| 33 | `fixtures/api/pack.json`, `fixtures/README.md` | Create, modify | The pack of the made-up region, written by the same test as the other files |

#### Step 4: The WASM package

| # | File | Action | What |
|---|---|---|---|
| 34 | `crates/beta-pack/src/boundary.rs` | Create | [`PackReader`](#the-reader) |
| 35 | `app/scripts/build-wasm.mjs` | Modify | Builds [both packages](#building-the-second-package) and prints both sizes |
| 36 | `app/wasm-tests/pack.test.mjs` | Create | The [cases for WASM](#test-cases) |
| 37 | `app/scripts/check-packs.mjs` | Create | [Compares packs with the server](#comparing-all-data) |
| 38 | `app/package.json` | Modify | `check:packs` |
| 39 | `.claude/skills/build-wasm/SKILL.md` | Modify | Two packages, and when which one changes |
| 40 | `.claude/agents/wasm-boundary-reviewer.md` | Modify | `beta-pack`: JSON texts are its only exchange with TypeScript |

#### Step 5: Backups and documentation

| # | File | Action | What |
|---|---|---|---|
| 41 | `app/scripts/db.mjs`, `app/package.json` | Modify | [`db:backup` and `db:restore`](#backup-and-restore) |
| 42 | [`README.md`](../../README.md) | Modify | The commands, the folder of the photos, and when to make a backup: before an import, and before the volume of the database is deleted |
| 43 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, the commands, and `beta-pack` in the architecture and in the folder structure |
| 44 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§4](../FEATURES.md#4-architecture-overview): the crate, and packs without tiles. [§5](../FEATURES.md#5-core-data-model-sketch): the table, who applies the rules offline, and where photos come from. |
| 45 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 11 with a link, `check:packs` in the box about new regions, and the [notes for later steps](#notes-for-later-steps) |
| 46 | [`phase-1c-read-api.md`](phase-1c-read-api.md), [`phase-1f-topo-viewer.md`](phase-1f-topo-viewer.md) | Modify | Links to this design where they say that step 11 decides |
| 47 | [`import-storage-and-sync-notes.md`](../research/import-storage-and-sync-notes.md) | Modify | The point for step 11 is decided. Records cross to TypeScript as JSON text. The measured sizes. |
| 48 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements of packs and of the phone |
| 49 | `.claude/rules/rust-core.md` | Modify | `beta-pack` in the paths, what belongs in which crate, and that `serde` stays out of `beta-core` |
| 50 | `.claude/rules/data-licensing.md` | Modify | `beta-pack` in the paths. `import:commons` also loads images. A copy is sent only with its credit in a pack, and never after the photo is gone. |
| 51 | `.claude/rules/angular.md` | Modify | The second package is loaded only for downloaded areas |
| 52 | [`.claude/agents/licensing-reviewer.md`](../../.claude/agents/licensing-reviewer.md) | Modify | `beta-pack` in its paths, and the parts of a pack that carry licenses |

### Component details

#### Making an answer

The queries stay in the server, and the reader has its own way to find objects. Both then call the same functions:

```rust
// answer.rs
/// What the page of an area needs. The reader and the server fill it.
pub struct AreaParts {
    pub id: Uuid,
    pub above: Above,
    pub children: Vec<Child>,
    /// The area itself, those above it and those directly in it.
    pub areas: BTreeMap<Uuid, Loaded<Area>>,
    pub climb_counts: BTreeMap<Uuid, i64>,
    /// The children of the areas that are not placed.
    pub in_areas: BTreeMap<Uuid, Vec<Child>>,
    /// The climbs of all these lists.
    pub routes: Vec<Loaded<Route>>,
    pub photos: Photos,
}

/// `None` if the area itself is not in `areas`.
pub fn area(parts: &AreaParts) -> Option<String>;
pub fn route(route: &Loaded<Route>, above: &Above, areas: &BTreeMap<Uuid, Loaded<Area>>, photos: &Photos) -> String;
/// `None` if no climb has a line on it.
pub fn photo(photos: &Photos) -> Option<String>;
/// The files on which these climbs have a line, each once.
pub fn files<'a>(routes: impl Iterator<Item = &'a Loaded<Route>>) -> Vec<String>;
```

`Photos` is the struct of today's server, without its queries. The files of an area page need its climbs first, so the server calls `files` with the sorted climbs, loads the photos, and then calls `area`. The answers are JSON texts. The server sends them with `Content-Type: application/json`, as today.

#### The table `photo_copy`

```sql
-- 0007_photo_copies.sql
CREATE TABLE photo_copy (
    file        text PRIMARY KEY REFERENCES commons_photo,
    -- The version of the photo that the copy shows. It is sent only if this is
    -- commons_photo.uploaded_at.
    uploaded_at timestamptz NOT NULL,
    -- The SHA-256 value of the content, and the ending: "<64 digits>.jpg".
    name        text NOT NULL,
    width       integer NOT NULL,
    height      integer NOT NULL,
    bytes       integer NOT NULL,
    copied_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX photo_copy_name ON photo_copy (name);

COMMENT ON TABLE photo_copy IS
    'Copies of photos from Wikimedia Commons. Each photo has its own author and license, in commons_photo.metadata.';
```

#### Loading the images

```rust
// http.rs
pub struct FetchedImage { pub content_type: String, pub bytes: Vec<u8> }
/// Tries again after each of the `delays` if the server has a temporary error.
pub fn fetch_image(server: &Server, delays: &[Duration]) -> Result<FetchedImage, Error>;

// copies.rs
pub struct Wanted { pub file: String, pub uploaded_at: String, pub image: Image }
/// Photos of the region without a current copy, or whose file is not in the folder.
pub async fn wanted(pool: &PgPool, region: &Region, folder: &Path) -> Result<Vec<Wanted>, Error>;
/// Writes the file. `fetch` is `fetch_image`, or a stand-in in the tests.
pub fn save(wanted: &Wanted, folder: &Path, fetch: impl Fn(&str) -> Result<FetchedImage, Error>) -> Result<Copy, Error>;
pub async fn store(pool: &PgPool, copies: &[Copy]) -> Result<(), Error>;
```

1.  After the import has written `commons_photo`, `wanted` reads what is missing. It uses the credit rule of `beta-core`, and leaves out photos that are gone.
2.  The connection is closed while images are loaded, as it is during the other requests.
3.  Only `image/jpeg`, `image/png` and `image/webp` are accepted, with the endings `.jpg`, `.png` and `.webp`. An image may have at most 30 MB, and must not be empty. Anything else is an entry in the report.
4.  The file is written under a temporary name in the same folder and then renamed. A file that exists already is kept.
5.  `store` writes all rows in one transaction, and replaces the row of an older version. A row whose photo got another upload time since then is harmless, because it is not sent.

`import:commons -- <region> --file <answer>` loads missing images too. An address was checked for its host when it was imported. Redirects are not followed.

#### The format of a pack

```json
{
  "format": 1,
  "license": { "name": "ODbL-1.0", "url": "https://opendatacommons.org/licenses/odbl/1-0/" },
  "attribution": [{ "text": "© OpenStreetMap contributors", "url": "…" }, { "text": "OpenBeta", "url": "…" }],
  "made_at": "2026-12-31T15:00:00Z",
  "area": "01a2cc74-…",
  "inside": [["01a2cc74-…", "area"], ["01a2cc73-…", "route"]],
  "around": [["01a2cc73-…", "area"]],
  "old_ids": [["01a2cc74-…", "01a2cc73-…"]],
  "links": [["osm/way/1076870451", "01a2cc73-…", true]],
  "tree": [["01a2cc73-…", "01a2cc74-…", 3, true]],
  "osm": [{
    "kind": "way", "id": 1076870451, "version": 4, "edited_at": "…", "latitude": 43.9, "longitude": -73.06,
    "tags": {}, "nodes": [1, 2], "members": [], "license": "ODbL-1.0", "synced_at": "…", "missing_since": null
  }],
  "openbeta": [{
    "kind": "climb", "uuid": "…", "parent": "…", "latitude": 43.9, "longitude": -73.06,
    "fields": {}, "license": "CC0-1.0", "synced_at": "…", "missing_since": null
  }],
  "photos": [{
    "file": "North Overhangs base.jpg", "uploaded_at": "…", "synced_at": "…", "width": 4554, "height": 1618,
    "metadata": { "Artist": "…", "LicenseShortName": "CC BY-SA 4.0", "LicenseUrl": "…" },
    "climbs": ["01a2cc73-…"],
    "copy": { "name": "<64 digits>.jpg", "width": 1920, "height": 682, "bytes": 782339 }
  }]
}
```

*   **`old_ids`:** the old ID, and the one that counts. Never a chain.
*   **`links`:** the source, the ID, and whether the source is its main object.
*   **`tree`:** child, parent or `null`, the order along the wall or `null`, and `is_placed`.
*   All lists are sorted by their first values, so two packs of the same data differ only in `made_at`.
*   The credit of a photo is in `metadata`, unchanged. The reader makes plain text from it, as the server does.
*   An OSM object has no name of a mapper, because the database has none.

The answer for the size:

```json
{ "license": {}, "attribution": [],
  "size": { "area": "…", "name": "The North Overhangs", "climb_count": 7, "photo_count": 4,
            "photos_without_copy": 0, "data_bytes": 6120, "photo_bytes": 7095507 } }
```

`data_bytes` is for a client that accepts gzip. `photos_without_copy` counts photos that the page online shows and the pack does not have.

#### Loading a pack

`beta_db::pack::load(db, area) -> Result<Option<Pack>, Error>`, in the same transaction settings as the other requests:

1.  **Inside:** all IDs below the area, with `UNION`, which ends a loop. Count the climbs, and stop with `Error::TooLarge` if there are more than 10,000. Nothing else was loaded then.
2.  **Photos:** the files of the climbs inside, from `photo_link`, and all climbs on them.
3.  **Around:** all areas above **any** ID inside, and the climbs of step 2 that are not inside.
4.  **Objects:** the links of all these IDs, and their objects with the functions of `load.rs`. Also the current ways that are members of a relation, as in `load_current_lines`.
5.  **Old IDs:** go from each ID inside to the IDs that can lead to it, and keep those for which `resolve_all` gives an ID inside.
6.  **Photos** with a complete credit, not gone, and with a copy of the same version. The others are counted.

The number of queries does not depend on the size of the area.

#### The reader

```rust
// reader.rs
pub enum ReadError { Newer, Damaged(String) }

impl Reader {
    /// `images` is put before the name of each image, such as "file:///…/".
    pub fn new(pack: &str, images: &str) -> Result<Reader, ReadError>;
    /// The JSON texts that the server sends. `None` if it is not inside.
    pub fn area(&self, id: &str) -> Option<String>;
    pub fn route(&self, id: &str) -> Option<String>;
    pub fn photo(&self, file: &str) -> Option<String>;
}
```

*   **`format` is read first and alone,** so a newer pack gives `Newer` also if the rest has changed.
*   The only image of a photo is its copy, with the address `<images><name>`.
*   The tree can have loops only if a pack is damaged. Every walk still ends, as in the server.
*   A photo is inside if a climb inside has a line on it.

In TypeScript:

```ts
class PackReader {
  /** Throws an error with the message `newer` or `damaged: …`. */
  static read(pack: string, images: string): PackReader;
  area(id: string): string | undefined;
  route(id: string): string | undefined;
  photo(file: string): string | undefined;
  free(): void;
}
```

#### Building the second package

`build-wasm.mjs` builds `beta-pack` into `app/src/wasm/beta-pack`, with these settings for this build only, so that the package of `beta-core` stays the same:

```text
CARGO_PROFILE_RELEASE_OPT_LEVEL=s  CARGO_PROFILE_RELEASE_LTO=true  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
```

`s` and not `z`, because only `s` was measured for its speed. The package contains `beta-core` with its exports and its start function, so `beta-pack` must not define a second start function. The app must import only `PackReader` from it. It also contains the grade tables, so their license notice is copied next to it. `angular.json` does not change yet: the package gets into the app in step 12, with its first use.

#### Comparing all data

`check:packs` needs `npm run server`. It asks for the pack of each area directly below the start area, or for one area with `-- <id>`. Then it asks the server for every ID inside, every old ID and every photo, 8 at a time, and compares the texts with those of the WASM reader. Before that, it puts the image of the pack in place of the images of the server. It prints the counts, the sizes and the times, and the first 10 differences, and ends with exit code 1 if there is one.

#### Backup and restore

In `db.mjs`:

*   **`backup`:** `docker exec beta-bank-db pg_dump -U postgres -Fc beta_bank`, with its output directly into `<name>.part`. It is renamed if the exit code is 0, and deleted otherwise. Prints the path and the size.
*   **`restore <file>`:**
    1.  Create `beta_bank_restored_<time>` from `template0`, and run `pg_restore --exit-on-error --single-transaction` with the file as input.
    2.  Stop if `climbing_id` is empty.
    3.  Rename `beta_bank` to `beta_bank_before_<time>`, and the restored database to `beta_bank`. If the second one fails, rename the first one back.
    4.  If something is connected to `beta_bank`, PostgreSQL refuses to rename it. The command then says that the server must be stopped. It never ends connections of others.
    5.  After a failure, delete the database that this command created, and nothing else.
*   The time is in UTC, such as `20261231_150000`.

#### The trial on the phone

A page that is not committed, served from the computer, and opened in Chrome on the phone with `adb reverse`. It loads the package and the pack of Kentucky, reads it 5 times, and asks for "Long Wall". It shows the times and the memory. Expected: at most 500 ms for the first reading, without loading. If it takes longer, show the author the numbers before step 5.

### Test data

| File | Content |
|---|---|
| `fixtures/api/pack.json` | The pack of the made-up Red River Gorge from the test `whole_answers_are_those_of_the_files`, with numbers in place of our IDs. The copies are made up: their names are the SHA-256 values of short texts. |
| `tests/common/` of `beta-server` | The data sets `example` and `lana` of `api.rs`, both regions together, and the [special cases](#test-cases) |

No image is committed. The tests of copies use a few bytes, and a stand-in for the download.

### Test cases

**Copies** (step 2):

| Case | Expected |
|---|---|
| Import with 4 photos | 4 files and 4 rows. The name is the SHA-256 value of the content. |
| Import again | No image is loaded |
| A file was deleted from the folder | Only this image is loaded again |
| A photo has a new upload time | Its image is loaded, the row is replaced, and the old file stays |
| The same, but the download fails | The report has the photo, the import ends well, and the photo is not in the pack |
| HTTP 404, `text/html`, an empty image, one that is too large | In the report, no file, no row |
| A photo without a credit; one that is gone | Not loaded |
| A photo that is 1,500 pixels wide; one with 4,000 | The original; the one with 1920 |

**Packs** (step 3). "Same" means: for every ID inside, every old ID and every photo, the reader and the server give the same text, after the images are replaced:

| Case | Expected |
|---|---|
| The made-up region, and each area in it as a pack of its own | Same |
| Falls of Lana, and each area in it | Same |
| Both regions, with the pack of USA | Same, also the counts |
| A crag in two areas, and a pack of only one of them | Same. Both paths are there. |
| A photo with a climb from another area | The photo has all lines. The reader does not answer for the other climb. |
| A climb whose objects are all gone; one with only some gone; a pitch that was gone first | Same |
| An old ID that leads to another old ID | It leads to the climb that counts |
| A loop in the tree, made by hand | The pack is made, and the reader answers |
| An area above; the ID of a climb asked as an area; any text | `None` |
| Two packs of the same data | Differ only in `made_at` |
| 10,001 climbs, made by hand with SQL; 10,000 | 422 for the pack and for its size; 200 |
| An unknown ID, a climb, and an old ID of an area | 404, 404, the pack of the area that counts |
| With and without `Accept-Encoding: gzip` | The same content. `data_bytes` is the length of the compressed one. |
| An image; an unknown name; `../` in the name; a photo that is gone; an older version | The bytes with their type and `Cache-Control: public, max-age=31536000, immutable`; 404 for all others |
| A row without its file | 500, and the log names the file |
| Every object and photo of a pack | Has a source, a license and `synced_at`. Every photo has an author after reading. |

**The reader** (step 3, without a database):

| Case | Expected |
|---|---|
| `format` 2, with other fields | `Newer` |
| Not JSON, a text that ends early, no `format` | `Damaged` |
| An unknown field, an unknown kind of object, a link to an unknown source | Read, without the unknown part |
| A link to an object that is not in the pack; a parent that is not in the pack | No crash |

**WASM** (step 4):

| Case | Expected |
|---|---|
| `fixtures/api/pack.json` | The answers in `region.json`, `long-wall.json`, `crag.json`, `climb.json` and `photo.json`, with the images of the pack |
| A newer and a damaged pack | Errors with `newer` and `damaged: …` |

### Verification Plan

Start with the database of [Phase 1f](phase-1f-topo-viewer.md#verification-plan), without deleting it. Make a backup first, as soon as step 5 has the command, or with `pg_dump` by hand before step 2.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| After step 1: `git diff` of `fixtures/api/` | No change |
| Size of the package of `beta-core` | As before: 69,022 bytes on this computer, at most 1 KB more |
| Size of the package of `beta-pack` | At most 650 KB |
| Size of the web build | No change apart from a few bytes, because the app does not contain the second package yet |
| `import:commons -- falls-of-lana` | 4 new copies with 7,095,507 bytes in `data/photos/`. A second run loads no image. |
| `check:packs` | No difference. Kentucky has 303 areas and 3,318 climbs inside, Vermont 10 and 38. |
| Size of the pack of Kentucky | At most 4 MB, and 650 KB compressed |
| Time for the pack of Kentucky and for that of "The North Overhangs", 10 times each, with a debug build | At most 3 s and 200 ms in the median. If Kentucky takes longer, measure a release build too: at most 1 s. |
| The size of "The North Overhangs" from the server, and the bytes that `curl --compressed` loads for the pack and its images | The same |
| The reader on the phone | [At most 500 ms](#the-trial-on-the-phone) |
| `db:backup`, then `db:restore` of this file | `/v1/areas` and `check:packs` give the same as before, with the same IDs. The old database is still there under its new name. |
| `db:restore` while the server runs; with a file that is no backup | Says what to do; an error. Both leave the database as it was. |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts and sizes can differ. The author explains every difference.

### Notes for later steps

File 45 adds these to the build plan:

| Step | Note |
|---|---|
| 12, downloads | The requests of the pages can be answered by `PackReader`, with the same JSON. Decide what a link to something outside the pack shows, and how packs that overlap are stored. If an image gives 404, load the pack again. Show the age of a pack: a deleted photo or a new hazard arrives only with a new download. |
| 12 | Add the second package to `angular.json`, with its license notice, and load it only for a downloaded area |
| 12 | Lists can now prefer a grade that was recorded in the chosen system. This changes `beta-core`, and then also the pages online. |
| 13, map | The tiles of an area are a separate file next to the pack |
| 14, search | The index can be made from a pack on the phone |
| 16, ticks | Everything in the plan stays, apart from the backups. Packs have the old IDs, so a tick with an old ID finds its climb offline too. |
| 25, accounts | Limits for requests of packs |
| 29, deltas | Files of images never change. The lists of a pack are sorted, so two packs can be compared. |
| First deployment | Backups by a timer and on another computer, and also of `data/photos/`. Delete copies that no photo uses. |
| Each new region | Run `check:packs` |

## Open Questions

None that block this step. [Open question 6](../FEATURES.md#6-open-questions), about map tiles, is needed before step 13.
