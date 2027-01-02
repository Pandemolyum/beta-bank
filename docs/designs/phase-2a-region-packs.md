# Phase 2a: Region Packs

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-31
*   **Last updated:** 2027-01-02

--------------------------------------------------------------------------------

## Overview

This design lets the server send the data of an area as one download, a **pack**: its climbs, the areas in it, and the lines and credits of its photos. The images are separate downloads. It covers step 11 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise). Downloading and storing them in the app is step 12, in [Phase 2b](phase-2b-downloads.md).

A pack holds the **source data**, as OpenStreetMap (OSM), OpenBeta and Wikimedia Commons sent it, and not the finished answers of the server. A new WebAssembly (WASM) package reads a pack and gives the same answers as the server, without a network. So an update of the app also improves packs that are already on the phone.

To try it, from `app/`, with both regions imported as in [Phase 1f](phase-1f-topo-viewer.md#overview):

```sh
npm run db:backup                         # saves the database in a file
npm run import:commons -- falls-of-lana   # now also saves copies of the photos
npm run server                            # in one terminal
npm run check:packs                       # in another one: compares packs with the server
```

**What exists today:** the server answers questions about [areas, climbs](phase-1c-read-api.md#the-json-format) and [photos](phase-1f-topo-viewer.md#the-json-format). The rules, such as how a tag is read, when a climb may be closed and what a complete credit is, are in the Rust crate `beta-core`. The code that puts stored objects together into a climb is in `beta-db`, and the code for the JSON answers is in `beta-server`. The app has one WASM package, made from `beta-core`, and loads photos directly from Commons.

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack | The answer to `/v1/packs/{area}`: one JSON text. The images are separate downloads. |
| Inside | The chosen area, and every area and climb below it at any depth |
| Around | What a pack also needs in order to show what is inside: the areas above, and climbs from elsewhere on the same photos |
| Reader | The code that answers questions from a pack |
| Main object | The object of a source that an ID was made for. Other objects of the same climb are linked to this ID too. |
| Line, credit, placed, gone | As in [Phase 1f](phase-1f-topo-viewer.md#overview). The lines of a photo are in the tags of the OSM objects, also in a pack. |
| Copy | The file of a photo that our server keeps, at most 1920 pixels wide |
| Old ID | An ID that leads to another one, because [two sources have the same climb](phase-1b-openbeta-import.md#how-ids-stay-the-same) or [OSM objects were joined](phase-1a-osm-import.md#how-ids-stay-the-same). That other one is the current ID. |

Steps 1 to 6 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-31:**

*   **A pack has the untouched source data,** and the app applies the rules.
*   **The reader is a second WASM package,** which the app loads only when it opens a downloaded area. The author decided this after a trial had shown that the reader has [585 KB, and the package of today 69 KB](#what-we-have-already-tried).
*   **Our server keeps copies of the photos,** 1920 pixels wide, and packs use them.
*   **Any area can be a pack,** from a single crag to a whole region, up to the [limit of 10,000 climbs](#the-requests). The server makes it when it is asked.
*   **A photo without a current copy stays in the pack,** with its credit and lines but without an image.
*   **There is no request for the size of a download.** A pack lists the size of each image, so the app can ask before it loads them.
*   **The phone keeps each pack as one file** and not as rows in SQLite.
*   **This step adds backups of the database,** and builds them first. The rule for climbs that are deleted and drawn again stays in [step 16](PLAN-OVERVIEW.md#phase-3-personal-logbook-local-first-no-account-yet).

**Smaller decisions in this document:** the [limit of 10,000 climbs](#the-requests), [separate downloads for images](#alternative-c-one-file-with-everything), [online pages still load photos from Commons](#copies-of-the-photos), and [backups only on command](#backups).

## The Problem

At many crags there is no network. The app then can't load areas, climbs or photos, because it asks the server for them. A download needs an answer to three questions: what is in it, who applies the rules to it, and where its photos come from.

### How large the data is

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-31 with the development database. 1 MB is 1,000,000 bytes, and "compressed" means gzip:

| | Kentucky (Red River Gorge) | Vermont (Falls of Lana) |
|---|---|---|
| Areas and climbs inside | 303 and 3,318 | 10 and 38 |
| All answers of the server together | 8.2 MB, compressed 500 KB | 174 KB, compressed 10 KB |
| Source data | 3.7 MB, compressed 579 KB | 57 KB, compressed 8 KB |
| Photos | None | 4 |
| All photos at 960 / 1920 / 3840 pixels | None | 2.3 / 7.1 / 15.6 MB |

**Where an area has photos, they decide the size of the download,** and not the choice between answers and source data.

### What can go wrong

*   **The app shows something else offline than online,** because two versions of a rule differ. For a hazard or a warning, that is dangerous.
*   **The app and the server have different versions,** and the app fails, shows wrong values, or leaves out a warning.
*   **A photo is replaced on Commons after the import.** The phone would load the new photo with the old lines and the old credit.
*   **A pack loses its credits or licenses** on the way to the phone.
*   **A large area overloads the server or the phone.** "USA" is an area too. It has 3,356 climbs today, and gets more with each region.
*   **The database is lost.** After a new import, all IDs are new, and phones have IDs that nobody knows.

## Goals

1.  **A pack gives the same answers as the server** for every area, climb and photo inside, byte for byte, except for the list of images of a photo. Old IDs lead to the same climb as online.
2.  **There is one version of each rule.** The server and the reader use the same code. The only exception is [counting climbs](#one-version-of-each-rule).
3.  **Every object in a pack has its source, license and time of synchronization,** and every photo has a complete credit. A photo without one is never in a pack.
4.  **The photo in a pack is the version that its credit and its warning describe,** except if it is replaced [while the import runs](#risks--mitigations).
5.  **The size of the images is known before they are loaded.** They are the large part.
6.  **A pack that the reader does not understand gives an error,** and never wrong values. A new kind of tag or object in the sources is no reason to fail.
7.  **The start of the app does not get slower.** The existing WASM package stays as it is.
8.  **The database can be saved and restored with one command each,** with the same IDs.

## Non-Goals

*   **Downloading, storing and showing packs in the app,** and what happens when two downloads overlap ([step 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)).
*   **Map tiles** (step 13, [open question 6](../FEATURES.md#6-open-questions)). They will be a separate file, as the images are, so the format does not wait for them.
*   **The search index** ([step 14](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)).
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
| Finding the paths above an area, from the links of the tree | `beta-db/tree.rs` | `beta-pack` |
| The order of lists, which areas are listed with their first climbs, and the photos of a page | `beta-server/lib.rs` | `beta-pack` |
| The JSON format, the license and the links to the sources | `beta-server/json.rs`, `credit.rs` | `beta-pack` |
| Queries | `beta-db` | `beta-db` |
| The format of a pack, and the reader | | `beta-pack`, new |

`beta-db` and `beta-server` use `beta-pack`, and `beta-pack` uses `beta-core`. The parsers and the rules about climbs stay in `beta-core`, which stays without `serde`. The code that moves needs `uuid`, which `beta-core` does not have either, so it does not go there.

**One rule exists twice:** the server counts the climbs below an area in SQL, and the reader in memory. The [tests](#how-it-is-tested) compare the answers with these counts. The reader only looks up old IDs, because the server resolved them for the pack.

### What is in a pack

*   **All current objects of every ID inside.** Each ID inside has at least one, because the import makes the tree only from [current objects](phase-1c-read-api.md). Objects that are gone would never change an answer. A climb that is gone from all sources is in no pack.
*   **The members of relations.** A pitch that has no ID of its own is an object of the pack too.
*   **All areas above,** of every area and climb inside and not only of the chosen one: a crag can be in two areas. The pages show these paths with their names and hazards.
*   **Every climb that shares a photo** with a climb inside, because the photo shows all lines.
*   **The links of the tree** for what is inside, and for the areas above.
*   **Old IDs** that lead to something inside, with their current ID. Kentucky has 1,056.
*   **Photos** that have a complete credit and are not gone, as in the answers of the server. A photo without a [current copy](#copies-of-the-photos) has no image in the pack.

**The reader answers only for what is inside.** An area above is only partly in the pack: "USA" would show one state. For those, and for climbs from elsewhere, it gives no answer. Step 12 decides what the app shows then. It [did](phase-2b-downloads.md#what-the-climber-sees): the page comes from the server, or says that it is not in the downloads.

### If the app and the server have different versions

A pack starts with the number of its format, `1`. **Until the first release, the reader accepts only its own number,** and the app then has to load the pack again. So no old format has to be supported yet.

**The number goes up if an older reader would show something wrong or leave out a warning.** A new source is such a case, because the reader skips links to a source that it does not know. A new field is not: the reader ignores it. Unknown tags and values are kept as text, as `beta-core` already does. This answers the question in the [notes for storage and sync](../research/import-storage-and-sync-notes.md) how an old app reads newer data.

An old app applies its old rules to new data, also to warnings. That is [accepted](#risks--mitigations).

### Copies of the photos

`import:commons` first does what it does today. Then it loads the image of each photo that is new or was replaced, and stores it:

*   **Which size:** the largest one that is at most 1920 pixels wide. If the original is narrower, that is the original. With 960 pixels, there would be almost nothing to zoom into. 3840 is [smooth on the phone](phase-1f-topo-viewer.md#what-we-have-already-tried), but [doubles the download](#how-large-the-data-is).
*   **Only photos with a complete credit** and with a line.
*   **The file is named after its content:** the SHA-256 value and the ending of its type. A file never changes, so a phone can keep it and check it.
*   **A copy belongs to one version of a photo.** The table keeps the upload time that the copy was made for. If the photo has another upload time now, the copy is not used, and the photo has no image in packs until the next successful import.
*   **An image that can't be loaded** does not stop the import. The report lists it, and the next import tries again.
*   **An import from a saved answer loads no images.** Commons would send the image of today for the credit of an old answer.
*   **A photo that is gone from Commons,** or has lost its author or license, is no longer sent, although we still have the file. It may have been deleted for a violation of a copyright. **Added on 2026-12-31:** the same applies to a photo on which no climb has a line any more, because `import:commons` no longer asks about it, and would not notice that it was deleted.
*   Images are loaded one after the other, with the [User-Agent](phase-1f-topo-viewer.md#asking-commons) that names our repository.

**The pages online don't change:** they load photos from Commons, up to 3840 pixels wide. Copies serve packs only, so zooming offline is less sharp. For the pages online, our server would have to store and send the largest size too. So Wikimedia still sees the IP address of a phone that is online, and the [note for the privacy policy](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp) stays. The copies are not merged with the lines and get no other change than the size that Commons made. The credit already says "May be resized."

The files are in `data/photos/` in the root of the repository, which Git ignores. `BETA_PHOTOS` sets another folder. It is not in `target/`, because `cargo clean` would delete it.

### The requests

| Address | Answer |
|---|---|
| `/v1/packs/{area}` | The [pack](#the-format-of-a-pack), compressed with gzip if the client accepts it |
| `/v1/images/{name}` | The file of a copy |

*   An unknown ID, and the ID of a climb, give 404. An old ID of an area works.
*   **An area with more than 10,000 climbs gives 422** and "the area is too large". That is about three times Kentucky. Estimated from the [trial](#what-we-have-already-tried), such a pack needs 1.7 MB of download without images, and 45 MB of memory in the reader, which needs about 0.3 s on the phone to read it. There is no limit for photos: the climber sees their size before the app loads them.
*   **The size of the images** is in the pack, for each copy. The app loads the pack, adds them up, and asks.
*   **If an image gives 404,** its photo was replaced or is gone since the pack was made. The phone then has to load the pack again.

### Backups

`npm run db:backup` writes the whole database into `backups/beta_bank-<time>.dump`, with `pg_dump` inside the container. The file appears under its name only once it is complete.

`npm run db:restore -- <file>` restores it **next to** the current database, and then swaps the names in one transaction. The old one stays as `beta_bank_before_<time>`, and the command says how to delete it. If anything fails, the current database is unchanged.

The photos are not in the backup. `import:commons` loads those that are missing. A photo that is gone from Commons can't be loaded again, but it is not sent any more either.

Restoring into the current database was not chosen, because an older backup does not know the newest tables, which can depend on those that it replaces.

Backups are made only on command. The database has only public data so far. What a backup saves is the IDs. A [note](#notes-for-later-steps) says that a timer and another computer are needed before the server is open to others.

### What we have already tried

The trial on 2026-12-31 used a temporary reader made from the code of today, and two packs, Kentucky and Vermont, each made with one SQL query from the development database.

| What | Result |
|---|---|
| Every answer of the WASM reader for every ID in both packs, also the 1,057 old ones and the 4 photos, compared with the server as text | 4,730 are the same. The only other one is the page of USA, which is only partly in each pack: that is why the reader [does not answer for areas above](#what-is-in-a-pack). |
| Making the pack of Kentucky in PostgreSQL | 0.3 s |
| One area or climb from the reader | 0.2 and 0.1 ms in the median, 2.6 ms at most |
| The 4 photos at the chosen size | JPEG, HTTP 200, 1.7, 0.8, 2.2 and 2.4 MB |
| Backup and restore through a file on Windows | The file has 0.6 MB. The backup takes 0.3 s and the restore 0.7 s. Six tables are the same. |
| Renaming two databases in one transaction | Works. If the second one fails, the first one keeps its name. |

| Settings for the WASM package of the reader | Size | Compressed | Reading Kentucky in Node: first, then the median of 19 | On a Pixel 11 Pro, in Chrome 159: first, then the next 4 | Memory |
|---|---|---|---|---|---|
| As today | 750 KB | 256 KB | 30 and 12 ms | | 15 MB |
| **Optimized for size (`s`), chosen** | 585 KB | 215 KB | 31 and 14 ms | 86 and 45 to 50 ms | 15 MB |
| Optimized more for size (`z`) | 471 KB | 194 KB | 36 and 18 ms | 69 and 52 to 56 ms | 15 MB |

The first time on the phone varies: a second run with `s` needed 55 ms. The largest page, "Long Wall", takes 1.2 ms there. The package of today has 69 KB, not compressed.

**Not tried:**

*   **The reader on a slower phone,** and inside the Android app. [Step 5](#order-of-work) repeats the trial with the final package.
*   **A crag in two areas.** The development database has none, and the trial took only the areas above the chosen one. The [tests](#test-cases) have this case.
*   **Swapping the names of the real database.** The trial renamed only its own.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | The reader with damaged and newer packs, and with unknown fields and objects |
| Database | For the made-up and the real test data: every answer of a pack is that of the server. Copies, their versions, and the requests. |
| WASM | The reader gives the answers in `fixtures/api/` for a pack in the same folder |
| `check:packs` | The same comparison for all data in the development database, with the WASM package |
| By hand | Backup and restore, and the reader on the phone |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| The reader and the server of the same version give different answers | The tests, and `check:packs` for each new region | One version of the code, apart from the counts |
| An old app shows less than the server, for example no warning that a newer rule knows | Not detected | Accepted: hazards are kept as text, a new source raises the [number of the format](#if-the-app-and-the-server-have-different-versions), and the app is not released yet |
| Moving the code changes an answer | `fixtures/api/` and the tests of the server must pass without a change | Step 2 only moves code, and is its own commit |
| The reader is too slow on a phone, or needs too much memory | The [trial](#what-we-have-already-tried) needed 86 ms and 15 MB for Kentucky. [Step 5](#the-trial-on-the-phone) repeats it. | If Kentucky needs more than 500 ms or 50 MB, stop and ask the author. A lower limit of climbs, or several files for each pack, would help. |
| A photo is replaced between the answer of Commons and the download of its image | Not detected until the next import | The next import sees the new upload time and replaces the copy. Accepted: 1 of 400 photos in a sample [was ever replaced](phase-1f-topo-viewer.md#what-the-sources-have). |
| A deleted photo stays on phones that have the pack, and a new hazard does not arrive there | Certain | Both change with the next download. A pack should not be kept forever: a [note](#notes-for-later-steps) for step 12. |
| `data/photos/` grows, because old files stay | The size of the folder | Accepted: about 2 MB for each photo. Cleaning up comes with the first deployment. |
| The database names a file that is not there, for example after a restore on another computer | The image gives 500, and the log names the file | Run `import:commons` |
| The last backup is old, was never made, or is lost with the disk | Not detected | Accepted: no data of a climber depends on an ID yet, and the README says when to make one |
| Making a large pack holds up other requests, because the server has one thread | Not detected | It is reachable only from the development computer. Limits come with [step 25](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp). |
| Reading numbers changes the last digit, so a position differs | The comparison of answers | The feature `float_roundtrip` of `serde_json` |

## Alternatives Considered

### Alternative A: A pack has the finished answers of the server

*   **Pros**: No reader and no larger WASM package. An old app shows the warnings of the newer server.
*   **Cons**: A better parser helps only after a new download. A list can't prefer a grade that was recorded in the [system that the climber chose](phase-1e-grade-system-and-units.md).
*   **Reason for Rejection**: The author prefers packs that improve with the app, and confirmed it after the trial had shown the size of the reader. A new download after each update of the app would do the same, but only for climbers who start it before they leave the network.

### Alternative B: The reader is a part of the existing WASM package

*   **Pros**: One package to build and to test.
*   **Cons**: Each start of the app would load eight times as much code (585 KB in place of 69 KB), also without a download.
*   **Reason for Rejection**: Goal 7. The second package contains `beta-core` once more, about 69 KB, which is accepted.

### Alternative C: One file with everything

A ZIP file with the data and the images.

*   **Pros**: One request, and the size is the length of the file.
*   **Cons**: After a lost connection, everything starts again. Two packs with the same photo contain it twice. The phone needs code to unpack it.
*   **Reason for Rejection**: At a crag with a weak network, single files that can be loaded one after the other matter more.

### Alternative D: The phone loads the photos of a pack from Commons

*   **Pros**: No storage, and no new import.
*   **Cons**: A photo that was replaced arrives with the old lines and the old credit.
*   **Reason for Rejection**: Goal 4. The author accepts the storage for the copies, and Commons itself [recommends](https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia) them.

### Alternative E: Prepared packs for whole regions

*   **Pros**: Nothing is calculated for a request, and any file server could send them.
*   **Cons**: No single crags, and each import must make them again.
*   **Reason for Rejection**: [O1](../FEATURES.md#32-offline) asks for a crag or an area. In the trial, PostgreSQL made the pack of Kentucky in 0.3 s, without compression.

### Alternative F: The copies are in the database

*   **Pros**: One backup has everything.
*   **Cons**: Backups grow by about 2 MB for each photo, from 0.6 MB today, and each image goes through the database.
*   **Reason for Rejection**: The spec plans [object storage](../FEATURES.md#4-architecture-overview) for images. Files named after their content can move there without a change of the format.

### Alternative G: The phone stores a pack as rows in SQLite

This was the plan of [step 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise).

*   **Pros**: The reader could load single climbs, and a search could go over several packs with little memory.
*   **Cons**: The reader needs all objects of an ID together, so it would need queries in the app, which are rules outside of Rust. Packs that overlap would have to be merged.
*   **Reason for Rejection**: The author chose one file for each pack. Reading Kentucky as a whole takes less than 100 ms on the phone. SQLite stays the place for what a climber writes, such as ticks. The search index (step 14) can be a file of its own.

## Detailed Implementation Plan

### Order of work

1.  **Backups** (files 1 to 2). Then make a backup, and [restore it](#verification-plan).
2.  **The crate `beta-pack`** (files 3 to 13). Code only moves, and no answer changes: `fixtures/api/` stays the same. `check:rust` and `test:db` pass.
3.  **Copies of the photos** (files 14 to 24). `check:rust` and `test:db` pass. Then run `import:commons -- falls-of-lana`.
4.  **Packs and images from the server, and the reader** (files 25 to 34). `check:rust` and `test:db` pass.
5.  **The WASM package** (files 35 to 41). `lint`, `wasm`, `test:wasm`, `test`, `build`, `test:e2e` and `check:packs` pass. Repeat the [trial on the phone](#the-trial-on-the-phone) with the real package, and show the author the result.
6.  **Documentation** (files 42 to 52), and the rest of the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains those that exist today.

**New dependencies.** All are already in `Cargo.lock`, because other crates use them. The file still changes, because it lists what each of our crates needs, and all commands use `--locked`. No other package or version may change, except that `uuid` now needs `serde_core`:

| Crate | Used by | For |
|---|---|---|
| `serde` 1, `serde_json` 1 (with `float_roundtrip`), `uuid` 1 (with `serde`) | `beta-pack` | Reading and writing JSON |
| `wasm-bindgen` 0.2, only for WASM as in `beta-core` | `beta-pack` | The reader in TypeScript. `console_error_panic_hook` is not needed: `beta-core` sets it. |
| `sha2` 0.11 | `beta-ingest` | The name of a copy |
| `flate2` 1 | `beta-server` | Compressing a pack |

### Target Files to Create/Modify

#### Step 1: Backups

| # | File | Action | What |
|---|---|---|---|
| 1 | `app/scripts/db.mjs`, `app/package.json` | Modify | [`db:backup` and `db:restore`](#backup-and-restore) |
| 2 | `.gitignore` | Modify | `/data/` and `/backups/` |

#### Step 2: The crate `beta-pack`

| # | File | Action | What |
|---|---|---|---|
| 3 | `crates/beta-pack/Cargo.toml`, `Cargo.lock` | Create, modify | `cdylib` and `rlib`, as `beta-core` |
| 4 | `crates/beta-pack/src/lib.rs` | Create | The modules, with the same `deny` list as `beta-core`: a pack can be damaged, so the reader must not crash |
| 5 | `crates/beta-pack/src/object.rs` | Create | From `beta-db/src/load.rs`: `Loaded`, `Stored`, `Links`, `objects_of`, and reading a climb or an area from them |
| 6 | `crates/beta-pack/src/tree.rs` | Create | From `beta-db/src/tree.rs`: `Child`, `Step`, `Above`, `MAX_PATHS`, `walk`, and the part of `above` after the query, as [`above`](#making-an-answer) |
| 7 | `crates/beta-pack/src/photo.rs` | Create | From `beta-db/src/photo.rs`: `Image` and `LoadedPhoto` |
| 8 | `crates/beta-pack/src/json.rs`, `credit.rs` | Create | From `beta-server`, with their tests |
| 9 | `crates/beta-pack/src/answer.rs` | Create | From `beta-server/src/lib.rs`: [the functions that make an answer](#making-an-answer) |
| 10 | `crates/beta-db/Cargo.toml`, `src/load.rs`, `tree.rs`, `photo.rs` | Modify | Keep only the queries. `pub use` of the moved types, so that the imports and tests don't change. |
| 11 | `crates/beta-server/Cargo.toml`, `src/lib.rs` | Modify | Use `beta-pack` |
| 12 | `crates/beta-server/src/json.rs`, `credit.rs` | Delete | Moved |
| 13 | `app/package.json` | Modify | `check:rust` also runs clippy for `beta-pack` and WASM |

#### Step 3: Copies of the photos

| # | File | Action | What |
|---|---|---|---|
| 14 | `crates/beta-ingest/migrations/0007_photo_copies.sql` | Create | [`photo_copy`](#the-table-photo_copy) |
| 15 | `crates/beta-ingest/Cargo.toml`, `Cargo.lock` | Modify | `sha2` |
| 16 | `crates/beta-ingest/src/http.rs` | Modify | [`fetch_image`](#loading-the-images). It shares the retry loop with `fetch`. The test server must accept a GET, which has no `content-length`. |
| 17 | `crates/beta-ingest/src/copies.rs` | Create | [Which copies are missing, and storing them](#loading-the-images) |
| 18 | `crates/beta-ingest/src/lib.rs` | Modify | The new module |
| 19 | `crates/beta-ingest/src/commons.rs` | Modify | The comment at the top: images are loaded now |
| 20 | `crates/beta-ingest/src/main.rs` | Modify | Loads the copies after the import. Reads `BETA_PHOTOS`. |
| 21 | `crates/beta-ingest/src/report.rs` | Modify | How many copies are new, and which images could not be loaded, with the reason |
| 22 | `app/scripts/db.mjs` | Modify | Sets `BETA_PHOTOS` to `data/photos` in the repository, if it is not set |
| 23 | `crates/beta-ingest/tests/common/mod.rs` | Modify | `photo_copy` in `TABLES` |
| 24 | `crates/beta-ingest/tests/copies.rs` | Create | The [cases for copies](#test-cases) |

#### Step 4: The server and the reader

| # | File | Action | What |
|---|---|---|---|
| 25 | `crates/beta-pack/src/format.rs`, `lib.rs` | Create, modify | [The format](#the-format-of-a-pack) as the type `Pack`, for writing and reading |
| 26 | `crates/beta-pack/src/reader.rs`, `lib.rs` | Create, modify | [The reader](#the-reader), with unit tests |
| 27 | `crates/beta-db/src/pack.rs`, `lib.rs` | Create, modify | [Loads a pack](#loading-a-pack). `Error::TooLarge`. |
| 28 | `crates/beta-db/src/load.rs` | Modify | [`resolve_all`](#loading-a-pack) for many IDs. `resolve` uses it. The functions that load links and objects become `pub(crate)`, and `load_current_lines` also loads the times. |
| 29 | `crates/beta-server/Cargo.toml`, `Cargo.lock` | Modify | `flate2`, and `fs` for `tokio` |
| 30 | `crates/beta-server/src/packs.rs`, `lib.rs` | Create, modify | The [two requests](#sending-packs-and-images). `check` also reads `photo_copy`, after the other tables. |
| 31 | `crates/beta-server/src/error.rs`, `main.rs` | Modify | `TooLarge` with 422, and `MissingFile` with 500 and the name in the log. Reads `BETA_PHOTOS`. |
| 32 | `crates/beta-server/tests/shared/mod.rs`, `api.rs` | Create, modify | The helpers and data sets that `api.rs` and `packs.rs` share. It includes `common` of `beta-ingest`, as `api.rs` does today. |
| 33 | `crates/beta-server/tests/packs.rs` | Create | The [cases for packs](#test-cases) |
| 34 | `fixtures/api/pack.json`, `fixtures/README.md` | Create, modify | The pack of the made-up region, written by the same test as the other files. The helper `get` checks the start of an answer, so packs need their own. |

#### Step 5: The WASM package

| # | File | Action | What |
|---|---|---|---|
| 35 | `crates/beta-pack/src/boundary.rs`, `lib.rs`, `Cargo.toml`, `Cargo.lock` | Create, modify | [`PackReader`](#the-reader), only for WASM, and `wasm-bindgen` |
| 36 | `app/scripts/build-wasm.mjs` | Modify | Builds [both packages](#building-the-second-package) and prints both sizes |
| 37 | `app/wasm-tests/pack.test.mjs` | Create | The [cases for WASM](#test-cases) |
| 38 | `app/scripts/check-packs.mjs` | Create | [Compares packs with the server](#comparing-all-data) |
| 39 | `app/package.json` | Modify | `check:packs` |
| 40 | `.claude/skills/build-wasm/SKILL.md` | Modify | Two packages, and when which one changes |
| 41 | `.claude/agents/wasm-boundary-reviewer.md` | Modify | `beta-pack`: JSON texts are its only exchange with TypeScript. It may also run `cargo test -p beta-pack`, and checks both crates for WASM. |

#### Step 6: Documentation

| # | File | Action | What |
|---|---|---|---|
| 42 | [`README.md`](../../README.md) | Modify | The commands, the folder of the photos, and when to make a backup: before an import, and before the volume of the database is deleted |
| 43 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, the commands, and `beta-pack` in the architecture and in the folder structure |
| 44 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§4](../FEATURES.md#4-architecture-overview): the crate, packs without tiles, and packs as files next to SQLite. [§5](../FEATURES.md#5-core-data-model-sketch): the table, who applies the rules offline, and where photos come from. |
| 45 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 11 with a link, step 12 without SQLite for packs, `check:packs` in the box about new regions, and the [notes for later steps](#notes-for-later-steps) |
| 46 | [1a](phase-1a-osm-import.md#the-database), [1c](phase-1c-read-api.md), [1d](phase-1d-area-and-climb-screens.md) and [1f](phase-1f-topo-viewer.md) | Modify | Links to this design where they say that step 11 decides, or needs backups |
| 47 | [`import-storage-and-sync-notes.md`](../research/import-storage-and-sync-notes.md) | Modify | The point for step 11 is decided. Records cross to TypeScript as JSON text. The measured sizes. |
| 48 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements of packs and of the phone |
| 49 | `.claude/rules/rust-core.md` | Modify | `beta-pack` in the paths, what belongs in which crate, and that `serde` stays out of `beta-core` |
| 50 | `.claude/rules/data-licensing.md` | Modify | `beta-pack` in the paths. `import:commons` also loads images. A copy is sent only with its credit in a pack, and never after the photo is gone. |
| 51 | `.claude/rules/angular.md` | Modify | The second package is loaded only for downloaded areas. Packs are files, and SQLite is for what a climber writes. |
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
    /// The children of the areas from `areas_with_first_climbs`.
    pub in_areas: BTreeMap<Uuid, Vec<Child>>,
    /// The climbs of all these lists.
    pub routes: Vec<Loaded<Route>>,
    pub photos: Photos,
}

/// The areas that are not placed and have climbs.
pub fn areas_with_first_climbs(children: &[Child], climb_counts: &BTreeMap<Uuid, i64>) -> Vec<Uuid>;
/// The climbs directly in an area, in the order of its list.
pub fn sorted_routes<'a, 'c>(children: &'c [Child], routes: &'a [Loaded<Route>]) -> Vec<(&'c Child, &'a Loaded<Route>)>;
/// The files on which these climbs have a line, each once.
pub fn files<'a>(routes: impl Iterator<Item = &'a Loaded<Route>>) -> Vec<String>;

/// The answer of `/v1/areas`. Only the server needs it.
pub fn areas<'a>(start: Option<Uuid>, children: &[Child], areas: &'a BTreeMap<Uuid, Loaded<Area>>, climb_counts: &BTreeMap<Uuid, i64>) -> Answer<'a>;
/// `None` if the area itself is not in `areas`.
pub fn area(parts: &AreaParts) -> Option<Answer<'_>>;
pub fn route<'a>(route: &'a Loaded<Route>, above: &Above, areas: &'a BTreeMap<Uuid, Loaded<Area>>, photos: &'a Photos) -> Answer<'a>;
/// `None` if no climb has a line on it.
pub fn photo(photos: &Photos) -> Option<Answer<'_>>;

// tree.rs
/// From links of a child, its parent, and `is_placed`. Sorts them by child and parent, with
/// an empty parent last as in PostgreSQL, because only the first 10 paths are kept.
pub fn above(id: Uuid, links: Vec<(Uuid, Option<Uuid>, bool)>) -> Above;
```

`Photos` is the struct of today's server. Its queries stay there, and `Photos::new` leaves out climbs that are gone. The server needs the climbs of an area to know its files, so it calls `files` with the sorted climbs, loads the photos, and then calls `area`. It sends an `Answer` with `axum::Json`, as today. The reader uses `serde_json::to_string`, which gives the same text.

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
    bytes       integer NOT NULL
);
CREATE INDEX photo_copy_name ON photo_copy (name);

COMMENT ON TABLE photo_copy IS
    'Copies of photos from Wikimedia Commons. Each photo has its own author and license, in commons_photo.metadata.';
```

#### Loading the images

```rust
// http.rs
pub struct FetchedImage { pub content_type: String, pub bytes: Vec<u8> }
/// Tries again after each of the `delays` if the server has a temporary error. A GET, without
/// redirects, and with at most 30,000,000 bytes.
pub fn fetch_image(server: &Server, delays: &[Duration]) -> Result<FetchedImage, Error>;

// copies.rs
pub struct Wanted { pub file: String, pub uploaded_at: String, pub image: beta_db::photo::Image }
/// A row of `photo_copy`.
pub struct SavedCopy { pub file: String, pub uploaded_at: String, pub name: String, pub width: u32, pub height: u32, pub bytes: u32 }
/// Photos of the region without a current copy, or whose file is not in the folder with all its bytes.
pub async fn wanted(pool: &PgPool, region: &Region, folder: &Path) -> Result<Vec<Wanted>, Error>;
/// Checks the type and writes the file. `fetch` is `fetch_image`, or a stand-in in the tests.
pub fn save(wanted: &Wanted, folder: &Path, fetch: impl Fn(&str) -> Result<FetchedImage, Error>) -> Result<SavedCopy, Error>;
pub async fn store(pool: &PgPool, copies: &[SavedCopy]) -> Result<(), Error>;
```

1.  After the import has written `commons_photo`, `wanted` reads what is missing. It uses `commons_store::files` and `beta_db::photo::photos`, which already leaves out photos that are gone or have no complete credit.
2.  The connection is closed while images are loaded, as it is during the other requests.
3.  Only `image/jpeg`, `image/png` and `image/webp` are accepted, with the endings `.jpg`, `.png` and `.webp`. An image must not be empty. Anything else, and an image that is too large, is an entry in the report.
4.  The file is written under a temporary name in the same folder and then renamed. A file that exists already with the same length is kept. The import creates the folder. If a file can't be written, the import stops.
5.  `store` writes the rows in one transaction, and replaces those of older versions. **Changed on 2026-12-31:** the images are loaded and stored in groups of 20, so an interrupted import does not load all of them again. A row whose photo got another upload time since then is harmless, because it is not sent.

`import:commons -- <region> --file <answer>` [loads no images](#copies-of-the-photos). If something fails after point 1, the message says that the credits are saved and the copies are not. Without `BETA_PHOTOS`, `import:commons` and the server stop with a message, as without `DATABASE_URL`. The other imports don't read it.

The host of an address is not checked again, because the import did that.

#### The format of a pack

```json
{
  "format": 1,
  "license": { "name": "ODbL-1.0", "url": "https://opendatacommons.org/licenses/odbl/1-0/" },
  "attribution": [{ "text": "© OpenStreetMap contributors", "url": "…" }, { "text": "OpenBeta", "url": "…" }],
  "area": "…-aaa",
  "inside": [["…-aaa", "area"], ["…-ccc", "route"]],
  "around": [["…-bbb", "area"]],
  "old_ids": [["…-ddd", "…-ccc"]],
  "links": [["osm/way/1076870451", "…-ccc", true]],
  "tree": [["…-ccc", "…-aaa", 3, true]],
  "osm": [{
    "kind": "way", "id": 1076870451, "version": 4, "edited_at": "…", "latitude": 43.9, "longitude": -73.06,
    "tags": {}, "nodes": [1, 2], "members": [["way", 11]], "license": "ODbL-1.0", "synced_at": "…"
  }],
  "openbeta": [{
    "kind": "climb", "uuid": "…", "parent": "…", "latitude": 43.9, "longitude": -73.06,
    "fields": {}, "license": "CC0-1.0", "synced_at": "…"
  }],
  "photos": [{
    "file": "North Overhangs base.jpg", "uploaded_at": "…", "synced_at": "…", "width": 4554, "height": 1618,
    "metadata": { "Artist": "…", "LicenseShortName": "CC BY-SA 4.0", "LicenseUrl": "…" },
    "climbs": ["…-ccc"],
    "copy": { "name": "<64 digits>.jpg", "width": 1920, "height": 682, "bytes": 782339 }
  }]
}
```

*   **`old_ids`:** an old ID and its current ID. The second one is never an old ID itself.
*   **`links`:** the source, the ID, and whether the source is its main object.
*   **`tree`:** child, parent or `null`, the order along the wall or `null`, and `is_placed`.
*   **`copy`** is `null` if there is no current one.
*   **`nodes` and `members`** have the order of the source, and a member has no role, because `beta-core` does not use it. All other lists are sorted by their first values, so two packs of the same data are the same text. The reader must not rely on the order.
*   `latitude`, `longitude`, and `parent` of OpenBeta can be `null`. `license` is the text that `beta-core` has for each source.
*   The credit of a photo is in `metadata`, unchanged. The reader makes plain text from it, as the server does.
*   A pack has no names of mappers, because the database does not store them.

#### Loading a pack

`beta_db::pack::load(db, area) -> Result<Option<Pack>, Error>`, with the type `Pack` of `beta-pack`, in the same transaction settings as the other requests:

1.  **Inside:** all IDs below the area, with `UNION`, which ends a loop. Count the climbs, and stop with `Error::TooLarge` if there are more than 10,000. At this point, nothing else has been loaded.
2.  **Photos:** the files of the climbs inside, from `photo_link`, and all climbs on them.
3.  **Around:** all areas above **any** ID inside, and the climbs from point 2 that are not inside.
4.  **Objects:** the links of all these IDs, and their objects with the functions of `load.rs`, without those that are gone. Also the current ways that are members of a relation, from `load_current_lines`. A link can lead to an object that is gone: the reader skips it, as the server does.
5.  **Old IDs:** from each ID inside, go to its sources that are not the main one, and from there to the ID that has this source as its main one, and so on. Keep those for which `resolve_all(db, ids: &[Uuid]) -> Result<BTreeMap<Uuid, Uuid>, Error>` gives an ID inside. It takes both kinds. `resolve` still checks the kind.
6.  **Photos** with a complete credit that are not gone, each with its copy if that has the same version.

The number of queries does not depend on the size of the area.

#### Sending packs and images

`router(pool: PgPool, photos: PathBuf)` keeps both in one state. With `FromRef`, the handlers of today still get only the `PgPool`.

*   **A pack** is compressed with level 6 if `Accept-Encoding` names `gzip` without `q=0`. The answer then has `Content-Encoding`, and always `Vary: Accept-Encoding`.
*   **An image is sent if at least one photo with this copy** is not gone, has a complete credit, has the upload time of the copy, and has a line of a climb (added on 2026-12-31). That uses `photo::photos`, so the rule is the same as for all other answers. A name that is not in `photo_copy` never reaches the file system.

#### The reader

```rust
// reader.rs
/// `OtherFormat` has the number of the pack.
pub enum ReadError { OtherFormat(u64), Damaged(String) }

impl Reader {
    /// `images` is put before the name of each image.
    pub fn new(pack: &str, images: &str) -> Result<Reader, ReadError>;
    /// The JSON texts that the server sends. `None` if it is not inside.
    pub fn area(&self, id: &str) -> Option<String>;
    pub fn route(&self, id: &str) -> Option<String>;
    pub fn photo(&self, file: &str) -> Option<String>;
}
```

*   **`format` is read first and alone,** so another format gives `OtherFormat` even if the rest has changed.
*   The only image of a photo is its copy, with the address `<images><name>`. Without a copy, the list is empty.
*   The tree can have a loop, if the database has one or the pack is damaged. Every walk still ends, as in the server.
*   A photo is inside if a climb inside has a line on it.

In TypeScript:

```ts
class PackReader {
  /** Throws an error with the message `other format: …` or `damaged: …`. */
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

`z` is smaller, but [a quarter slower](#what-we-have-already-tried). The package contains `beta-core` with its exports and its start function, so `beta-pack` must not define a second start function. The app must import only `PackReader` from it. It also contains the grade tables, so their license notice is copied next to it. `angular.json` does not change yet: the package gets into the app in step 12, with its first use. Until then, `npm start`, `npm test` and `npm run build` build only `beta-core`, and `npm run wasm` builds both.

#### Comparing all data

`check:packs` needs `npm run server`. It asks for the pack of each area directly below the start area, or for one area with `-- <id>`. Then it asks the server for every ID inside, every old ID and every photo, 8 at a time. In both texts, it replaces each `"images":[…]` with an empty list, without parsing them, because `JSON.parse` turns `50.0` into `50`. Then it compares the texts. It also checks that each image of the reader is the copy in the pack. It prints the counts, the sizes and the times, the photos without a copy, and the first 10 differences. It ends with exit code 1 if there is a difference.

#### Backup and restore

In `db.mjs`:

*   **`backup`:** `docker exec beta-bank-db pg_dump -U postgres -Fc beta_bank`, with its output directly into `<name>.part`. It is renamed if the exit code is 0, and deleted otherwise. Prints the path and the size.
*   **`restore <file>`:**
    1.  Create `beta_bank_restored_<time>` from `template0`, and run `pg_restore --exit-on-error --single-transaction` with the file as input.
    2.  Stop if `climbing_id` is empty.
    3.  In one transaction, rename `beta_bank` to `beta_bank_before_<time>`, and the restored database to `beta_bank`.
*   **If something fails** during `restore`, it deletes the database that it created, and nothing else. If something is connected to `beta_bank`, PostgreSQL refuses to rename it: the command then says that the server must be stopped. It never ends connections of others.
*   The time is in UTC, such as `20261231_150000`.

#### The trial on the phone

A page that is not committed, served from the computer, and opened in Chrome on the phone with `adb reverse`. It loads the package and the pack of Kentucky, reads it 5 times, and asks for "Long Wall". It shows the times and the memory. Expected: about the same as in the [first trial](#what-we-have-already-tried) with a temporary reader, and at most 500 ms for the first reading, without loading, and 50 MB of memory. If a limit is missed, stop and ask the author.

### Test data

| File | Content |
|---|---|
| `fixtures/api/pack.json` | The pack of the made-up Red River Gorge from the test `whole_answers_are_those_of_the_files`, with IDs such as `00000000-0000-0000-0000-000000000001`, as in the other files. The copies are made up: their names are the SHA-256 values of short texts. |
| `tests/shared/` of `beta-server` | The data sets `example` and `lana` of `api.rs`, both regions together, and the [special cases](#test-cases). `lana` has no OpenBeta data and so no tree: for packs, it also imports `second_openbeta`. |

No image is committed. The tests of copies use a few bytes, and a stand-in for the download.

### Test cases

**Copies** (step 3):

| Case | Expected |
|---|---|
| Import with 4 photos | 4 files and 4 rows. The name is the SHA-256 value of the content. |
| Import again | No image is loaded |
| A file was deleted from the folder, or is cut off | Only this image is loaded again |
| Import from a saved answer | No image is loaded |
| A photo has a new upload time | Its image is loaded, the row is replaced, and the old file stays |
| The same, but the download fails | The report has the photo, the exit code is 0, and the photo is in the pack without a copy |
| HTTP 404, a redirect, `text/html`, an empty image, one that is too large | In the report, no file, no row |
| A photo without a credit; one that is gone | Not loaded |
| A photo that is 1,500 pixels wide; one with 4,000 | The original; the one with 1920 |

**Packs** (step 4). "Same" means: for every ID inside, every old ID and every photo, the reader and the server give the same text, after each list of images is emptied in both. The image of the reader is the copy. Each case first checks that the pack has the expected numbers of climbs and photos, so that an empty pack fails:

| Case | Expected |
|---|---|
| The made-up region, and each area in it as a pack of its own | Same |
| Falls of Lana, and each area in it | Same |
| Both regions, with the pack of USA | Same, also the counts |
| A crag in two areas, and a pack of only one of them | Same. Both paths are there. |
| A photo with a climb from another area | The photo has all lines. The reader does not answer for the other climb. |
| A climb with an object that is gone; a climb with a pitch that is gone | Same |
| A climb whose objects are all gone | It is not in the pack, and the reader gives `None` |
| A photo without a copy, and one with an older version | Same. The list of images of the reader is empty. |
| A climb with more than 10 paths, made by hand with SQL | Same |
| An old ID that leads to another old ID | It leads to the climb with the current ID |
| A loop in the tree, made by hand | The pack is made, and the reader answers |
| An area above; the ID of a climb asked as an area; a text that is not an ID | `None` |
| Two packs of the same data | The same text |
| 10,001 climbs, made by hand with SQL; 10,000 | 422; 200 |
| An unknown ID, a climb, and an old ID of an area | 404, 404, the pack of the area with the current ID |
| With `Accept-Encoding: gzip`, with `gzip;q=0`, and without it | The same content, compressed only in the first case |
| An image; an unknown name; `../` in the name; a photo that is gone, has lost its author, has an older version, or has no line any more | The bytes with their type; 404 for all others |
| A row without its file | 500, and the log names the file |
| `check` with a database without `photo_copy` | An error that names the table |
| Every object and photo of a pack | Has a source, a license and `synced_at`. Every photo has an author after reading. |

**The reader** (step 4, without a database):

| Case | Expected |
|---|---|
| `format` 2, with other fields; `format` 0 | `OtherFormat` |
| Not JSON, a text that ends early, no `format` | `Damaged` |
| An unknown field, an unknown kind of object, a link to an unknown source | Read, without the unknown part |
| A link to an object that is not in the pack; a parent that is not in the pack | An answer without the missing part |

**WASM** (step 5):

| Case | Expected |
|---|---|
| `fixtures/api/pack.json` | The answers in `region.json`, `long-wall.json`, `crag.json`, `climb.json` and `photo.json`, apart from the images |
| Another format, and a damaged pack | Errors with `other format: …` and `damaged: …` |

### Verification Plan

Start with the database of [Phase 1f](phase-1f-topo-viewer.md#verification-plan), without deleting it. Step 1 makes a backup of it, before step 3 changes it.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| After step 2: `git diff` of `fixtures/api/` | No change |
| Size of the package of `beta-core` | At most 1 KB more than before this phase (69,022 bytes on the computer of the author) |
| Size of the package of `beta-pack` | At most 650 KB |
| Size of the web build | At most 1 KB more. The app does not contain the second package yet. |
| `import:commons -- falls-of-lana` | 4 new copies with 7,095,507 bytes in `data/photos/`. A second run loads no image. |
| `check:packs` | No difference, and no photo without a copy. Kentucky has 303 areas and 3,318 climbs inside, Vermont 10 and 38. |
| Size of the pack of Kentucky | At most 4 MB, and 650 KB compressed. The download with `curl --compressed` has the compressed size. |
| Time for the pack of Kentucky and for that of "The North Overhangs", 10 times each, with a debug build | At most 3 s and 200 ms in the median. If only Kentucky is slower, the check still passes if a release build needs at most 1 s. |
| The reader on the phone | [At most 500 ms and 50 MB](#the-trial-on-the-phone) |
| `db:backup`, then `db:restore` of this file | In step 1, `/v1/areas` gives the same as before, with the same IDs, and the old database is still there under its new name. At the end, `check:packs` passes with a restored database too. |
| `db:restore` while the server runs; with a file that is no backup | Says what to do; an error. Both leave the database as it was. |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts and sizes can differ. The author explains every difference.

**Result on 2026-12-31:** everything is as expected ([measurements](../research/osm-openbeta-data-coverage.md#packs)), with these differences and additions:

*   **What nobody had tried before works:** swapping the names of the real database, a crag in two areas, the made-up OpenBeta data for the real climbs of Falls of Lana, and `beta-core` with its start function inside the second package.
*   **The package of `beta-pack`** first had 684,735 bytes, more than the limit. `collect()` into maps and sets was the reason, because it adds sorting code for each type. The new file `crates/beta-pack/src/collect.rs` avoids it. The package now has 535,826 bytes, less than in the trial.
*   **The reader on the phone** needs 43 to 46 ms for the first reading of Kentucky, and 14.9 MB. After five readings it has 25.2 MB, because the memory of a WASM package never shrinks.
*   **`sha2` is used without its default features.** They would add the package `const-oid` to `Cargo.lock`.
*   **`beta-core` has two new constants** with the licenses of OSM and OpenBeta, so that a pack and a record have the same text.
*   **The Postgres server of Claude Code** is also connected to the database, and `db:restore` stops because of it, as because of our server.
*   **After a restore,** `db:restore` says to run `import:commons`: an older backup can have a photo that was deleted since then.
*   **`coverage:rust`** gives 99.58% of the lines.
*   **The two agents** found nothing that blocks. After the review, the author added the rule that an [image](#sending-packs-and-images) needs a photo with a line.

### Notes for later steps

File 45 adds these to the build plan. The design of [Phase 2b](phase-2b-downloads.md) has the decisions of step 12:

| Step | Note |
|---|---|
| 12, downloads | `PackReader` can answer the requests of the pages, with the same JSON, but not `/v1/areas`: downloads need a page of their own. Decide what a link to something outside the pack shows, and what happens if two packs overlap. If an image gives 404, load the pack again. The viewer and the preview read `images[0]`: they must handle an empty list. Show the age of a pack, because a deleted photo or a new hazard changes only with a new download. |
| 12 | The app asks before it loads the images, with the sum of their sizes from the pack. If the climber should see the size before any download, add a request for it. |
| 12 | Add the second package to `angular.json`, with its license notice, and load it only for a downloaded area. Build it before `start`, `test` and `build` too. |
| 12 | Lists can now prefer a grade that was recorded in the chosen system. This changes `beta-core`, and then also the pages online. |
| 13, map | The tiles of an area are a separate file next to the pack. The design is in [Phase 2c](phase-2c-map-view.md): a pack names the map file of each of its regions. |
| 14, search | The index can be made from a pack on the phone. A search over several downloads must not load all packs: Kentucky needs 15 MB of memory. The design is in [Phase 2d](phase-2d-search-and-filters.md#where-the-index-comes-from): the index is only in memory, and the packs are opened one after the other. |
| 16, ticks | Backups exist since step 11. The other points of this step stay. Packs have the old IDs, so a tick with an old ID finds its climb offline too, unless the climb is gone from all sources. |
| 25, accounts | Limits for requests of packs. Making one must not hold up the other requests, for example with `spawn_blocking`. |
| Before the first release | From then on, old packs are on phones: decide which older formats the reader still accepts |
| 29, deltas | Files of images never change. The lists of a pack are sorted, so two packs can be compared. |
| First deployment | Backups by a timer and on another computer, and also of `data/photos/`. Delete copies that no photo uses. |
| Each new region | Run `check:packs` |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
