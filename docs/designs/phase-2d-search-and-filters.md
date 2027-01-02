# Phase 2d: Search and Filters

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2027-01-02
*   **Last updated:** 2027-01-02

--------------------------------------------------------------------------------

## Overview

This design adds a page that finds climbs and areas by name, and climbs by grade, type and photo lines. It works without a network for everything that is downloaded. It covers step 14 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise), which is [B4](../FEATURES.md#31-browse-and-discover).

The header of the app gets a link "Search". The page of each area gets a link "Search in this area", which opens the same page limited to that area. Results from the downloads come first, and those of the server are added below them when there is a network.

**What exists today:** the app is an Angular app in the WebView of [Capacitor](https://capacitorjs.com/docs), and also runs as a page in a browser. It shows areas, climbs, photos and a map, from our server or from a [download](phase-2b-downloads.md) on the phone. To find a climb, a climber must know its crag and walk down the tree of areas.

The server and the imports are written in Rust. The crate `beta-core` has the rules about climbs, such as reading grades. The crate `beta-pack` turns stored objects into the JSON answers. It runs on the server, and also in the app as a WebAssembly (WASM) package, which reads downloads. So a rule exists only once.

To try it after this phase, with the database of [Phase 2c](phase-2c-map-view.md#verification-plan), from `app/`:

```sh
npm run db:start
npm run server                  # in one terminal
npm start                       # in another one
```

Open `http://localhost:4200`, tap "Search", and type "creap show".

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack, inside, reader | As in [Phase 2a](phase-2a-region-packs.md#overview): the data of an area as one file, everything in this area, and the code that reads the file |
| Old ID | An ID that [leads to another climb or area](phase-1b-openbeta-import.md#how-ids-stay-the-same) |
| Index | A list of all climbs and areas with only what a search needs. It exists only in memory. |
| Question | The text and the filters of one search |
| Row of the grade table | Each grade covers [one or more rows](phase-0b-data-types-grades-topo.md#reading-grades) of a table, so grades of different systems can be compared. Routes and boulders have a table each, with 108 rows. |
| Topo | A photo with the line of a climb |
| Type | Sport, trad, boulder and so on. In the code it is a "style". |

Steps 1 to 6 are those of [this plan](#order-of-work). Steps from 11 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2027-01-02:**

*   **A search covers the downloads and the server.** The downloads answer at once, and the results of the server are added when there is a network.
*   **There is one search page.** The filter for a sector is the link "Search in this area", and the limit can be removed on the page. Lists of climbs on the page of an area have no filters of their own.
*   **One typo per word is allowed,** in words of 4 letters or more. Exact matches come first. Accents, upper case and punctuation never matter.
*   **The filters don't apply to the map in this step.**

**Smaller decisions in this document:**

*   [Nothing new is stored on the phone](#where-the-index-comes-from). The index is made from the packs when it is needed.
*   [The results of the server are a list of their own](#two-lists-and-no-merging), so nothing moves under the finger when they arrive.
*   [A climb matches if any of its recorded grades does](#grades), not only the one that lists show.
*   [A span of more than 18 rows is unclear](#grades), such as "3a to 6c".
*   [A climb without a type is unclear](#the-other-filters) as soon as a type is chosen, as one without a grade.
*   [Filters alone are enough](#the-order-of-the-results), without a name. The results are then in the order of their crags.

## The Problem

A climber who hears the name of a climb can't look it up. Without a network, they can't find out either which climbs near them are in their range. Both need a walk through every crag: Kentucky alone has 303 areas.

### What the data has

Measured on 2027-01-02 with the packs of Kentucky (3,318 climbs, 303 areas) and Vermont (38 climbs, 10 areas):

| | Kentucky | Vermont |
|---|---|---|
| Climbs without a name | 20 | 1 |
| Climbs with a second name | 95 | 0 |
| Names of climbs that several climbs share | 20, such as "Creep Show" with 3 | 0 |
| Names with an accent | 2: "Holé Molé" and "Vidal-Bost Memorial Arête" | 0 |
| Names with an apostrophe | 216, of which 11 have the curly form `’` | 3 |
| Climbs without a type | 54 | 1 |
| Climbs with a topo | 0 | 7 |
| Climbs without any grade; with only unreadable ones, such as `3rd` | 41; 5 | 2; 0 |
| The widest readable grade | 13 rows (`V0-1`) | 8 rows (`5.11`) |

*   **Punctuation must not matter.** Nobody types the curly apostrophe of "Emma’s New Shoes".
*   **A result must say where it is,** because names repeat. It does not always help: all three "Creep Show" are 5.10d climbs in "Phantasia".
*   **An ordinary grade is already a span.** `5.10` covers the 10 rows from 5.10a to 5.10d, and a French number such as `6` covers 12.

### What can go wrong

*   **A filter hides a climb because its grade is unknown,** and the climber believes that it does not exist.
*   **A search without a network says nothing about what it did not search,** so "no results" looks like "there is no such climb".
*   **The same climb is listed twice,** because two downloads overlap, or because the server has it too.
*   **Searching needs the memory of several packs.** Kentucky alone needs [15 MB](../research/osm-openbeta-data-coverage.md#packs).
*   **The phone and the server find different things,** because the rules exist twice.
*   **The server learns more about a climber than it must.**

## Goals

1.  **In airplane mode, every climb and area in the downloads that has a name is found by it,** also with one typo in a word of 4 letters or more.
2.  **The results of the downloads are on the screen at most 0.5 s after the last key,** also for the first search after the start of the app, with Kentucky and Vermont on the phone. After that, at most 0.3 s.
3.  **The phone and the server give the same results for the same data.** `check:packs` compares them.
4.  **No climb is left out silently.** Climbs whose grade or type is unclear have their own list with a count, and the page says what was not searched.
5.  **Every climb is listed once in the results.**
6.  **The filter is in the grade system that the climber chose,** and compares rows of the table and not texts.
7.  **Downloads from before this step can be searched** without an update.
8.  **The back button leads to the same results, at the same position.**
9.  **The start of the app gets at most 20 ms slower.**

## Non-Goals

*   **Filters on the map.** Decided by the author. The crags of the map still have [no grades](phase-2c-map-view.md#notes-for-later-steps).
*   **Filters in the lists on the page of an area.** Decided by the author.
*   **Searching in descriptions, first ascents or hazards.** Under 5% of the climbs have a description.
*   **Names of climb and crag together,** such as "chimney long wall". Open "Long Wall" and search in this area.
*   **Sorting by distance** ([B6](../FEATURES.md#31-browse-and-discover), step 30), by quality or by popularity.
*   **Saved searches and a history of searches.**
*   **Grades of single pitches.** Only grades of the whole climb count, as in lists.

## Technical Plan (Architecture)

```text
 +----------------------------- App ------------------------------+
 | Page "Search" --- the question is in the address of the page   |
 |    |                                                           |
 |    |  1. at once                                               |
 |    +--> Downloads --> PackReaders --> PackSearch (WASM)        |
 |    |                    makes the index from the packs, once   |
 |    |  2. if there is a network                                 |
 |    +--> Server: GET /v1/search, without the downloaded areas   |
 +-------------------------------|--------------------------------+
                                 v
 +--------------------------- Server -----------------------------+
 | the same index, made from the same code, kept in memory until  |
 | the next import                                                |
 +----------------------------------------------------------------+

 beta-core::search    the rules: names, typos, grades, types
 beta-pack::search    the index, and the JSON answer
```

### Where the index comes from

**Both sides make the index from packs.** On the phone these are the stored ones. The server loads the pack of each area at the top of the tree with the function that it already has, and does not send it. So one function makes the index, and a download of today can be searched without an update.

**Nothing is stored.** Opening the pack of Kentucky and making its index takes 55 ms on the development computer. This is fast enough to do it when the page "Search" opens. A stored index would be read in 5 to 9 ms, but it would be one more file with a version of its own. An update of the app would have to make it again ([Alternative A](#alternative-a-a-stored-index-file)).

**On the phone:**

*   The page starts making the index when it opens, and not with the first key.
*   **Packs are opened one after the other,** and each is closed before the next one. Only the index of all of them stays in memory. If the pack is already open, because the climber comes from one of its pages, it is used and stays open.
*   **The newest download is first.** A climb or an area that is already in the index is skipped, so overlapping downloads show it once, from [the download that its page comes from](phase-2b-downloads.md#where-an-answer-comes-from).
*   The index stays in memory until the list of downloads changes. So the back button finds it there.
*   A pack that can't be read is marked as such, as everywhere, and the others are searched.

**On the server:**

*   The first search makes the index and keeps it. Every search asks the database for the highest number in `import_run`, which each import of climbs, areas and photos raises in its own transaction. If it has changed, the index is made again.
*   Searches that arrive in the meantime wait for it. Making it runs in `spawn_blocking`, so other requests don't wait.
*   The limit of [10,000 climbs](phase-2a-region-packs.md#the-requests) for a pack does not apply here.

### Names

A name becomes a list of words, and the text of a question too:

1.  Apostrophes are removed: "Emma’s" becomes `emmas`.
2.  `&` becomes the word `and`.
3.  Every other character that is no letter or digit separates two words.
4.  Letters become lower case, and lose their accents: "Holé" becomes `hole`. A small table has the Latin letters of Europe, such as `ß`, `ø` and `ł`. Other alphabets stay as they are. Accents that are [separate characters](phase-1a-osm-import.md#notes-for-later-steps) are removed.

A climb or an area is found if one of its names fits. The best of these counts:

| Order | Fits if | Example for "long wall" |
|---|---|---|
| 1 | The whole name is the same, without spaces | "Long Wall" |
| 2 | The name starts with the text, without spaces | "Long Wall Chimney" |
| 3 | Each word of the text starts a word of the name | "The Gentrification of Long Wall" |
| 4, similar | The same, but words of 4 letters or more may have one typo | "All Logged Out" |

*   **Spaces don't matter for the first two,** so "jacmac" finds "Jac Mac".
*   **The words can have any order** for the last two.
*   **A typo** is one letter too many, one too few, a wrong one, or two neighbours that are swapped. It is compared with the start of each word, so it also works before the whole word is typed.
*   Order 4 is a part of the list with its own heading, "Similar names".
*   **The rule for [matching the sources](phase-1b-openbeta-import.md#which-climbs-are-the-same) stays separate.** It keeps accents, and a change there would change links between climbs.

In a trial, each of 245 names of climbs got one typo in its longest word. 242 of the climbs were still found, and the median was one result. Without this rule, 23 were found.

### Grades

The climber chooses the easiest and the hardest grade, for routes and for boulders separately. The lists have the grades of the [chosen system](phase-1e-grade-system-and-units.md#the-settings-page), and YDS and the V scale without a choice. Each end can stay open.

The filter becomes a span of rows: from the first row of the easiest grade to the last row of the hardest one. Then, for each climb:

| The climb | Result |
|---|---|
| Any of its grades shares a row with the filter | Listed |
| None does, but it has a readable grade | Not listed |
| It has no grade, no readable one, or only ones that cover more than 18 rows | Listed under "Unclear" |

*   **Every recorded grade counts,** not only the one in the list. Otherwise the app would hide a climb that one source puts into the range. For 5.10a to 5.11a in Kentucky, this adds 10 climbs to 904. The row of such a climb can show a grade outside of the filter, and has the [sign for other grades](phase-1d-area-and-climb-screens.md#the-area-page).
*   **Only the filter for its own table counts.** With only a filter for routes, boulders with a readable grade are not listed.
*   **18 rows** is the span of `5.10/11`, two neighbours that sources write as one grade. Today no climb is above it.
*   This is the rule for [grade filters](../FEATURES.md#5-core-data-model-sketch) in the spec. It had left open which grade counts, and what "wide" means.

### The other filters

*   **Type:** one or more of them. A climb fits if it has at least one. A climb without a type goes to "Unclear".
*   **Has topo:** only climbs with a line on a photo that [can be shown](phase-1f-topo-viewer.md#the-credit). On the phone this does not say that the image is complete, because a download can lack some.
*   **In this area:** at any depth, and through every path, because a crag can be in two areas. The area itself is not in the results.

All filters apply together. "Unclear" has the climbs that fit all filters except for what is unknown about them. **Areas are found only by name,** so they are left out as soon as a filter for climbs is set.

### The order of the results

*   **With a text:** by the order of the [table of names](#names), then by name, then by ID.
*   **Without a text:** by the names of the areas above, and in each crag as in [the list of its page](phase-1d-area-and-climb-screens.md#the-area-page). So the climbs of one wall are together, from left to right.

The answer has at most 50 entries in each list, and the count of all. "Show more" asks for 50 more, up to 500. After that the page says "Add a filter to see the others."

### Two lists, and no merging

The page first shows the results of the downloads. Below them, it shows those of the server, without everything that is in a download.

*   **The server leaves them out itself:** the app sends the IDs of the downloaded areas. Otherwise the counts would be wrong, and a page of 50 results could be empty after the app has removed what it already has.
*   **A climb that is new on the server, in an area that is downloaded, is not found.** This is the [rule of Phase 2b](phase-2b-downloads.md#what-the-climber-sees): a downloaded area comes only from its download. The date of the download is above the results.
*   **The server is not asked** if the search is limited to an area that is completely in a download.

### What the climber sees

```text
+----------------------------------+
| Beta Bank                        |
|      Search  Downloads  Settings |
| Search                           |
| [ creap show                   ] |
| In Red River Gorge      [Remove] |
| > Filters (2)                    |
|                                  |
| In your downloads                |
| From your download of 31 Dec 2026|
| 3 climbs                         |
| Similar names                    |
| Creep Show                5.10d >|
| Sport                            |
| Phantasia, Northern Gorge        |
| ...                              |
| Unclear grade or type (2)        |
| ...                              |
| Not in your downloads            |
| No results                       |
| Data from © OpenStreetMap ...    |
+----------------------------------+
```

*   **The filters** are behind "Filters", which says how many are set: "Type" with a box for each type, "Routes from … to …", "Boulders from … to …", and "Has a topo". "Clear filters" removes all.
*   **If the hardest grade is below the easiest,** the other one is set to the same grade.
*   **A climb looks as in every list,** with its [marks for dangers](phase-1d-area-and-climb-screens.md#the-area-page). Below it are the names of its crag and the area above that. If an area above it has a hazard, it has the mark "Hazard in this area".
*   **If another name of the climb fits,** the row says so: "Also called: …".
*   **The page searches 250 ms after the last key.** There is no button for it.
*   **The question is in the address of the page,** and each change replaces it. So the back button, a reload and a copied address lead to the same results.

| Case | The page shows |
|---|---|
| No text and no filter | "Type a name, or choose a filter." |
| No results in a list | "No results" |
| No downloads, or not in the Android app | Only the results of the server, without the two headings |
| The server does not answer, with downloads | The results of the downloads, and "Can't reach the server. Only your downloads were searched.", with "Try again" |
| The server does not answer, without downloads | The usual error with "Try again" |
| The server is not asked | Only the results of the downloads, without the two headings |
| A download can't be read | "Kentucky can't be searched. Update it.", with a link to the downloads |
| Downloads of different dates | The [date](phase-2b-downloads.md#what-the-climber-sees) of the oldest one, with the warning from day 30 on |
| The address names an area that nobody knows | "This area was not found.", and "Search everywhere" |

### What the server learns

The server gets the text, the filters, the area and the IDs of the downloaded areas. It already knows the last ones, because it has sent them. It sends no name to anyone else and writes no text of a search into a log. Nothing is sent before 250 ms without a key, and nothing at all if the area is downloaded.

### What we have already tried

On 2027-01-02, with a throwaway index in a copy of `beta-pack`, and the packs of the real server. "Computer" is the development PC with Node 26.

| What | Result |
|---|---|
| Opening the pack of Kentucky, making its index, and closing it, as WASM on the computer | 55 ms (median of 7). Vermont: 1 ms. |
| Only making the index, from an open pack | 38 ms |
| Reading a stored index of Kentucky, 1.47 MB as JSON | 9 ms the first time, then 5 ms |
| One search over all 3,621 names, as WASM | 0.1 to 0.3 ms without typos, 1 to 2 ms with one |
| Memory of the package: after opening Kentucky; with both indexes made; with Kentucky open again | 14.9 MB; 14.9 MB; 28.6 MB |
| The same after 5 more times | 28.6 MB |
| Size of the package with the trial code | 569,091 bytes, 36,182 more than today |
| Making the index natively, as a debug build: reading the pack, and the index | 94 to 112 ms, and 136 to 141 ms |
| The server sends the pack of USA, with both regions, as a debug build | 0.28 to 0.30 s |

**Not tried:**

*   **The times on the phone.** The phone was locked during the trial. Opening Kentucky took [43 to 46 ms there and 30 ms on the computer](../research/osm-openbeta-data-coverage.md#packs), so we expect about 80 ms for its index. Step 2 measures it before the app is built on it.
*   **Regions with other alphabets.**

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | The rules for names, typos, grades and types. Making an index from a small pack, old IDs, overlapping packs, and the order. |
| Database | `/v1/search`, and that an import is found without a new start of the server. `check:packs` compares the answers of packs with those of the server. |
| WASM | `PackSearch` with the pack in `fixtures/api/` gives the answer of the server in the same folder |
| Angular | The services with stand-ins, and each case of the page |
| Browser | Searching online and from a download without a server, the back button, and a narrow window |
| By hand | Speed and the keyboard on the phone, in airplane mode |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| The index is slower on the phone than expected | Step 2 measures it | Above 250 ms for Kentucky, tell the author, and consider [Alternative A](#alternative-a-a-stored-index-file) |
| A climber has many large downloads, and the first search is slow | Not detected | The index is made when the page opens. Ten areas like Kentucky would need about 0.8 s. The page shows "Loading…" in the meantime. |
| The memory of the package never shrinks, and the phone closes the app in the background | The [Verification Plan](#verification-plan) measures it | At most two packs at a time are open. In the trial it stayed at 28.6 MB. |
| A similar name hides the right one | The trial with 245 names | Exact results come first, and similar ones have their own heading |
| Short common words give many similar names: "hole mole" finds 1 climb and 35 similar ones | Known from the trial | See [open question 1](#open-questions) |
| A climber takes "no results" for a proof that a climb does not exist | Not detected | The page says which downloads were searched, and if the server was not reached |
| A filter for the grade hides a climb whose source is wrong | Not detected | All sources count, and unclear ones are listed |
| The index of the server gets too large with more regions | Measured with each new region | Fine for some 10,000 climbs. After that, the names belong into the database ([Alternative B](#alternative-b-postgresql-searches-on-the-server)). |
| Many requests, one for each pause while typing | Not detected | 250 ms without a key, and the app keeps answers for 5 minutes. Step 25 limits requests. |
| A search text is stored by someone in between | Not detected | Today the server logs no addresses. Step 25 decides what a public server logs, and must leave these out. |
| The header is too wide for three links on a narrow phone | A browser test with 320 pixels | The links go to a second line |

## Alternatives Considered

### Alternative A: A stored index file

*   **Pros**: The first search needs 5 to 9 ms in place of 55 ms for each large download, and no pack is opened.
*   **Cons**: 1.5 MB more for Kentucky, and one more file with a version. Downloads from before this step have none, so the app must be able to make it from the pack anyway. A better rule for names would need new files.
*   **Reason for Rejection**: Making it when it is needed is fast enough, and always follows the rules of the current app. It can be added later without a change to what the climber sees.

### Alternative B: PostgreSQL searches on the server

*   **Pros**: Needs no memory in the server, and [`pg_trgm`](https://www.postgresql.org/docs/18/pgtrgm.html) finds similar names in millions of rows.
*   **Cons**: Its rule for "similar" is another one than ours, so the phone and the server would give different results. Grades are not stored as rows, so each import would have to write a table for the search.
*   **Reason for Rejection**: The same code on both sides can be compared. With today's 3,356 climbs, a search needs about 2 ms.

### Alternative C: The app loads the index of the server

*   **Pros**: Every search is fast, and no text leaves the phone.
*   **Cons**: 121 KB compressed for Kentucky alone, and it grows with each region. It is loaded again after each import.
*   **Reason for Rejection**: Too much data with a weak network for a few searches.

### Alternative D: One list with the results of both

*   **Pros**: The best result is always at the top, wherever it is from.
*   **Cons**: The list changes when the server answers, and a tap can hit another climb than intended. The app would have to sort again.
*   **Reason for Rejection**: Nothing moves with two lists, and the climber sees which results work at the crag.

### Alternative E: Only the downloads

*   **Pros**: No request, no index on the server, and much less work.
*   **Cons**: No search in the browser, and no way to find an area that is not downloaded yet.
*   **Reason for Rejection**: Rejected by the author.

### Alternative F: Two typos in long words

*   **Pros**: In a first trial with 255 names it found 90% of the misspelled ones in place of 84%. That trial counted two swapped letters as two typos.
*   **Cons**: More results that look unrelated, and one more rule.
*   **Reason for Rejection**: Rejected by the author. Counting a swap as one typo brought most of the gain.

### Alternative G: Filters in the lists of an area

*   **Pros**: The climber stays on the page of the crag.
*   **Cons**: Two places with the same filters.
*   **Reason for Rejection**: Rejected by the author. Without a text, the results of the search page have the order of the wall too.

### Alternative H: A library for searching

*   **Pros**: [`tantivy`](https://github.com/quickwit-oss/tantivy) or [`fst`](https://github.com/BurntSushi/fst) can search millions of names.
*   **Cons**: The package for the app grows, and `tantivy` needs threads and files.
*   **Reason for Rejection**: Looking at all 3,621 names takes at most 2 ms.

## Detailed Implementation Plan

### Order of work

1.  **The rules** (files 1 to 6). `check:rust`, `coverage:rust`, `wasm` and `test:wasm` pass.
2.  **The index** (files 7 to 15). The same checks pass. Then [measure it on the phone](#a-trial-on-the-phone).
3.  **The server** (files 16 to 25). `check:rust`, `test:db`, `test:wasm` and `check:packs` pass.
4.  **The services of the app** (files 26 to 32). `lint` and `test` pass.
5.  **The page "Search"** (files 33 to 44). `lint`, `test`, `build` and `test:e2e` pass, also on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
6.  **Phone and documentation** (files 45 to 53): the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them. There are no new packages. `axum` gets its feature `query`, and `serde_json` its feature `raw_value`.

### Target Files to Create/Modify

#### Step 1: The rules

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/search.rs`, `lib.rs` | Create, modify | [Names, grades and types](#the-rules-in-beta-core) |
| 2 | `crates/beta-core/src/grade.rs` | Modify | `System::steps`: all grades of a system from easy to hard, each once. Font in upper case, as in `convert`. |
| 3 | `crates/beta-core/src/route.rs` | Modify | `Style::name` and `Style::from_name`, with the texts of the API |
| 4 | `crates/beta-pack/src/json.rs` | Modify | Its function `style` calls `Style::name` |
| 5 | `crates/beta-core/src/boundary.rs` | Modify | The export `gradeSteps(system)`, which is empty for an unknown system |
| 6 | `app/wasm-tests/smoke.test.mjs` | Modify | `gradeSteps` |

#### Step 2: The index

| # | File | Action | What |
|---|---|---|---|
| 7 | `crates/beta-pack/src/search.rs`, `lib.rs` | Create, modify | [`SearchIndex`, `Question` and the answer](#the-index-in-beta-pack) |
| 8 | `crates/beta-pack/src/reader.rs` | Modify | `Reader::from_pack`, which `Reader::new` calls after parsing. `Reader::add_to(&self, index)`. |
| 9 | `crates/beta-pack/src/map.rs` | Modify | `above` is `pub(crate)` |
| 10 | `crates/beta-pack/src/json.rs`, `answer.rs` | Modify | `Content::Search`, and `climb_summary` is `pub(crate)` |
| 11 | `crates/beta-pack/src/boundary.rs` | Modify | The class `PackSearch` |
| 12 | `crates/beta-pack/Cargo.toml`, `Cargo.lock` | Modify | `raw_value` |
| 13 | `app/wasm-tests/pack.test.mjs` | Modify | `PackSearch` with `pack.json` |
| 14 | `app/src/app/core/pack-reader.ts` | Modify | Only the types, so that the package still fits |
| 15 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The times on the phone |

#### Step 3: The server

| # | File | Action | What |
|---|---|---|---|
| 16 | `crates/beta-db/src/pack.rs` | Modify | `load` gets the largest number of climbs as an `Option`. `/v1/packs` passes `Some(MAX_CLIMBS)`. |
| 17 | `crates/beta-db/src/import.rs`, `lib.rs` | Create, modify | `last_import`: `SELECT max(id) FROM import_run` |
| 18 | `crates/beta-server/src/search.rs` | Create | [`/v1/search`](#the-request) |
| 19 | `crates/beta-server/src/lib.rs`, `packs.rs` | Modify | The route, the index in `AppState`, and the new parameter of `load` |
| 20 | `crates/beta-server/src/error.rs` | Modify | `Error::BadRequest`, with status 400 and the text `bad request` |
| 21 | `crates/beta-server/Cargo.toml`, `Cargo.lock` | Modify | The feature `query` of `axum` |
| 22 | `crates/beta-server/tests/search.rs`, `tests/shared/mod.rs` | Create, modify | The [cases](#test-cases) |
| 23 | `crates/beta-server/tests/api.rs` | Modify | `whole_answers_are_those_of_the_files` also writes `search.json`, for the question `q=wall` |
| 24 | `fixtures/api/search.json`, `fixtures/README.md` | Create, modify | Written by this test |
| 25 | `app/scripts/check-packs.mjs`, `app/wasm-tests/pack.test.mjs` | Modify | [Compare the answers](#comparing-the-phone-and-the-server) |

#### Step 4: The services of the app

| # | File | Action | What |
|---|---|---|---|
| 26 | `app/src/app/core/api-types.ts` | Modify | [`SearchAnswer`](#the-services) |
| 27 | `app/src/app/core/search-question.ts`, `search-question.spec.ts` | Create | [`SearchQuestion`](#the-services): from the address of the page, and back |
| 28 | `app/src/app/core/pack-reader.ts`, `pack-reader.spec.ts` | Modify | `PackReaders.search` |
| 29 | `app/src/app/core/downloads.ts`, `downloads.spec.ts` | Modify | `Downloads.search` |
| 30 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | `Server.search` |
| 31 | `app/src/app/core/beta-core.ts`, `beta-core.spec.ts` | Modify | `gradeSteps`. Empty if the package is not loaded, and the page then has no filter for grades. |
| 32 | `app/src/app/testing.ts` | Modify | Stand-ins for the new functions |

#### Step 5: The page "Search"

| # | File | Action | What |
|---|---|---|---|
| 33 | `app/src/app/pages/search.ts`, `search.html`, `search.scss`, `search.spec.ts` | Create | [The page](#what-the-climber-sees) |
| 34 | `app/src/app/shared/search-filters.ts`, `search-filters.spec.ts` | Create | The filters. Gets a question, and emits a new one. |
| 35 | `app/src/app/shared/search-results.ts`, `search-results.spec.ts` | Create | The lists of one answer. Used once for the downloads and once for the server. |
| 36 | `app/src/app/app.routes.ts` | Modify | `/search` |
| 37 | `app/src/app/app.html`, `app.scss`, `app.spec.ts` | Modify | The link "Search". The header can wrap. |
| 38 | `app/src/app/pages/area.html`, `area.spec.ts` | Modify | "Search in this area", next to "Map", with the ID from the answer |
| 39 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Modify | `what` can be `'search'`, which behaves as `'map'` |
| 40 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | The texts with counts |
| 41 | `app/e2e/search.spec.ts` | Create | The [cases for the browser](#test-cases) |
| 42 | `app/e2e/server.ts` | Modify | Answers `/v1/search` with `fixtures/api/search.json` |
| 43 | `app/e2e/wasm-loads.spec.ts` | Modify | Without downloads, the page "Search" does not load `beta-pack` |
| 44 | `app/e2e/browse.spec.ts` | Modify | The header in a window of 320 pixels |

#### Step 6: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 45 | [`README.md`](../../README.md) | Modify | The status, the request, and a search in the [check on Android](../../README.md#check-the-app-on-android) |
| 46 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, without "There is no search yet" |
| 47 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3.1](../FEATURES.md#31-browse-and-discover): B4 works. [§4](../FEATURES.md#4-architecture-overview): the rules are in `beta-core`, and the index is made from packs in `beta-pack`. [§5](../FEATURES.md#5-core-data-model-sketch): which grades count, what is wide, and climbs without a type. |
| 48 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 14 with a link in place of its notes, and the [notes for later steps](#notes-for-later-steps) |
| 49 | [Phase 2a](phase-2a-region-packs.md#notes-for-later-steps), [Phase 2b](phase-2b-downloads.md#notes-for-later-steps) and [Phase 2c](phase-2c-map-view.md#notes-for-later-steps) | Modify | Links to this design in their notes for step 14 |
| 50 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements, and the [table of names and types](#what-the-data-has) |
| 51 | [`.claude/rules/rust-core.md`](../../.claude/rules/rust-core.md) | Modify | The rules of the search are in `beta-core/src/search.rs`, the index in `beta-pack/src/search.rs`. `words` is not `comparable_name`. |
| 52 | [`.claude/rules/angular.md`](../../.claude/rules/angular.md) | Modify | `PackSearch` may be imported too, and only `PackReaders` owns it. The question of a search is in the address. |
| 53 | [`.claude/rules/data-licensing.md`](../../.claude/rules/data-licensing.md) | Modify | Only if the agent `licensing-reviewer` finds something |

### Component details

#### The rules in `beta-core`

```rust
// search.rs
/// The words of a name or of a question, without case, accents and punctuation.
pub fn words(text: &str) -> Vec<String>;

/// The names of one climb or area, ready to be compared.
pub struct NameKey { /* the words, and all of them as one text */ }
impl NameKey { pub fn new(name: &str) -> NameKey; }

/// How well a name fits. The best one is the smallest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameFit { Whole, Start, Words, Similar }

/// `None` if it does not fit. `text` is not empty.
pub fn name_fit(text: &NameKey, name: &NameKey) -> Option<NameFit>;

/// From this length on, a word may have a typo.
const TYPO_LETTERS: usize = 4;
/// A grade that covers more rows says too little for a filter.
const CLEAR_ROWS: usize = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit { No, Unclear, Yes }

/// The rows from the easiest to the hardest grade.
pub struct GradeRange { /* is_boulder, first, last */ }
impl GradeRange {
    /// From `yds:5.10a:5.11a`. An end can be empty, but not both. `None` if a grade or the
    /// system can't be read, or if the hardest grade is below the easiest.
    pub fn read(text: &str) -> Option<GradeRange>;
}

/// `ranges` has one for routes, one for boulders, or both.
pub fn grade_fit<'a>(grades: impl Iterator<Item = &'a GradeKey>, ranges: &[GradeRange]) -> Fit;
pub fn style_fit(styles: &[Style], wanted: &[Style]) -> Fit;
```

*   **`GradeKey`** has only the table and the rows of a grade, so that the index does not keep its text. `Grade::key` makes it.
*   **The typo:** the distance of [optimal string alignment](https://en.wikipedia.org/wiki/Damerau%E2%80%93Levenshtein_distance#Optimal_string_alignment_distance) between the word of the question and each start of the word in the name. It fits if the smallest one is 0 or 1. Three rows of numbers are enough, and no allocation for each word.
*   **Letters are `char`s,** and not bytes, also for `TYPO_LETTERS`.
*   **The table of accents** covers `U+00C0` to `U+017F`. `æ` becomes `ae`, `œ` becomes `oe`, and `ß` becomes `ss`. Characters from `U+0300` to `U+036F` are removed.
*   **The apostrophes** are `'`, `’`, `‘`, `` ` `` and `´`.
*   A text without letters and digits has no words, such as "???". It counts as no text.

#### The index in `beta-pack`

```rust
// search.rs
/// From the address of a request, or from JSON. All fields can be missing.
#[derive(Deserialize)]
#[serde(default)]
pub struct Question {
    q: String,
    #[serde(rename = "in")]
    in_area: Option<String>,
    /// IDs of areas, with commas. What is in one of them is left out.
    without: String,
    /// Such as `sport,top_rope`.
    types: String,
    routes: String,
    boulders: String,
    topo: bool,
    limit: usize,
}

#[derive(Default)]
pub struct SearchIndex { climbs: Vec<Entry>, areas: Vec<Entry>, old_ids: BTreeMap<Uuid, Uuid> /* … */ }
impl SearchIndex {
    /// `None` if a filter can't be read.
    pub fn answer(&self, question: &Question) -> Option<String>;
}

struct Entry {
    id: Uuid,
    /// The name of lists first, and then the others.
    names: Vec<(String, NameKey)>,
    /// All areas above, sorted.
    above: Vec<Uuid>,
    grades: Vec<GradeKey>,
    styles: Vec<Style>,
    has_topo: bool,
    /// Its place without a text: the names of the areas above, and its place in the list.
    order: Order,
    /// The JSON of the climb or the area, made once.
    json: Box<RawValue>,
    path: Box<RawValue>,
    has_hazard_above: bool,
}
```

*   **`Reader::add_to`** goes over `inside`, as `contents` does, and skips IDs that are already in the index, and those without an answer.
*   **`json`** is the `ClimbSummary` or the `AreaEntry` of every list. `first_climbs` of an area is empty.
*   **`path`** has the two lowest areas of the first path, the lower one last, as `StepJson`. `has_hazard_above` is true if any area in any path has a hazard.
*   **The order without a text** uses `tree::list_key` within an area.
*   **`limit`** is 50 if it is missing, and at most 500.
*   **Old IDs** in `in` and `without` lead to the current ones. An unknown ID in `without` is ignored.
*   **Sorting** costs [10 to 26 KB for each new type](../../.claude/rules/rust-core.md). Sort one type only: a list of keys with the number of the entry, for both orders.
*   **Panics:** the file follows the rules in `lib.rs` of the crate, so no indexing and no `unwrap`.

```rust
// boundary.rs
#[wasm_bindgen]
pub struct PackSearch(SearchIndex);
#[wasm_bindgen]
impl PackSearch {
    #[wasm_bindgen(constructor)]
    pub fn new() -> PackSearch;
    /// What an earlier pack already has is skipped, so add the newest one first.
    pub fn add(&mut self, pack: &PackReader);
    /// `question` is JSON with the fields of `/v1/search`. `undefined` if it can't be read.
    pub fn answer(&self, question: &str) -> Option<String>;
}
```

#### The request

`GET /v1/search?q=creep&in=<ID>&types=sport,trad&routes=yds:5.10a:5.11a&boulders=hueco:V3:&topo=true&without=<ID>,<ID>&limit=50`

```json
{
  "license": {}, "attribution": [],
  "search": {
    "in_area": { "id": "…", "name": "Red River Gorge" },
    "areas": { "count": 0, "items": [] },
    "climbs": {
      "count": 3,
      "items": [
        {
          "climb": { "id": "…", "name": "Creep Show" },
          "found_name": null,
          "is_similar": false,
          "path": [{ "id": "…", "name": "…", "is_placed": true, "has_hazards": false }],
          "has_hazard_above": false
        }
      ]
    },
    "unclear": { "count": 0, "items": [] }
  }
}
```

*   An entry of `areas` has `area` in place of `climb`. `climb` and `area` have all fields of their lists.
*   `found_name` is the other name that fits, or `null` if the name in the list does.
*   `in_area` is `null` without `in`, and if nobody knows the area. Then there are no results.
*   **Status 400** if a filter can't be read, such as `routes=yds:5.99:`, or an ID in `in` that is no UUID. Without a text and without a filter, all three lists are empty.
*   The answer is compressed, as that of `/v1/map`.
*   **The index** is in `AppState` as `Arc<tokio::sync::Mutex<Option<(i64, Arc<SearchIndex>)>>>`. The handler reads `last_import`, and while it holds the lock it makes the index if the number is another one. `last_import` and the packs are read in one transaction. The search itself runs without the lock.
*   If making the index fails, nothing is kept, and the next request tries again.

#### Comparing the phone and the server

For each pack, `check-packs.mjs` asks both sides the same questions, with `in` set to the area of the pack, and compares the texts:

*   `q` with `wall`, `creap show`, `hole mole`, `arete`, `jacmac` and the first name of every 50th climb
*   `routes=yds:5.10a:5.11a`, `routes=french:6a:6b`, `boulders=hueco:V3:V5`, `types=sport`, `topo=true`, and the first one together with `types=sport`
*   each with `limit=500`

#### The services

```ts
// search-question.ts
export interface SearchQuestion {
  readonly q: string;
  /** The ID of an area. */
  readonly in: string | null;
  readonly types: readonly string[];
  readonly routes: GradeRange | null;
  readonly boulders: GradeRange | null;
  readonly topo: boolean;
  readonly limit: number;
}
/** An end that is `null` is open. Never both. */
export interface GradeRange {
  readonly system: string;
  readonly from: string | null;
  readonly to: string | null;
}
/** Drops what it can't read, because an address can have any text. */
export function readQuestion(params: ParamMap, steps: (system: string) => readonly string[]): SearchQuestion;
/** The names of the request. Leaves out what is not set. */
export function toParams(question: SearchQuestion): Record<string, string>;
export function isEmpty(question: SearchQuestion): boolean;

// pack-reader.ts
export class PackReaders {
  /**
   * Not a promise if the index of exactly these packs is in memory. Skips packs that can't be
   * read, and names them.
   */
  search(packs: readonly { key: string; load: () => Promise<string> }[], question: string):
    SearchText | Promise<SearchText>;
}
export interface SearchText { readonly text: string; readonly broken: readonly string[] }

// downloads.ts
export class Downloads {
  /** `undefined` if there is no download that can be read. */
  search(question: SearchQuestion): FoundBySearch | undefined | Promise<FoundBySearch | undefined>;
}
export interface FoundBySearch {
  readonly answer: SearchAnswer;
  /** Of the oldest download that was searched. */
  readonly downloadedAt: string;
  /** The areas that were searched, for `without`. */
  readonly areas: readonly string[];
  /** Everything in the area of the question is in one download, so the server is not needed. */
  readonly isComplete: boolean;
}

// server.ts
/** `undefined` sends nothing. Call it in an injection context. */
search(question: Signal<{ question: SearchQuestion; without: readonly string[] } | undefined>):
  HttpResourceRef<SearchAnswer | undefined>;
```

*   **`PackReaders.search`** uses the queue `last`, as `answer` does. For each pack it takes the open reader if it has the same key. Otherwise it opens the pack, adds it, and frees it at once. The open reader for pages stays.
*   **The old index is freed** before a new one is made. `forget` also drops the index if it has this pack.
*   **The server is asked after the downloads have answered,** because `without` must name what was really searched. If the list of downloads does not come, the page goes on after 3 s, as the [map](phase-2c-map-view.md#the-services) does.
*   **`without`** has `contents.area` of each download that was searched. The request does not send it in a browser, where there are no downloads.
*   **The page** gets the question from its address, through the inputs of the router. The field for the text writes to the address after 250 ms, and a filter at once, with `replaceUrl`.
*   **A filter keeps its system.** If the climber changes the settings, the lists of a filter that is set stay in the system of the address. "Clear filters" goes back to the settings.
*   **The field for the text** has `type="search"`, `enterkeyhint="search"`, `autocapitalize="off"`, `autocomplete="off"` and `spellcheck="false"`, and a label. Enter closes the keyboard.
*   **For screen readers,** the counts are in an element with `role="status"`, and each list has a heading.

#### A trial on the phone

Step 2 measures the finished package before the app uses it. Unlock the phone, and serve a small page with the package and the pack of Kentucky through `adb reverse`, as in [Phase 2a](phase-2a-region-packs.md#verification-plan). Measure opening the pack, making the index and closing it, 7 times on each of 3 new pages. Above 250 ms in the median, stop and tell the author.

### Test cases

**The rules** (step 1):

| Case | Expected |
|---|---|
| `words` of "Emma’s New Shoes", "Ralph & Bob's", "Vidal-Bost Memorial Arête", "Holé Molé", "Straße", "???" | `emmas new shoes`; `ralph and bobs`; `vidal bost memorial arete`; `hole mole`; `strasse`; nothing |
| "Arête" with a separate accent | The same as with a combined one |
| Each row of the [table of names](#names) | Its order |
| "jacmac" and "Jac Mac" | `Whole` |
| "creap", "crep", "creeep", "cerep" for "Creep" | `Similar` for each |
| "craap" for "Creep": two wrong letters | `None` |
| "box" and "bix": a word of 3 letters with a typo | `None` |
| "gentrificaton" for "Gentrification", and "gentrifcat" | `Similar` for both |
| `wall, long` for "Long Wall" | `Words` |
| `GradeRange::read` with `yds:5.10a:5.11a`, `yds:5.9:`, `yds::5.9`, `font:6A:6A` | The rows 57 to 68; an open end; an open start; the rows of 6a |
| With `yds::`, `yds:5.11a:5.10a`, `yds:x:`, `saxon:VI:`, `5.9` | `None` for each |
| A climb with `5.10`, with the filter 5.10c to 5.11a | `Yes` |
| With `5.9` and `5.10a` from two sources, and the filter 5.10a to 5.10d | `Yes` |
| With `5.12a`; without a grade; with `3rd`; with `5.7-5.12` | `No`; `Unclear` for the others |
| With `V3`, and only a filter for routes; for both | `No`; by the filter for boulders |
| With Sport and Trad, and the filter Trad; without a type; with Boulder | `Yes`; `Unclear`; `No` |
| `steps` of each system | From easy to hard, each once, and each can be read again |
| Random texts | Nothing panics |

**The index** (steps 2 and 3):

| Case | Expected |
|---|---|
| The question `q=wall` for the pack in `fixtures/api/`, and for the server | The same text |
| Two packs with the same climb | Once, from the first one |
| A climb in two areas, and `in` with each of them | Found with both, and listed once |
| `in` with an old ID; an unknown one | As with the current one; no results, and `in_area` is `null` |
| `without` with the area; with an area above it; with one next to it | Left out; left out; found |
| A climb that is found by another name | `found_name` has it |
| A name that fits through two names | The better one counts |
| A photo without a complete credit, and `topo` | The climb is not listed |
| An area above with a hazard | `has_hazard_above` |
| No text, and a filter | The order of the crags, and in each crag from left to right |
| A climb without a name, by a filter | Listed, with `null` as its name |
| A filter for climbs, and a text that fits an area | No areas |
| A loop in the tree | It ends |
| 60 results with `limit` 50, 100 and 9,999 | 50 entries and the count 60; 60; 60, because the limit is 500 |
| Nothing is asked | Three empty lists |
| A pack from before the maps | It can be searched |
| `routes=yds:5.99:`; `in=x` | 400 |
| An import between two searches | The second one finds the new climb |
| Two searches at the same time after the start | The index is made once |
| A database that does not answer, and then does | 503, and then results |

**The services** (step 4):

| Case | Expected |
|---|---|
| A second search with the same downloads | Not a promise, and no pack is opened |
| A download is updated; is deleted | The index is made again |
| Three downloads | At most one pack is open at a time, and each is freed |
| One of two packs is damaged | The results of the other one. The damaged one is not in `areas`. |
| The package crashes or does not load | The server is asked, and the page says that the downloads can't be searched |
| `in` is in a download; is above it | `isComplete`; not |
| `readQuestion` with unknown types, an unknown grade, a limit of `x` | They are dropped |
| `readQuestion(toParams(question))` | The same question |

**The page** (step 5):

| Case | Expected |
|---|---|
| Each row of the [table of cases](#what-the-climber-sees) | Its texts |
| Three keys within 250 ms | One search |
| The server answers after the downloads | The list of the downloads does not change |
| An old answer arrives after a new question | It is not shown |
| The settings are French and Font; as recorded | The lists have French and Font; YDS and the V scale |
| The hardest grade below the easiest | Both are the same |
| "Show more" | 50 more, and the position stays |
| "Remove" at the area | The same question without `in` |
| A row with another name; with a hazard above; with a dangerous rating | "Also called: …"; the mark; the mark of every list |

**Browser** (step 5, `app/e2e/search.spec.ts`):

| Case | Expected |
|---|---|
| Search online, open a climb, and go back | The same results at the same position |
| Download "Red River Gorge", stop the server, load the app again, and search for "made up wal" | The crag is found, with the date of the download and "Can't reach the server. Only your downloads were searched." |
| "Search in this area" in the download | No request to `/v1/search` |
| A window of 320 × 568 pixels, with open filters | Nothing is wider than the window. All buttons and links are at least 44 pixels high. |
| All requests of the page | Only to the app and the server |

### Verification Plan

Start with the database of [Phase 2c](phase-2c-map-view.md#verification-plan). This step changes no table and imports nothing.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| `test:e2e` on Chromium 119 | Passes |
| `check:packs` | No difference, also for the searches |
| Size of the package `beta-pack` | At most 60 KB more than 532,909 bytes |
| Size of the package `beta-core` | At most 3 KB more than 68,896 bytes |
| JavaScript that the start of the app loads | At most 5 KB more than 389,865 bytes, not compressed |
| `/v1/search`, with a debug build | The first one at most 1.5 s. After that, the median of 20 requests is at most 100 ms. |
| **On the phone,** in airplane mode, with the downloads of Kentucky and Vermont from before this step: start the app and search for "creap show" | 3 climbs "Creep Show" under "Similar names", at most 0.5 s after the last key |
| Start of the app on the phone, `adb shell am start -W`, 5 times, with both downloads | The median of `TotalTime` is at most 20 ms longer than 295 ms |
| Memory of the package after 5 searches, with pages of Kentucky in between | At most 40 MB |
| Open a result, and go back with the gesture of the system | The same results at the same position |
| With a network, delete Kentucky and search for "creep show" | The climbs are now under "Not in your downloads" |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the page with open filters | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

**The results for the data of 2027-01-02,** counted by the trial with the rules of this document:

| Question | Climbs | Unclear |
|---|---|---|
| Kentucky, routes from 5.10a to 5.11a | 914 | 46 |
| The same, and the type Sport | 670 | 45 |
| Kentucky, the type Sport | 2,218 | 54 |
| Kentucky, routes from French 6a to 6b | 575 | 46 |
| Kentucky, boulders from V3 to V5 | 27 | 46 |
| Vermont, routes from 5.10a to 5.11a | 4 | 2 |
| Has a topo: Kentucky; Vermont | 0; 7 | 0; 0 |

| Text, in both | Climbs, and similar ones | Areas, and similar ones |
|---|---|---|
| `creep show` | 3 and 0 | 0 |
| `creap show` | 0 and 3 | 0 |
| `arete` | 9 and 0 | 0 |
| `wall` | 6 and 74 | 84 and 8 |
| `long wall` | 2 and 2 | 1 and 0 |
| `hole mole` | 1 and 35 | 0 and 4 |
| `jacmac`, `emmas new shoes` | 1 and 0 each | 0 |

If the data is newer, the counts can differ. The author explains every difference.

### Notes for later steps

File 48 adds these to the build plan:

| Step | Note |
|---|---|
| Each new region | Measure the first search of the server and its memory. With some 10,000 climbs, names may have to move to the database. Check names in other alphabets, and the letters that the table of accents does not have. |
| 15, offline audit | Without a network, the page waits for the server after the results of the downloads are there. Check that this is never in the way. |
| 16, ticks | The results can show which climbs are ticked, and filter by it |
| 25, accounts | Limit `/v1/search`, and don't log its text, its area or the list of downloaded areas |
| 28, dark mode | The marks in the results are those of every list |
| First release | The privacy policy must say that our server gets the text of a search |
| 30, near me | Sort the results by distance |
| Map | Filters on the map need the grades of each crag. `SearchIndex` has them, and the IDs of all areas above each climb. |

## Open Questions

1.  **Must the first letter of a word be right?** Today's rule allows a typo in it, so "hole" also fits "mole". With a right first letter, "hole mole" has no similar climbs in place of 35, and "wall" has 16 in place of 74. The drawback: a typo in the first letter then finds nothing. All typos in the trial were in later letters, so it can't say how often that happens.
