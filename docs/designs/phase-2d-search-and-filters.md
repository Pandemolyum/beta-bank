# Phase 2d: Search and Filters

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2027-01-02
*   **Last updated:** 2027-01-02

--------------------------------------------------------------------------------

## Overview

This design adds a page that finds climbs and areas by name, and climbs by grade, type and photo lines. It works without a network for everything that is downloaded. It covers step 14 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise), which is [B4](../FEATURES.md#31-browse-and-discover).

The header of the app gets a link "Search". The page of each area gets a link "Search in this area", which opens the same page limited to that area. Results from the downloads come first, and those of the server are added below them.

**What exists today:** the app is an Angular app in the WebView of [Capacitor](https://capacitorjs.com/docs), and also runs as a page in a browser. It shows areas, climbs, photos and a map, from our server or from a [download](phase-2b-downloads.md) on the phone. To find a climb, a climber must know its crag and open one area after the other until they reach it.

The data comes from two sources, OpenStreetMap and OpenBeta. So one climb can have [several names and grades](phase-1b-openbeta-import.md#which-climbs-are-the-same), and one area can be in [several larger ones](phase-1c-read-api.md#how-the-tree-is-made).

The server and the imports are written in Rust. The crate `beta-core` has the rules about climbs, such as reading grades. The crate `beta-pack` turns stored objects into the JSON answers. It runs on the server, and also in the app as a WebAssembly (WASM) package, which reads downloads. So a rule exists only once.

To try it after this phase, with the database of [Phase 2c](phase-2c-map-view.md#verification-plan), from `app/`:

```sh
npm run db:start
npm run server                  # in one terminal
npm start                       # in another one
```

Open `http://localhost:4200`, tap "Search", and type "creap show", with this typo.

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack, inside, reader | As in [Phase 2a](phase-2a-region-packs.md#overview): the data of an area as one file, everything in this area, and the code that reads the file |
| Old ID | An ID that [leads to another climb or area](phase-1b-openbeta-import.md#how-ids-stay-the-same) |
| Index | A list of all climbs and areas with only what a search needs. It exists only in memory. |
| Question | The text, the filters and the limit of one search. Not the question before a download, as in Phase 2c. |
| Limit | The area that a search is limited to. It is not a filter. |
| Filter | A span of grades, types, or "has a topo" |
| Type | Sport, trad, boulder and so on, as in the [list of labels](../../app/src/app/shared/labels.ts). In the code it is a "style". |
| Topo | A photo with the line of a climb |
| Row of the grade table | Each grade covers [one or more rows](phase-0b-data-types-grades-topo.md#reading-grades) of a table, so grades of different systems can be compared. Routes and boulders have a table each, with 108 rows. |
| Clear grade | A grade that can be read and covers at most 18 rows |
| Unclear | A climb that could fit the filters, but whose grade or type is missing or says too little. Such climbs have a list of their own. |
| Similar name | A name that fits only with a typo. Climbs and areas with one have a list of their own. |
| `check:packs` | A command that [compares the answers of packs with those of the server](phase-2a-region-packs.md#comparing-all-data) |

Steps 1 to 6 are those of [this plan](#order-of-work). Steps from 11 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2027-01-02:**

*   **A search covers the downloads and the server.** The results of the downloads come first, and those of the server are added when it answers.
*   **There is one search page.** The link "Search in this area" limits it to an area, and the limit can be removed on the page. Lists of climbs on the page of an area have no filters of their own.
*   **One typo per word is allowed,** in typed words of 4 letters or more, also in the first letter. Exact matches come first. Accents, upper case and punctuation never matter.
*   **"Similar names" and "Unclear" show their first 3 entries** and a button "Show all". So they never push better results far down.
*   **Each list has at most 100 entries** and the count of all. There is no "Show more".
*   **New climbs in a downloaded area are not found before an update,** and the page says so.
*   **The filters don't apply to the map in this step.**

**Smaller decisions in this document:**

*   [Nothing new is stored on the phone](#where-the-index-comes-from). The index is made from the packs when it is needed.
*   [The index is in `beta-pack`](#where-the-index-comes-from), and only its rules are in `beta-core`. The build plan had put both there.
*   [The results of the server are a block of their own](#two-blocks-and-no-merging), so nothing moves under the finger when they arrive.
*   [A climb fits if any of its clear grades does](#grades), not only the one that lists show.
*   [A climb without a type is unclear](#the-other-filters) if a type is chosen. A climb without a clear grade is unclear if a span of grades is chosen.
*   [Filters alone are enough](#the-order-of-the-results), without a name. The results are then in the order of their crags.

## The Problem

A climber who hears the name of a climb can't look it up. They also can't see which climbs in an area are in their range. Both need a look at the page of every crag: Kentucky alone has 303 areas.

### What the data has

Measured on 2027-01-02 with the packs of Kentucky (3,318 climbs, 303 areas) and Vermont (38 climbs, 10 areas):

| | Kentucky | Vermont |
|---|---|---|
| Climbs without a name | 20 | 1 |
| Climbs with a second name | 95 | 0 |
| Names that several climbs share | 20, such as "Creep Show" with 3 | 0 |
| Names with an accent | 2: "Holé Molé" and "Vidal-Bost Memorial Arête" | 0 |
| Names with an apostrophe | 216, of which 11 have the curly form `’` | 3 |
| Climbs without a type | 54 | 1 |
| Climbs with a topo | 0 | 7 |
| Climbs without any grade; with only unreadable ones, such as `3rd` | 41; 5 | 2; 0 |
| The widest readable grade | 13 rows (`V0-1`) | 8 rows (`5.11`) |

*   **Punctuation must not matter.** The data has both forms of the apostrophe, and a climber can't know which one a name has.
*   **A result must say where it is,** because names repeat. This does not always help: all three "Creep Show" are 5.10d climbs in "Phantasia". Only their pages can tell them apart, and this design accepts that.
*   **An ordinary grade is already a span.** `5.10` covers the 10 rows from 5.10a to 5.10d, and a French number such as `6` covers 12.

### What can go wrong

*   **A filter hides a climb because its grade is unknown,** and the climber believes that it does not exist.
*   **The page does not say what it did not search,** so "No results" looks like "there is no such climb".
*   **The same climb is listed twice,** because two downloads overlap, or because the server has it too.
*   **A climb is in neither block,** because each side believes that the other one has it.
*   **Searching needs the memory of several packs.** Kentucky alone needs [15 MB](../research/osm-openbeta-data-coverage.md#packs).
*   **The phone and the server find different things,** because the rules exist twice.
*   **The server learns more about a climber than it must.**

## Goals

1.  **In airplane mode, every climb and area in the downloads is found by its name,** if the name has a letter or a digit. This is also true with one typo in each typed word of 4 letters or more.
2.  **The first results of the downloads are on the screen at most 0.5 s after the page opens or after the last key,** whichever is later, with Kentucky and Vermont on the phone. After that, they need at most 0.3 s.
3.  **The phone and the server give the same results for the same data.** `check:packs` compares them.
4.  **No climb is left out silently.** Climbs that are unclear have their own list with a count. The page says what was not searched, and that new climbs in downloaded areas are missing.
5.  **No climb is listed twice,** as long as the downloads and the server have the same state of the data.
6.  **The filter is in the grade system that the climber chose,** and compares rows of the table and not texts.
7.  **Downloads from before this phase can be searched** without an update.
8.  **The back button leads to the same results, at the same position.** For the results of the server, this holds for 5 minutes, as on [every other page](phase-1d-area-and-climb-screens.md).
9.  **The start of the app gets at most 20 ms slower.**

## Non-Goals

*   **Filters on the map.** Decided by the author. Each crag would need the grades of all its climbs, and the map needs controls of its own. Both can be added later, because the index [has the grades](#notes-for-later-steps).
*   **Filters in the lists on the page of an area.** Decided by the author.
*   **Searching in descriptions, first ascents or hazards.** [At most 4% of the climbs](../research/osm-openbeta-data-coverage.md#what-each-source-has) of each source have a description.
*   **Names of climb and crag together,** such as "chimney long wall". This would be one more rule to explain. Search in "Long Wall" for "chimney".
*   **Sorting by distance** ([B6](../FEATURES.md#31-browse-and-discover), step 30), by quality or by popularity.
*   **A hint that the server has newer climbs** for a downloaded area. Step 29 decides about such hints.
*   **Saved searches and a history of searches.**
*   **Grades of single pitches.** Only grades of the whole climb count, as in lists.

## Technical Plan (Architecture)

```text
 +----------------------------- App ------------------------------+
 | Page "Search" owns the question. Its address follows.          |
 |    |                                                           |
 |    |  1. with each key                                         |
 |    +--> Downloads --> PackReaders --> PackSearch (WASM)        |
 |    |                    makes the index from the packs, once   |
 |    |  2. after 250 ms without a key, unless a download has     |
 |    |     the whole limit                                       |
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

**Both sides make the index from packs.** On the phone these are the stored ones. The server loads the pack of each area at the top of the tree with the function that it already has, and does not send the pack. So one function makes the index, and a download of today can be searched without an update.

**The index is in `beta-pack`,** because it is made from stored objects and returns JSON. `beta-core` must stay without `serde`, the library for JSON. The rules are in `beta-core`.

**Nothing is stored.** On the development computer, opening the pack of Kentucky and making its index takes 55 ms. On the phone we expect less than 250 ms with everything around it. Step 2 [measures it](#a-trial-on-the-phone), and if it takes more than 400 ms, [Alternative A](#alternative-a-a-stored-index-file) is considered again.

**On the phone:**

*   The page starts making the index when it opens, and not with the first key.
*   **Packs are opened one after the other.** Only the index of all of them stays in memory. If a page of the app has a pack open, this one is used and stays open. So at most two packs are open.
*   **The newest download is first.** A climb or an area that is already in the index is skipped, also if the newer download has it under another ID and knows the older one as an old ID. So overlapping downloads show it once, from [the download that its page comes from](phase-2b-downloads.md#where-an-answer-comes-from).
*   **Changed on 2027-01-02, after a review:** if the newer download already has a climb or an area, the areas above it in the older one are added to it. Otherwise a search in a region would miss a crag that was downloaded again on its own after the region got a new ID. The newer download does not say which old ID leads to the area above it.
*   The index stays in memory until the list of downloads changes. So the back button finds it there.
*   A pack that can't be read is marked as such, as everywhere, and the others are searched.

**The index also knows the areas above a pack,** such as "USA" above Kentucky. A pack has their names, but not everything in them. They are never results, but they can be a limit. Without this, a search in "USA" with Kentucky on the phone would lose all its climbs: the phone would not know "USA", and the server leaves Kentucky out.

**On the server:**

*   The first search makes the index and keeps it. Every search asks the database for the highest number in `import_run`, which each import of climbs, areas and photos raises in its own transaction. If it has changed, the index is made again, so a search after an import always finds the new climbs.
*   **While the server makes the index, other requests wait,** as they do while it makes a large pack. With a debug build and today's data, this is about half a second after each import. Imports are run by hand, and step 25 decides about it together with packs.
*   The limit of [10,000 climbs](phase-2a-region-packs.md#the-requests) for a pack does not apply here.

### Names

A name becomes a list of words, and the typed text too:

1.  Apostrophes are removed: "Emma’s" becomes `emmas`.
2.  `&` becomes the word `and`.
3.  Every other character that is not a letter or a digit separates two words.
4.  Letters become lower case, and lose their accents: "Holé" becomes `hole`. A [small table](#the-rules-in-beta-core) has the Latin letters of Europe, such as `ß`, `ø` and `ł`. Other alphabets stay as they are. Accents that are [separate characters](phase-1a-osm-import.md#notes-for-later-steps) are removed.

A climb or an area is found if one of its names fits. The best of these counts:

| Order | Fits if | Example for "long wall" |
|---|---|---|
| 1 | The whole name is the same, without spaces | "Long Wall" |
| 2 | The name starts with the text, without spaces | "Long Wall Chimney" |
| 3 | Each typed word starts a word of the name | "The Gentrification of Long Wall" |
| 4, similar | The same, but typed words of 4 letters or more may have one typo | "All Logged Out": "long" is close to "logg", and "wall" to "all" |

*   **Spaces don't matter for the first two,** so "jacmac" finds "Jac Mac".
*   **The words can have any order** for the last two. Two typed words may fit the same word of the name.
*   **A typo** is one letter too many, one too few, a wrong one, or two neighbours that are swapped. The typed word is compared with the start of each word, so it also works before the whole word is typed.
*   **The length of the typed word counts.** "wll" has 3 letters, so it does not find "Wall".
*   **The rule for [matching the sources](phase-1b-openbeta-import.md#which-climbs-are-the-same) stays separate.** It keeps accents, and a change there would change links between climbs.

[Trials](#what-we-have-already-tried) with one typo in the longest word of 456 names found 453 of the climbs if the typo was in a later letter, and 448 if it was in the first one. Most of the others had fewer than 4 letters after the typo. The median was one result.

### Grades

The climber chooses the easiest and the hardest grade, for routes and for boulders separately. The choices are the grades of the [chosen system](phase-1e-grade-system-and-units.md#the-settings-page), and of YDS and the V scale if nothing was chosen. Each end can stay open.

The filter becomes a span of rows: from the first row of the easiest grade to the last row of the hardest one. Then these rules are applied in this order:

| The climb | Result |
|---|---|
| A clear grade shares a row with the filter for its table | Listed |
| It has a clear grade, but none shares a row | Not listed |
| It has no clear grade | Unclear |

*   **A grade is clear if it can be read and covers at most 18 rows.** All others are ignored. So "5.7-5.12" alone is unclear, and next to a clear grade it does not count.
*   **Every clear grade counts,** not only the one in the list. Otherwise the app would hide a climb that one source puts into the range. For 5.10a to 5.11a in Kentucky, this adds 10 climbs to 904. The row of such a climb can show a grade outside of the filter, and has the [sign for other grades](phase-1d-area-and-climb-screens.md#the-area-page).
*   **With only a filter for routes,** boulders with a clear grade are not listed.
*   **Why 18 rows:** this is the span of `5.10/11`, two neighbours that sources write as one grade. In the French system, `5/6` covers 24 rows and is unclear. Today no climb has more than 13 rows.
*   This is the rule for [grade filters](../FEATURES.md#5-core-data-model-sketch) in the spec. It had left open which grade counts, and what "wide" means.

### The other filters

*   **Type:** one or more of them. A climb fits if it has at least one. A climb without a type is unclear.
*   **Has a topo:** only climbs with a line on a photo that [can be shown](phase-1f-topo-viewer.md#the-credit). On the phone, the image itself can still be missing, if the download is not complete. The page of the climb says so.

All filters apply together. A climb is unclear if nothing that is known rules it out, but its grade or type is unclear. **Areas have no grade, type or topo,** so they are left out if a filter is set.

**The limit to an area** is not a filter. It works at any depth and through every path, because a crag can be in two areas. The area itself is not in the results. Areas inside it are found by name.

### The order of the results

Each block has up to four lists, in this order. Empty ones are left out.

| List | What is in it |
|---|---|
| Areas | Areas whose name fits, except similar ones |
| Climbs | Climbs that fit the filters and whose name fits, except similar ones |
| Similar names | Areas and climbs that fit only with a typo |
| Unclear grade or type | Climbs that are unclear, and whose name fits or is similar |

*   **With a text,** each list is sorted by the order of the [table of names](#names), then by name, then by ID.
*   **Without a text,** climbs are sorted by the names of the areas above, and in each crag as in [the list of its page](phase-1d-area-and-climb-screens.md#the-area-page). So the climbs of one wall are together, from left to right.
*   **Each list has at most 100 entries,** and the count of all. The crag with the most climbs has 61, so a whole crag always fits.

### Two blocks, and no merging

The page first shows a block with the results of the downloads. Below it, a second block has those of the server, without everything that is in a downloaded area.

*   **The server leaves these areas out itself:** the app sends the IDs of the downloads that it has searched. Otherwise the counts would be wrong, and a list of 100 results could be empty after the app has removed what it already has.
*   **Changed on 2027-01-02, after a review: if the downloads don't know the area of the limit, the app sends no IDs,** and shows only the block of the server. The area can have a new ID there. The server knows that it is the downloaded one, and would leave out everything in it, while the downloads find nothing. Nothing is listed twice, because the downloads have no results.
*   **A climb that is new on the server, in an area that is downloaded, is not found.** This is the [rule of Phase 2b](phase-2b-downloads.md#what-the-climber-sees): a downloaded area comes only from its download. So the heading of the second block is "Outside your downloaded areas", and the first one says "New climbs in these areas appear after an update." New hazards are not shown either, unlike [on the map](phase-2c-map-view.md#where-the-crags-come-from).
*   **The server is not asked** if the search is limited to an area that is completely in a download.

### What the climber sees

With Kentucky on the phone, and a network:

```text
+----------------------------------+
| Beta Bank                        |
|      Search  Downloads  Settings |
| Search                           |
| [ long wall                    ] |
| > Filters                        |
|                                  |
| IN YOUR DOWNLOADS                |
| From your download of 31 Dec 2026|
| New climbs in these areas appear |
| after an update.                 |
| Areas (1)                        |
| Long Wall                      > |
| 61 climbs                        |
| in Northern Gorge                |
| Climbs (2)                       |
| Long Wall Chimney            5.7>|
| Trad                             |
| in Long Wall, Northern Gorge     |
| The Gentrification of Long   5.8>|
| ...                              |
| Similar names (2)                |
| All Logged Out             5.11d>|
| ...                              |
|                                  |
| OUTSIDE YOUR DOWNLOADED AREAS    |
| No results                       |
|                                  |
| Data from © OpenStreetMap ...    |
+----------------------------------+
```

With a limit, the line "In Red River Gorge" and a button "Search everywhere" are below the field. If the limit is completely in a download, as Red River Gorge is here, both headings of the blocks and the second block are missing.

*   **The filters** are behind "Filters", which says how many of the four are set: "Type" with a box for each type, "Routes from … to …", "Boulders from … to …", and "Has a topo". "Clear filters" removes them, and keeps the text and the limit.
*   **If the hardest grade is below the easiest,** the end that the climber did not just change is set to the same grade.
*   **A climb and an area look as in every list,** with their [marks for dangers](phase-1d-area-and-climb-screens.md#the-area-page). Below them is the name of the area that they are in, and of the one above it. If any area above has a hazard, the row has the mark "Hazard in this area".
*   **If another name fits better than the one in the list,** the row says so: "Also called: …".
*   **"Similar names" and "Unclear grade or type" show 3 entries.** If there are more, a button "Show all 35" opens the list. After going back, an open list is still open.
*   **If a list has more than 100 entries,** it ends with "The first 100 of 914. Add a filter, or search in a smaller area."
*   **The downloads are searched with each key.** The address of the page and the request to the server follow 250 ms after the last key, and at once after a filter. There is no button for the search.
*   **The question is in the address of the page,** and each change replaces it. So the back button, a reload and a copied address lead to the same results. A change never scrolls the page.

**Both blocks are independent.** Each has one of these states:

| State | Block of the downloads | Block of the server |
|---|---|---|
| Working | "Loading…", while the index is made | "Searching the server…" |
| Results | The lists, or "No results" | The same |
| A part is missing | "Kentucky can't be searched. Update it.", with a link to the downloads, above the results of the others. A download without a readable description is called ["Unknown area"](phase-2b-downloads.md#what-the-climber-sees). | |
| Problem | "Your downloads can't be searched. Start the app again.", if the package does not load or the list of downloads can't be read | "Can't reach the server." or "The server has a problem.", with "Try again" |

**What the whole page shows:**

| Case | The page shows |
|---|---|
| No text and no filter, also with a limit | "Type a name, or choose a filter." No block. |
| No downloads, or not in the Android app | Only the block of the server, without headings |
| The limit is completely in a download | Only the block of the downloads, without headings |
| The server does not answer, with downloads | Both blocks. The second one has the problem. |
| Downloads of different dates | The [date](phase-2b-downloads.md#what-the-climber-sees) of the oldest one that was searched, with the warning from day 30 on. With a limit that is completely in downloads, only those count. |
| Neither side knows the area of the limit | "This area was not found.", and "Search everywhere" |
| The downloads don't know the area of the limit | Only the block of the server, or its problem, without headings |

### What the server learns

*   **The server gets** the text, the filters, the limit and the IDs of the downloaded areas.
*   **The IDs are new to it.** It has sent each pack, but it does not know which packs are on one phone. The same set with every search could show that several searches come from the same climber, and where they climb. This is the price for leaving these areas out on the server.
*   **The IDs are not sent** if the downloads don't know the area of the limit.
*   **While the climber types, nothing is sent before 250 ms without a key.** A filter is sent at once. If the limit is completely in a download, nothing is sent.
*   **Our server sends a search to nobody else, and logs no addresses of requests today.** Step 25 decides what a public server logs.
*   **In a browser,** a reload sends the address of the page, with the text, to the web server that delivers the app. The Android app has no such server.

### What we have already tried

On 2027-01-02, with a throwaway index in a copy of `beta-pack`, and the packs of the real server. "Computer" is the development PC with Node 26.

| What | Result |
|---|---|
| Opening the pack of Kentucky, making its index, and closing it, as WASM on the computer | 55 ms, the median of 7. Vermont: 1 ms. |
| Only making the index, from an open pack | 38 ms, the median of 9. Opening a pack again needs less than the first time, which took 32 ms. |
| Reading a stored index of Kentucky, 1.47 MB as JSON, and 121 KB compressed | 9 ms the first time, then 5 ms |
| One search over the 3,621 climbs and areas of Kentucky, as WASM | 0.1 to 0.3 ms without typos, 1 to 2 ms with one |
| The same natively, as a debug build | 10 ms |
| Memory of the package with the pack of Kentucky open; with both indexes made and no pack open; with Kentucky open again | 14.9 MB; 14.9 MB; 28.6 MB |
| The same after opening Kentucky and making its index 5 more times | 28.6 MB |
| Size of the package with the trial code | 569,091 bytes, 36,182 more than today |
| Reading the pack of Kentucky and making its index natively, as a debug build | 94 to 112 ms, and 136 to 141 ms |
| The server sends the pack of USA, with both regions, as a debug build | 0.28 to 0.30 s |

**Typos.** Each name of the sample got one typo in its longest word, and was then searched in all names of Kentucky:

| Typo | Rule | Climbs found | Results, in the median and at most |
|---|---|---|---|
| In a later letter | One typo | 453 of 456 | 1 and 26 |
| In the first letter | One typo | 448 of 456 | 1 and 40 |
| In the first letter | One typo, but the first letter must be right | 11 of 456 | 0 and 31 |
| None | One typo | All | 29 of the 456 names also bring up similar ones. With the stricter rule, 24. |

An earlier sample of 255 names counted two swapped letters as two typos. One typo then found 84% of the names, and two typos in words of 8 letters or more found 90%.

**Not tried:**

*   **The times on the phone.** The phone was locked during the trial. The first page of Kentucky needs [178 ms there](../research/osm-openbeta-data-coverage.md#downloads), with loading the package and the pack. The index needs 38 ms more on the computer.
*   **Two large packs open at the same time.**
*   **The memory of the server.**
*   **Regions with other alphabets.**

### How it is tested

| Kind | What it checks |
|---|---|
| Rust | The rules for names, typos, grades and types. Making an index from a small pack, old IDs, overlapping packs, areas above, and the order. |
| Database | `/v1/search`, and that an import is found without a new start of the server. `check:packs` compares the answers of packs with those of the server. |
| WASM | `PackSearch` with the pack in `fixtures/api/` gives the answers of the server in the same folder |
| Angular | The services with stand-ins, and each state and case of the page |
| Browser | Searching online and from a download without a server, the back button, the position of the page, and a narrow window |
| By hand | Speed and the keyboard on the phone, in airplane mode |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| The index is slower on the phone than expected | Step 2 measures it | Above 400 ms for Kentucky, tell the author, and consider [Alternative A](#alternative-a-a-stored-index-file) |
| A climber has many large downloads, and the first search is slow | Not detected | The index is made when the page opens, and the page says "Loading…". Ten areas like Kentucky would need more than a second. |
| The memory of the package never shrinks, and the phone closes the app in the background | The [Verification Plan](#verification-plan) measures it | At most two packs are open. In the trial, one open pack and both indexes needed 28.6 MB. |
| A similar name hides the right one | The trials with 456 names | Exact results come first, and similar ones are a short list of their own |
| Short common words give many similar names: "hole mole" finds 1 climb and 39 similar climbs and areas | Known from the trial | Only 3 of them are shown at first |
| A climber takes "No results" for a proof that a climb does not exist | Not detected | The page shows the date of the downloads, names each one that can't be searched, and says if the server was not reached |
| The downloads and the server have different states of the data. A climb that has moved out of a downloaded area since the download is in both blocks. An area that was deleted and drawn again has a new ID, and is in both blocks too. | Not detected | Accepted: both rows lead to the right page. An update of the download ends it. |
| A filter for the grade hides a climb whose source is wrong | Not detected | All sources count, and unclear ones are listed |
| The index of the server gets too large with more regions. The launch region has [about 208,000 climbs](PLAN-OVERVIEW.md#why-this-order) in OpenBeta. | Measured with each new region | Tried with 3,356 climbs. We expect it to work for about 10,000. After that, the import stores the words and rows that `beta-core` calculates, and the database selects with them. So the rules stay the same on both sides. |
| Many requests, one for each pause while typing | Not detected | 250 ms without a key, and the app keeps answers for 5 minutes. Step 25 limits requests. |
| A very long text makes a search slow for everyone | A test | At most 100 characters |
| The search text, or the list of downloaded areas, is stored by someone in between | Not detected | Today our server logs no addresses. The [notes for later steps](#notes-for-later-steps) have both for step 25 and for the privacy policy. |
| The header is too wide for three links on a narrow phone | A browser test with 320 pixels | The links go to a second line |

## Alternatives Considered

### Alternative A: A stored index file

*   **Pros**: Reading it needs 5 to 9 ms on the computer, instead of 55 ms for each large download, and no pack is opened.
*   **Cons**: 1.5 MB more for Kentucky, and one more file with a version. Downloads from before this phase have none, so the app must be able to make it from the pack anyway. A better rule for names would need new files.
*   **Reason for Rejection**: The index always follows the rules of the current app, and we expect it to be fast enough. The trial in step 2 decides. A file can be added later without a change to what the climber sees.

### Alternative B: PostgreSQL searches on the server

*   **Pros**: Needs no memory in the server. [`pg_trgm`](https://www.postgresql.org/docs/18/pgtrgm.html) is made for similar names in large tables.
*   **Cons**: Its rule for "similar" differs from ours, so the phone and the server would give different results. Grades are not stored as rows, so each import would have to write a table for the search.
*   **Reason for Rejection**: The same code on both sides can be compared. With 3,356 climbs, looking at all of them is fast enough, even in a debug build.

### Alternative C: The app loads the index of the server

*   **Pros**: Every search is fast, and no text leaves the phone.
*   **Cons**: 121 KB compressed for Kentucky alone, and it grows with each region.
*   **Reason for Rejection**: Each import would make every phone load it again, also for a single search.

### Alternative D: One list with the results of both

*   **Pros**: The best result is always at the top, wherever it is from.
*   **Cons**: The list changes when the server answers, and a tap can hit another climb than intended. The app would have to sort again.
*   **Reason for Rejection**: Nothing moves with two blocks, and the climber sees which results work at the crag. The price is that an exact match on the server is below the results of the downloads. So the long lists there are short at first.

### Alternative E: Only the downloads

*   **Pros**: No request, and no index on the server.
*   **Cons**: No search in the browser, and no way to find an area that is not downloaded yet.
*   **Reason for Rejection**: Rejected by the author: a climber must also find areas before downloading them.

### Alternative F: Two typos in long words

*   **Pros**: It found 90% of the misspelled names, when the rule for one typo found 84%.
*   **Cons**: More results that look unrelated, and one more rule.
*   **Reason for Rejection**: Rejected by the author. Both numbers counted a swap as two typos. With a swap as one typo, the chosen rule found 453 of 456, although in another sample.

### Alternative G: Filters in the lists of an area

*   **Pros**: The climber stays on the page of the crag.
*   **Cons**: Two places with the same filters.
*   **Reason for Rejection**: Rejected by the author. Without a text, the results of the search page have the order of the wall too.

### Alternative H: A library for searching

*   **Pros**: [`tantivy`](https://github.com/quickwit-oss/tantivy) and [`fst`](https://github.com/BurntSushi/fst) are made for much larger lists.
*   **Cons**: The package for the app grows, and our rules for typos and accents would have to fit the library.
*   **Reason for Rejection**: Looking at all 3,621 climbs and areas of Kentucky takes at most 2 ms on the computer.

### Alternative I: The first letter of a word must be right

*   **Pros**: Fewer similar names for short words: 16 climbs instead of 74 for "wall".
*   **Cons**: A typo in the first letter finds nothing: 11 of 456 names, instead of 448.
*   **Reason for Rejection**: Rejected by the author. With only 3 similar names shown at first, the long lists are not in the way.

### Alternative J: "Show more"

*   **Pros**: A climber can go through all 914 climbs from 5.10a to 5.11a in Kentucky.
*   **Cons**: With one button for all lists, every list above the tapped one grows too. With one for each list, the address and the request need up to eight numbers.
*   **Reason for Rejection**: Rejected by the author: another filter or a smaller area is the better way through a long list.

## Detailed Implementation Plan

### Order of work

**Before step 1:** the phone must have the app from the end of Phase 2c, with the downloads of Kentucky and Vermont. Step 6 installs the new version over it. Don't update these downloads before.

1.  **The rules** (files 1 to 7). `check:rust`, `coverage:rust`, `wasm` and `test:wasm` pass.
2.  **The index** (files 8 to 15). The same checks pass. Then [measure it on the phone](#a-trial-on-the-phone).
3.  **The server** (files 16 to 25). `check:rust`, `test:db`, `test:wasm` and `check:packs` pass.
4.  **The services of the app** (files 26 to 32). `lint` and `test` pass.
5.  **The page "Search"** (files 33 to 45). `lint`, `test`, `build` and `test:e2e` pass, also on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
6.  **Phone and documentation** (files 46 to 53): the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them.

**New dependencies:** `beta-pack` uses [`form_urlencoded`](https://crates.io/crates/form_urlencoded) (MIT or Apache-2.0) directly. `Cargo.lock` already has it, because the server needs it through other crates. `serde_json` gets its feature `raw_value`, and `tokio` its feature `sync`. All checks use `--locked`, so run `cargo check` once without it after each change of a `Cargo.toml`.

### Target Files to Create/Modify

#### Step 1: The rules

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/search.rs`, `lib.rs` | Create, modify | [Names, grades and types](#the-rules-in-beta-core) |
| 2 | `crates/beta-core/src/grade.rs` | Modify | [`System::steps` and `GradeRange`](#the-rules-in-beta-core). `Grade::overlaps` and `GradeRange` share one function that compares rows. |
| 3 | `crates/beta-core/src/route.rs` | Modify | `Style::name`, with the texts of the API, and `Style::from_name`, which gives `None` for an unknown name |
| 4 | `crates/beta-pack/src/json.rs` | Modify | Its function `style` calls `Style::name` |
| 5 | `crates/beta-core/src/boundary.rs` | Modify | The export `gradeSteps(system)`, which is empty for an unknown system |
| 6 | `crates/beta-core/tests/random_text.rs` | Modify | `words`, `name_fit` and `GradeRange::new` with random texts |
| 7 | `app/wasm-tests/smoke.test.mjs` | Modify | `gradeSteps` |

#### Step 2: The index

| # | File | Action | What |
|---|---|---|---|
| 8 | `crates/beta-pack/src/search.rs`, `lib.rs` | Create, modify | [`SearchIndex`, `Question` and the answer](#the-index-in-beta-pack) |
| 9 | `crates/beta-pack/src/reader.rs` | Modify | `Reader::from_pack(pack: Pack, images: &str) -> Reader`, which `Reader::new` calls after parsing. `Reader::add_to(&self, index: &mut SearchIndex)`. |
| 10 | `crates/beta-pack/src/map.rs` | Modify | `above` is `pub(crate)` |
| 11 | `crates/beta-pack/src/json.rs`, `answer.rs` | Modify | `Content::Search`, one more kind of answer. `climb_summary` is `pub(crate)`. |
| 12 | `crates/beta-pack/src/boundary.rs` | Modify | The class `PackSearch` |
| 13 | `crates/beta-pack/Cargo.toml`, `Cargo.lock` | Modify | `form_urlencoded`, and the feature `raw_value` |
| 14 | `app/wasm-tests/pack.test.mjs` | Modify | `PackSearch` with `pack.json`: it finds the climb "Long" |
| 15 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The times on the phone |

#### Step 3: The server

| # | File | Action | What |
|---|---|---|---|
| 16 | `crates/beta-db/src/pack.rs` | Modify | `load` gets the largest number of climbs as an `Option<usize>`. `/v1/packs` passes `Some(MAX_CLIMBS)`, and the search `None`. |
| 17 | `crates/beta-db/src/import.rs`, `lib.rs` | Create, modify | `last_import`: `SELECT max(id) FROM import_run`, as an `Option<i64>` |
| 18 | `crates/beta-server/src/search.rs` | Create | [`/v1/search`](#the-request) |
| 19 | `crates/beta-server/src/lib.rs`, `packs.rs` | Modify | The route, the index in `AppState`, and the new parameter of `load` |
| 20 | `crates/beta-server/src/error.rs` | Modify | `Error::BadRequest`, with status 400 and the text `bad request`, as JSON like all errors |
| 21 | `crates/beta-server/Cargo.toml`, `Cargo.lock` | Modify | The feature `sync` of `tokio` |
| 22 | `crates/beta-server/tests/search.rs`, `tests/shared/mod.rs` | Create, modify | The [cases](#test-cases). Today `request_with` makes a new server for each request. A second function takes a `Router`, which a test clones for several requests, so that the index is kept between them. |
| 23 | `crates/beta-server/tests/api.rs` | Modify | `whole_answers_are_those_of_the_files` also writes the [two new files](#test-data) |
| 24 | `fixtures/api/search.json`, `search-filter.json`, `fixtures/README.md` | Create, modify | Written by this test |
| 25 | `app/scripts/check-packs.mjs`, `app/wasm-tests/pack.test.mjs` | Modify | [Compare the answers](#comparing-the-phone-and-the-server) |

#### Step 4: The services of the app

| # | File | Action | What |
|---|---|---|---|
| 26 | `app/src/app/core/api-types.ts` | Modify | [`SearchAnswer`](#the-services) |
| 27 | `app/src/app/core/search-question.ts`, `search-question.spec.ts` | Create | [`SearchQuestion`](#the-services): from the address of the page, and back |
| 28 | `app/src/app/core/pack-reader.ts`, `pack-reader.spec.ts` | Modify | [`PackReaders.search`](#the-services), and the new result of `PACK_READER_LOADER` |
| 29 | `app/src/app/core/downloads.ts`, `downloads.spec.ts` | Modify | [`Downloads.search`](#the-services) |
| 30 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | [`Server.search`](#the-services) |
| 31 | `app/src/app/core/beta-core.ts`, `beta-core.spec.ts` | Modify | `gradeSteps`. Empty if the package is not loaded, and the page then has no filter for grades. |
| 32 | `app/src/app/testing.ts` | Modify | The stand-in for the loader also gives `createSearch`. Its `PackSearchApi` answers with a text that the test sets, and counts the calls of `add` and `free`. |

#### Step 5: The page "Search"

| # | File | Action | What |
|---|---|---|---|
| 33 | `app/src/app/pages/search.ts`, `search.html`, `search.scss`, `search.spec.ts` | Create | [The page](#the-page) |
| 34 | `app/src/app/shared/search-filters.ts`, `search-filters.spec.ts` | Create | The filters. Gets a question, and emits a new one. |
| 35 | `app/src/app/shared/search-results.ts`, `search-results.spec.ts` | Create | The four lists of one block. Used once for the downloads and once for the server. |
| 36 | `app/src/app/shared/search-row.ts`, `search-row.spec.ts` | Create | One entry: a `ClimbRow` or an `AreaRow`, and below it "Also called", the areas above, and the mark for their hazards. It is built as `CragRow`, so neither of the two rows changes. |
| 37 | `app/src/app/app.routes.ts` | Modify | `/search` |
| 38 | `app/src/app/app.html`, `app.scss`, `app.spec.ts` | Modify | The link "Search". The header can wrap. |
| 39 | `app/src/app/pages/area.html`, `area.spec.ts` | Modify | "Search in this area", next to "Map", with the ID from the answer |
| 40 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | The [texts of the lists](#the-page) |
| 41 | `app/e2e/search.spec.ts` | Create | The [cases for the browser](#test-cases) |
| 42 | `app/e2e/server.ts` | Modify | Answers `/v1/search` with `fixtures/api/search.json` |
| 43 | `app/e2e/wasm-loads.spec.ts` | Modify | Without downloads, the page "Search" does not load `beta-pack` |
| 44 | `app/e2e/browse.spec.ts` | Modify | The header in a window of 320 pixels |
| 45 | `app/src/app/core/pack-reader.ts` | Modify | The comments that say that only one pack is in memory |

#### Step 6: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 46 | [`README.md`](../../README.md) | Modify | The status, the request, and a search in the [check on Android](../../README.md#check-the-app-on-android) |
| 47 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, without "There is no search yet" |
| 48 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3.1](../FEATURES.md#31-browse-and-discover): B4 works. [§4](../FEATURES.md#4-architecture-overview): the rules are in `beta-core`, and the index is made from packs in `beta-pack`. [§5](../FEATURES.md#5-core-data-model-sketch): which grades count, what is wide, and climbs without a type. |
| 49 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 14 with a link in place of its notes, and the [notes for later steps](#notes-for-later-steps) |
| 50 | [Phase 2a](phase-2a-region-packs.md#notes-for-later-steps), [Phase 2b](phase-2b-downloads.md#notes-for-later-steps) and [Phase 2c](phase-2c-map-view.md#notes-for-later-steps) | Modify | Links to this design in their notes for step 14 |
| 51 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements, and the [table of names and types](#what-the-data-has) |
| 52 | [`.claude/rules/rust-core.md`](../../.claude/rules/rust-core.md) | Modify | The rules of the search are in `beta-core/src/search.rs`, the index in `beta-pack/src/search.rs`. `words` is not `comparable_name`. `gradeSteps` is a third exception for calls from the app. |
| 53 | [`.claude/rules/angular.md`](../../.claude/rules/angular.md) | Modify | `PackSearch` may be imported too, and only `PackReaders` owns it. The page "Search" owns its question, and the address follows without scrolling. |

### Component details

#### The rules in `beta-core`

```rust
// grade.rs
impl System {
    /// All grades from easy to hard, each once. Font in upper case, as `Grade::convert` gives
    /// them. Empty for `Other`.
    pub fn steps(&self) -> Vec<String>;
}

/// The rows from the easiest to the hardest grade of a filter.
pub struct GradeRange { /* the system, and its first and last row */ }
impl GradeRange {
    /// An end can be open, but not both. `None` if a grade or the system can't be read, or if
    /// the hardest grade is below the easiest.
    pub fn new(system: System, from: Option<&str>, to: Option<&str>) -> Option<GradeRange>;
}

// search.rs
/// The words of a name or of a typed text, without case, accents and punctuation.
pub fn words(text: &str) -> Vec<String>;

/// A name, or a typed text, ready to be compared.
pub struct NameKey { /* the words, and all of them as one text */ }
impl NameKey {
    pub fn new(name: &str) -> NameKey;
    /// Has no letter and no digit, such as "???".
    pub fn is_empty(&self) -> bool;
}

/// How well a name fits. The best one is the smallest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameFit { Whole, Start, Words, Similar }

/// `None` if it does not fit, or if one of the two is empty.
pub fn name_fit(typed: &NameKey, name: &NameKey) -> Option<NameFit>;

/// From this length on, a typed word may have a typo.
const TYPO_LETTERS: usize = 4;
/// A grade that covers more rows says too little for a filter.
const CLEAR_ROWS: usize = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit { No, Unclear, Yes }

/// `ranges` has one for routes, one for boulders, or both. Empty means no filter: `Yes`.
pub fn grade_fit(grades: &[Grade], ranges: &[GradeRange]) -> Fit;
/// An empty `wanted` means no filter: `Yes`.
pub fn style_fit(styles: &[Style], wanted: &[Style]) -> Fit;
```

*   **The typo:** the distance of [optimal string alignment](https://en.wikipedia.org/wiki/Damerau%E2%80%93Levenshtein_distance#Optimal_string_alignment_distance) between the typed word and each start of the word in the name. It fits if the smallest one is 0 or 1.
*   **Letters are `char`s,** and not bytes, also for `TYPO_LETTERS`.
*   **The table of accents** covers the letters from `U+00C0` to `U+017F`. Each becomes its letter without the accent, and these become: `æ` `ae`, `œ` `oe`, `ĳ` `ij`, `ß` `ss`, `þ` `th`, `ð` and `đ` `d`, `ø` `o`, `ł` `l`, `ħ` `h`, `ı` `i`, `ŋ` `n`, `ŉ` `n`, `ĸ` `k`, `ſ` `s`. `×` and `÷` are no letters, and separate words. Characters from `U+0300` to `U+036F` are removed.
*   **The apostrophes** are `'`, `’`, `‘`, `` ` `` and `´`.

#### The index in `beta-pack`

```rust
// search.rs
/// More entries than this are not sent. The count has all.
const MAX_ENTRIES: usize = 100;
/// Longer texts are not read.
const MAX_TEXT: usize = 100;

/// What is asked. All parts can be missing.
pub struct Question { /* the typed text, the limit, the areas to leave out, and the filters */ }
impl Question {
    /// From the part of an address after `?`. `None` if a part can't be read.
    pub fn read(text: &str) -> Option<Question>;
}

#[derive(Default)]
pub struct SearchIndex {
    entries: Vec<Entry>,
    /// The areas above what is inside, with their names. Never results, but they can be a limit.
    above: BTreeMap<Uuid, Option<String>>,
    old_ids: BTreeMap<Uuid, Uuid>,
}
impl SearchIndex {
    /// The JSON of the answer. `None` if it can't be written.
    pub fn answer(&self, question: &Question) -> Option<String>;
}

struct Entry {
    id: Uuid,
    what: What,
    /// The name that lists show. `None` if there is none, also if there are other names.
    name: Option<(String, NameKey)>,
    other_names: Vec<(String, NameKey)>,
    /// All areas above, sorted, from `map::above`.
    above: Vec<Uuid>,
    grades: Vec<Grade>,
    styles: Vec<Style>,
    has_topo: bool,
    /// Its place in the order without a text. Empty for an area.
    place: String,
    /// The JSON of the climb or the area in every list, made once.
    json: Box<RawValue>,
    path: Box<RawValue>,
    has_hazard_above: bool,
}
```

**The question has one form on both sides:** the part of an address after `?`, such as `q=creep&types=sport`. The server gets it from the request, and the app gives the same text to the package. So both read it with the same function.

| Part | Value | Can't be read |
|---|---|---|
| `q` | The typed text | More than 100 characters |
| `in` | The ID of the area of the limit | No UUID |
| `without` | IDs of areas, with commas. These areas, and everything in them, are left out. | One is no UUID |
| `types` | Names of types as in the API, with commas, such as `sport,top_rope` | An unknown name |
| `routes`, `boulders` | A system and two grades, such as `yds:5.10a:5.11a`. One of the grades can be empty. | `GradeRange::new` gives `None`, or the system belongs to the other table |
| `topo` | `true` | Any other value |

*   An empty value counts as missing, an unknown part is ignored, and of a part that is there twice, the first one counts.
*   **`q` without letters and digits counts as no text.** Without a text and a filter, all lists are empty.
*   **Old IDs** in `in` and `without` lead to the current ones. An unknown ID in `without` is ignored.

**Making the index, `Reader::add_to`:**

1.  For each area in `inside`, load its climbs once, and sort them with `answer::sorted_routes`, as the page of the area does. The number in this list is the place of a climb. Don't give all climbs of the pack to this function, because it looks at each of them for every area.
2.  A climb gets its place from its first path, as its page shows it. `place` is a text with the lower-case names and the IDs of the areas in this path, and then the number with zeros in front. The IDs keep two crags with the same name apart.
3.  Skip an ID that is already in the index, that is a key of its `old_ids`, or that has no object any more, so that its page would have no answer.
4.  Add the name of every area above something inside to `above`. `Reader::load_area` can read them, because a pack has their objects.
5.  Add the `old_ids` of the pack.

*   **`json`** is the `ClimbSummary` or the `AreaEntry` of every list. For an area, `is_placed` comes from `Reader::above`, the count from `map::climb_count`, and `first_climbs` is empty.
*   **`path`** has the two lowest areas of the first path, the lower one last, as `StepJson`, the form of an area in a path. `has_hazard_above` is true if any area in `above` of the entry has a hazard.
*   **`has_topo`** uses `answer::files` and the photos of the reader, which has only those that can be shown.
*   **Sorting** costs [10 to 26 KB for each new Rust type](../../.claude/rules/rust-core.md). So both orders use the same type of key: a number, a text and an ID. With a text, these are the `NameFit` and the name in lower case. Without one, they are 0 and `place`.
*   **Maps and sets** are made with `collect::to_map` and `to_set`. The file follows the rules in `lib.rs` of the crate, so there is no indexing and no `unwrap`.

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
    /// `question` is the part of an address after `?`, as for `/v1/search`. `undefined` if it
    /// can't be read.
    pub fn answer(&self, question: &str) -> Option<String>;
}
```

#### The request

`GET /v1/search?q=creep&in=<ID>&types=sport,trad&routes=yds:5.10a:5.11a&boulders=hueco:V3:&topo=true&without=<ID>,<ID>`

The answer, with its entries shortened:

```json
{
  "license": {}, "attribution": [],
  "search": {
    "in_area": { "id": "…", "name": "Red River Gorge" },
    "areas": { "count": 0, "items": [] },
    "climbs": {
      "count": 1,
      "items": [
        {
          "climb": { "id": "…", "name": "Creep Show" },
          "area": null,
          "other_name": null,
          "path": [{ "id": "…", "name": "Phantasia", "is_placed": true, "has_hazards": false }],
          "has_hazard_above": false
        }
      ]
    },
    "similar": { "count": 0, "items": [] },
    "unclear": { "count": 0, "items": [] }
  }
}
```

*   **All four lists have the same kind of entry.** It has either a `climb` or an `area`, with all fields of their lists. The other one is `null`.
*   **`count`** is the number of all entries of this list, and `items` has at most 100 of them.
*   **`other_name`** is the other name of the climb or area with the best fit. It is `null` if the name in the list fits equally well or better, and without a text.
*   **`in_area`** is `null` without `in`. If nobody knows the area, it is `null` too, and all lists are empty.
*   **Status 400** if the question can't be read.
*   The answer is compressed with `packs::compressed`, as that of `/v1/map`.

**The index of the server** is in `AppState`, behind a `tokio::sync::Mutex`, with the number of the import that it was made for. A search does this, in this order:

1.  Read the question with `RawQuery` of `axum` and `Question::read`.
2.  Take the lock.
3.  Begin a transaction, and read `last_import`.
4.  If the number is another one than that of the index, or if there is no index: load the packs of the areas at the top, commit, make the index, and keep it with the number. A top area without a pack is skipped. Without any import, the index is empty.
5.  Release the lock, and search.

*   **The lock comes before the transaction.** Otherwise each waiting search would hold one of the 5 connections to the database, and one with an older state could replace a newer index.
*   If making the index fails, nothing is kept, and the next request tries again.
*   Steps 3 and 4 are a function of their own, `Kept::get(number, make)`, so that a unit test can count how often `make` is called.

#### Comparing the phone and the server

For each pack, `check-packs.mjs` asks both sides the same questions, with `in` set to the area of the pack, and compares the answers:

*   `q` with `wall`, `creap show`, `hole mole`, `arete`, `jacmac` and the name of every 50th climb
*   `routes=yds:5.10a:5.11a`, `routes=french:6a:6b`, `boulders=hueco:V3:V5`, `types=sport`, `topo=true`, and `routes=yds:5.10a:5.11a` together with `types=sport`

It also asks the package `q=wall` with `in` set to the area above that of the pack. The result must be the same as without `in`, apart from `in_area`. All values go through `encodeURIComponent`, because a plain `+` in `7a+` would be read as a space.

#### The services

```ts
// api-types.ts
export interface SearchAnswer extends Answer {
  readonly search: {
    readonly in_area: { readonly id: string; readonly name: string | null } | null;
    readonly areas: SearchList;
    readonly climbs: SearchList;
    readonly similar: SearchList;
    readonly unclear: SearchList;
  };
}
export interface SearchList { readonly count: number; readonly items: readonly SearchEntry[] }
/** Either `climb` or `area` is not `null`. */
export interface SearchEntry {
  readonly climb: ClimbSummary | null;
  readonly area: AreaEntry | null;
  readonly other_name: string | null;
  readonly path: readonly PathStep[];
  readonly has_hazard_above: boolean;
}

// search-question.ts
export interface SearchQuestion {
  readonly q: string;
  /** The ID of an area, in lower case. */
  readonly in: string | null;
  readonly types: readonly string[];
  readonly routes: GradeRange | null;
  readonly boulders: GradeRange | null;
  readonly topo: boolean;
}
/** An end that is `null` is open. Never both. */
export interface GradeRange {
  readonly system: string;
  readonly from: string | null;
  readonly to: string | null;
}
/** Drops what it can't read, because an address can have any text. */
export function readQuestion(params: ParamMap, steps: (system: string) => readonly string[]): SearchQuestion;
/** For the address, the request and the package. Leaves out what is not set. */
export function toParams(question: SearchQuestion): Record<string, string>;
/** There is no letter or digit in the text, and no filter. The limit does not count. */
export function isEmpty(question: SearchQuestion): boolean;

// pack-reader.ts
/** What the app uses of `PackSearch`. */
export interface PackSearchApi {
  add(pack: PackReaderApi): void;
  answer(question: string): string | undefined;
  free(): void;
}
/** The result of `PACK_READER_LOADER`. Only its factory knows the classes of the package. */
export interface PackPackage {
  read(pack: string, images: string): PackReaderApi;
  createSearch(): PackSearchApi;
}
export interface StoredPack { readonly key: string; readonly load: () => Promise<string> }
export class PackReaders {
  /**
   * The newest pack is first. Not a promise if the index of these packs is in memory. Fails with
   * `PackProblem('not loaded')` if the package does not load.
   */
  search(packs: readonly StoredPack[], question: string): SearchText | Promise<SearchText>;
}
export interface SearchText {
  readonly text: string;
  /** The keys of the packs that are not in the index, with the reason. */
  readonly skipped: ReadonlyMap<string, unknown>;
}

// downloads.ts
export interface SearchedDownloads {
  /** `null` if there is a problem, or if no download can be searched. */
  readonly answer: SearchAnswer | null;
  /** Of the oldest download that counts. */
  readonly downloadedAt: string | null;
  /** The areas that were searched, for `without`. */
  readonly areas: readonly string[];
  /** The limit is completely in a download, so the server is not needed. */
  readonly isComplete: boolean;
  /** The names of the downloads that can't be searched. `null` for one without a name. */
  readonly unreadable: readonly (string | null)[];
  /** The package does not load, or the list of downloads can't be read. */
  readonly hasFailed: boolean;
}
export class Downloads {
  /** `null` if there are no downloads, or if this is not the app. Never fails. */
  search(question: SearchQuestion): SearchedDownloads | null | Promise<SearchedDownloads | null>;
}

// server.ts
/** `undefined` sends nothing. Call it in an injection context. */
search(question: Signal<{ question: SearchQuestion; without: readonly string[] } | undefined>):
  HttpResourceRef<SearchAnswer | undefined>;
```

*   **The text for the package** is `new URLSearchParams(toParams(question)).toString()`.
*   **`PackReaders.search`** runs in the queue that already makes sure that packs are opened one after the other. For each pack it takes the open reader if it is of this pack. Otherwise it opens the pack, adds it, and frees it at once. A reader that a page has opened stays.
*   **The index is kept with the keys of all packs that it was asked for,** also those that were skipped. So a damaged pack does not make it new with each search. The old index is freed before a new one is made, and also if one of its packs is deleted or replaced.
*   **A skipped pack** is handled as in `Downloads.ask`: if the download was updated or deleted in the meantime, the search starts again with the new list. Otherwise it is marked as broken. This changes `list`, but not the kept index.
*   **Without a readable list of downloads** after 3 s (`LIST_TIMEOUT_MS`), `hasFailed` is true. If the list arrives later, the page asks again, because `list` is a signal.
*   **`isComplete`** is true if `contents.ids` of a download that was searched has the limit. Then `downloadedAt` is that of the oldest download that has it. Otherwise it is that of the oldest one that was searched.
*   **`without`** is in the request only if there are downloads, and if they know the area of the limit. `areas` has `contents.area` of each download that was searched.

#### The page

*   **The page owns the question** as a signal. It starts with the one from `ActivatedRoute.queryParamMap`. If the address changes and the page has not written it itself, for example after a tap on "Search" in the header, the question is taken from there again.
*   **Writing the address:** `router.navigate([], { queryParams, replaceUrl: true, scroll: 'manual' })`. Without `scroll: 'manual'`, the router would scroll to the top after each change, because the app sets `scrollPositionRestoration`.
*   **The address is written** 250 ms after the last key, at once after a filter, and at once if the climber taps a result. So the back button never leads to an older text.
*   **The downloads** are asked with every change, also with an empty question when the page opens. This makes the index before the first key. A result that is not a promise is used in the same step. One that arrives later is used only if the question is still the same.
*   **The server** is asked with the question that is in the address, after the downloads have answered, and never if `isEmpty` or `isComplete`. While it loads, its block shows "Searching the server…" and no older results.
*   **Going back:** the router restores the position right after the page is drawn. This works because both results are there at once: the index is in memory, and the service `Server` keeps answers for 5 minutes. The first question from the address does not wait 250 ms.
*   **Open lists, and if the filters are open,** are in the state of the history entry, as the view of the [map](phase-2c-map-view.md#the-services). Otherwise the page would have another height after going back. A new question closes the lists. The state is written with each change of the address too, because the router replaces it.
*   **Problems** are texts with `role="status"`, and not the component `LoadState`. That one shows a heading of its own and moves the focus there, which would close the keyboard while typing. The heading of the page is always "Search".
*   **A filter keeps its system.** If the climber changes the settings, the choices of a filter that is set stay in the system of the address. "Clear filters" goes back to the settings.
*   **The field** has `type="search"`, `maxlength="100"`, `enterkeyhint="search"`, a label, and no correction by the keyboard. Enter closes the keyboard.
*   **For screen readers,** the text with the counts has `role="status"`, and follows the address, so that it is not read after each key. Each list has a heading.

| Text | For 0, 1 and many |
|---|---|
| Headings | Left out; "Areas (1)"; "Areas (84)". The same for "Climbs", "Similar names" and "Unclear grade or type". |
| For screen readers, for each block | "No results"; "1 result"; "914 results", as the sum of all lists |
| Button of a short list | None up to 3 entries; "Show all 35"; "Show the first 100" if there are more |
| End of a list with more than 100 | "The first 100 of 914. Add a filter, or search in a smaller area." |

#### Test data

`whole_answers_are_those_of_the_files` writes two files from the [made-up data](../../fixtures/README.md):

| File | Question | It must have |
|---|---|---|
| `search.json` | `q=long` | The area "Long Wall", and the climb "Long" with its path |
| `search-filter.json` | `routes=yds:5.6:5.9` | Several climbs in the order of their crags, and "Nobody Graded This" in `unclear` |

The browser test for the position makes a longer list from these entries, as `browse.spec.ts` does for a page with many climbs.

#### A trial on the phone

Step 2 measures the finished package before the app uses it. Unlock the phone, and serve a small page with the package and the pack of Kentucky through `adb reverse`, as in [Phase 2a](phase-2a-region-packs.md#the-trial-on-the-phone). On each of 3 new pages, measure loading the package, reading the pack, opening it, making the index and one search, as one time. Then do all but the first part 6 more times. If the median of the 3 first times is above 400 ms, stop and tell the author.

### Test cases

**The rules** (step 1):

| Case | Expected |
|---|---|
| `words` of "Emma’s New Shoes", "Ralph & Bob's", "Vidal-Bost Memorial Arête", "Holé Molé", "Straße", "5 × 3", "???" | `emmas new shoes`; `ralph and bobs`; `vidal bost memorial arete`; `hole mole`; `strasse`; `5 3`; nothing |
| "Arête" with a separate accent | The same as with a combined one |
| Each row of the [table of names](#names) | Its order |
| "jacmac" and "Jac Mac" | `Whole` |
| "creap", "crep", "creeep", "cerep", "xreep" and "reep" for "Creep" | `Similar` for each |
| "craap" for "Creep": two wrong letters | `None` |
| "wll" for "Wall", and "bix" for "Box": typed words of 3 letters | `None` for both |
| "gentrificaton" and "gentrifcat" for "Gentrification" | `Similar` for both |
| "wall, long" for "Long Wall" | `Words` |
| An empty text; an empty name | `None` for both |
| `GradeRange` for YDS with 5.10a and 5.11a; 5.9 and open; open and 5.9; for Font with 6A and 6A | The rows 57 to 68; to the last row; from the first row; the rows of Font 6A, in the table for boulders |
| With both ends open; 5.11a and 5.10a; an unknown grade; an unknown system | `None` for each |
| The filter 5.10c to 5.11a, and a climb with `5.10` | `Yes` |
| The filter 5.10a to 5.10d, and a climb with `5.9` and `5.10a` from two sources | `Yes` |
| The same filter, and a climb with `5.12a`; without a grade; with `3rd`; with only `5.7-5.12` | `No`; `Unclear`; `Unclear`; `Unclear` |
| The same filter, and a climb with `5.6` and `5.7-5.12` | `No`, because the clear grade counts |
| A filter only for routes, and a climb with `V3`; the same filter and V2 to V4 | `No`; `Yes` |
| French 5a to 5c, and a climb with `5/6` | `Unclear` |
| The filter Trad, and a climb with Sport and Trad; without a type; with Boulder | `Yes`; `Unclear`; `No` |
| `steps` of each system | From easy to hard, each once, and each can be read again |
| `Style::from_name` with each name; with `sprot` | The same type; `None` |
| Random texts | Nothing panics |

**The index** (steps 2 and 3):

| Case | Expected |
|---|---|
| The questions of `search.json` and `search-filter.json`, for the pack in `fixtures/api/` and for the server | The same answers |
| Two packs with the same climb | Once, from the first one |
| A newer pack has a climb as B, with A as an old ID, and an older one has it as A | Once, as B |
| A climb in two areas, and `in` with each of them | Found with both, and listed once |
| `in` with an old ID; an unknown one | As with the current one; no results, and `in_area` is `null` |
| `in` with the area above the pack | The results of the pack, and `in_area` has its name |
| A text that fits the name of an area above the pack | That area is no result |
| `without` with an area, and a text that fits this area; a climb in it; a climb next to it | Left out; left out; found |
| A climb whose other name fits; where both names fit equally; where the other one fits better | `other_name` has it; `null`; has it |
| A climb that has only other names | Found, and `other_name` has the name |
| A photo without a complete credit, and `topo` | The climb is not listed |
| An area anywhere above with a hazard | `has_hazard_above` |
| No text, and a filter | The order of the crags, and in each crag from left to right. Two crags with the same name don't mix. |
| A climb without a name, by a filter | Listed, with `null` as its name |
| A filter, and a text that fits an area | No areas |
| A filter for a grade, and a similar name of a climb without a grade | In `unclear`, and not in `similar` |
| A loop in the tree | It ends |
| 101 climbs that fit | 100 entries, and the count 101 |
| Nothing is asked; only `in` | Four empty lists. With `in`, `in_area` has the area. |
| A pack without `maps`, as from before Phase 2c | It can be searched |
| `routes=yds:5.99:`; `routes=hueco:V3:`; `in=x`; `without=x`; `types=sprot`; `topo=1`; a text with 101 characters | Status 400 as JSON, and `undefined` from the package |
| `types=`; `new=1`; `q=7a%2B` | No filter; ignored; the text `7a+` |
| An import between two requests to the same router | The second one finds the new climb |
| `Kept::get` with the same number; with another one; after an error | `make` is not called; is called; is called again |
| Two requests at the same time after the start | Both have results |
| A database without an import | Empty lists |
| A database that does not answer, and then does | 503, and then results |

**The services** (step 4):

| Case | Expected |
|---|---|
| A second search with the same downloads | Not a promise, and no pack is opened |
| A download is updated; is deleted | The index is made again, and the old one is freed |
| Three downloads, and no open pack of a page | At most one pack is open at a time, and each is freed |
| The same, and a page has a fourth pack open; has one of the three open | At most two are open, and that of the page stays; it is used |
| One of two packs is damaged | The results of the other one. The damaged one is in `unreadable` and not in `areas`. The next search opens no pack. |
| A download is updated while its pack is read | The search uses the new one |
| A download without a readable `info` file | `null` in `unreadable` |
| The package does not load; the list can't be read; it does not come | `hasFailed`, and `areas` is empty, so the server is asked for everything |
| The limit is in a download; is above it, with results | `isComplete`; not, and the climbs of the download are in the answer |
| The limit in upper case | As in lower case |
| Two downloads of different dates, without a limit; with a limit that only the newer one has | The older date; the newer one |
| `readQuestion` with unknown types, an unknown grade, or one parameter twice | They are dropped; the first one counts |
| `readQuestion` after `toParams` | The same question |
| `isEmpty` with "???"; with only a limit; with `topo` | `true`; `true`; `false` |

**The page** (step 5):

| Case | Expected |
|---|---|
| Each state of both blocks, and each row of the [cases of the whole page](#what-the-climber-sees) | Its texts |
| The page opens without a text | The packs are read, and the server is not asked |
| Three keys within 250 ms | Three searches in the downloads, and one request |
| A filter | One request at once |
| The server answers after the downloads | The block of the downloads does not change |
| An old answer arrives after a new question | It is not shown |
| A tap on a result within 250 ms after a key, and back | The newest text |
| A tap on "Search" in the header, with a question | The page is empty |
| The settings are French and Font; as recorded | The choices are grades of French and Font; of YDS and the V scale |
| The hardest grade below the easiest, and the other way round | The end that was not changed moves |
| 3, 4, 100 and 101 similar names | No button; "Show all 4"; "Show all 100"; "Show the first 100", and the text at the end |
| "Search everywhere"; "Clear filters" | The same question without `in`; without filters, and with the text and `in` |
| A row with another name; with a hazard above; with a dangerous rating | "Also called: …"; "Hazard in this area"; the mark of every list |
| A problem of the server while the climber types | The focus stays in the field, and there is one `h1` |

**Browser** (step 5, `app/e2e/search.spec.ts`):

| Case | Expected |
|---|---|
| Search online with a long list, scroll, open a climb, and go back | The same results at the same position |
| Scroll down with a long list, and change a filter | The page does not jump to the top |
| Download "Red River Gorge", stop the server, load the app again, and search for "made up wal" | The crag is found, with the date of the download. The second block says "Can't reach the server." |
| "Search in this area" in the download | No request to `/v1/search` |
| "Search in this area" on a page above the download, without a server | The crag is found |
| A window of 320 × 568 pixels, with open filters | Nothing is wider than the window. All buttons and links are at least 44 pixels high. |
| All requests of the page | Only to the app and the server |

### Verification Plan

Start with the database of [Phase 2c](phase-2c-map-view.md#verification-plan). This phase changes no table and imports nothing. The values from before it were measured at the [end of Phase 2c](../research/osm-openbeta-data-coverage.md#maps), apart from the size of `beta-core`, which is that of the build of 2027-01-02.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| `test:e2e` on Chromium 119 | Passes |
| `check:packs` | No difference, also for the searches |
| Size of the package `beta-pack` | At most 60 KB more than 532,909 bytes |
| Size of the package `beta-core` | At most 3 KB more than 68,896 bytes |
| JavaScript that the start of the app loads | At most 5 KB more than 389,865 bytes, not compressed |
| `/v1/search`, with a debug build | The first one at most 1.5 s. After that, the median of 20 requests is at most 100 ms. |
| Memory of the server before and after the first search | Note both values |
| **On the phone,** in airplane mode, with the downloads of Kentucky and Vermont from before this phase: start the app and search for "creap show" | 3 climbs "Creep Show" under "Similar names" |
| Time from a key to the drawn results, with Chrome's [remote debugging](https://developer.chrome.com/docs/devtools/remote-debugging): a recording of the first search after the start, and of 5 later ones | At most 0.5 s; at most 0.3 s |
| Start of the app on the phone, `adb shell am start -W`, 5 times, with both downloads | The median of `TotalTime` is at most 20 ms longer than 295 ms |
| Memory of the package after 5 searches, with pages of Kentucky in between: a heap snapshot in the same tool, and the size of its `WebAssembly.Memory` | At most 40 MB |
| Open a result, and go back with the gesture of the system | The same results at the same position |
| "Search in this area" on the page "USA", online and in airplane mode, with "creep show" | The 3 climbs, both times |
| With a network, delete Kentucky and search for "creep show" | The climbs are now under "Outside your downloaded areas" |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the page with open filters | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

**The results for the data of 2027-01-02,** counted by the trial with the rules of this document. These are the numbers in the headings:

| Filter | Climbs | Unclear |
|---|---|---|
| Kentucky, routes from 5.10a to 5.11a | 914 | 46 |
| The same, and the type Sport | 670 | 45 |
| Kentucky, the type Sport | 2,218 | 54 |
| Kentucky, routes from French 6a to 6b | 575 | 46 |
| Kentucky, boulders from V3 to V5 | 27 | 46 |
| Vermont, routes from 5.10a to 5.11a | 4 | 2 |
| Kentucky, has a topo | 0 | 0 |
| Vermont, has a topo | 7 | 0 |

| Text, in both states | Areas | Climbs | Similar names: climbs and areas |
|---|---|---|---|
| `creep show` | 0 | 3 | 0 |
| `creap show` | 0 | 0 | 3 (3 and 0) |
| `arete` | 0 | 9 | 0 |
| `wall` | 84 | 6 | 82 (74 and 8) |
| `long wall` | 1 | 2 | 2 (2 and 0) |
| `hole mole` | 0 | 1 | 39 (35 and 4) |
| `jacmac` | 0 | 1 | 0 |
| `emmas new shoes` | 0 | 1 | 0 |

If the data is newer, the counts can differ. The author explains every difference.

**Result on 2027-01-02:** everything is as expected ([measurements](../research/osm-openbeta-data-coverage.md#search)), with one limit missed, and with these differences and additions. All 16 rows of the two tables above have exactly these counts.

*   **The start of the app loads 6,581 bytes more JavaScript,** 386,969 in place of 380,388, both measured in the same way. The limit was 5 KB. About 2 KB are the search in `Downloads`, 1.5 KB the index in `PackReaders`, and 1.4 KB the text of the question. The rest is the link, the route, the labels and the request. Splitting this code would save about 1 KB and still miss the limit. The start is not slower.
*   **The index on the phone takes 306 ms,** the median of the 3 first times in [step 2](#a-trial-on-the-phone). The limit was 400 ms, but we had expected less than 250 ms. About 100 ms of it is reading the pack through USB. In the finished app, the first results are there 247 to 274 ms after the page opens.
*   **The start time was compared again on the same day.** The old version had a median of 260 ms in the morning, and the new one 305 ms right after its installation. With both installed new one after the other, the old one had 307 and 308 ms, and the new one 303 and 307 ms. So the start became slower with any new installation, and not with the search.
*   **What nobody had tried before works:** two packs of Kentucky open at the same time, with two indexes, need 30.7 MB. The server needs about 12 MB more after the first search. One text of a question gave the same answer on the server and in the WASM package, for all 24 that were tried.
*   **Times were measured with a script in the page,** through remote debugging, from the event of the key to the next drawn frame, and not with a recording of the developer tools. The memory is the size of `WebAssembly.Memory`, without a heap snapshot.
*   **"Search in this area" on "USA" in airplane mode** found the 3 climbs in the downloads. The block of the server said "No results" and not "Can't reach the server.", because the app keeps each answer for 5 minutes.
*   **The two agents** found nothing that blocks. They found two gaps in this design, which are fixed, each with a test. Both are marked with "Changed on 2027-01-02, after a review" in this document: an [older download adds its areas above](#where-the-index-comes-from) to entries that a newer one already has, and the app [sends no IDs](#two-blocks-and-no-merging) if the downloads don't know the area of the limit. The credits are now also shown next to the name of the limit if nothing is asked yet.
*   **The block of the server keeps its height while it is asked again.** Otherwise the page became shorter with each change of a filter, and jumped.
*   **The package `beta-pack`** first had 593,904 bytes after the two fixes, more than the limit, because of a map with a new type of values. With a type that already existed, it has 589,329.
*   **A code review before the merge** found three mistakes in going back, which are fixed, each with a test. The filters were closed again, so the old position showed other results. "Show all" was forgotten if it was tapped within 250 ms after a key. In the same short time, a result that was tapped after a new key brought back the open lists of the question before.
*   **Deleting Kentucky** moved the 3 climbs to "Outside your downloaded areas", and after a new download they were in the first block again.

### Notes for later steps

File 49 adds these to the build plan:

| Step | Note |
|---|---|
| Each new region | Measure the first search of the server and its memory. From about 10,000 climbs on, the import may have to store the words and rows that `beta-core` calculates, so that the database can select with them. Check names in other alphabets, and letters that the table of accents does not have. |
| 15, offline audit | Without a network, the block of the server says "Searching the server…" for up to 10 s. Check that this is not in the way. |
| 16, ticks | The results can show which climbs are ticked, and filter by it |
| 25, accounts | Limit `/v1/search`. Don't log its text, its limit or the list of downloaded areas, also not in the web server that delivers the page in a browser. While the index is made, other requests wait, as for packs. Decide if the app should send fewer downloaded areas. |
| First release | The privacy policy must say that our server gets the text of a search and the list of the downloaded areas |
| 29, deltas | The search does not find new climbs in a downloaded area. A hint could say that there are some. |
| 30, near me | Sort the results by distance |
| Filters on the map | `SearchIndex` has the grades of each climb and the IDs of all areas above it, so they can be combined for each crag |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
