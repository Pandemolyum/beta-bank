# Phase 1d: Area and Climb Screens

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-25
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

This design adds the first screens with climbing data to the app. A climber can walk from an area down to a single climb, and read what [OpenStreetMap](https://www.openstreetmap.org/copyright) (OSM) and [OpenBeta](https://openbeta.io/) say about it. It covers step 8 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path): the area hierarchy ([B1](../FEATURES.md#31-browse-and-discover)) and the climb page ([B3](../FEATURES.md#31-browse-and-discover)).

The screens work **online only**. They get their data from the [read API](phase-1c-read-api.md) of Phase 1c, on the development computer. Downloads follow in [step 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise). **Added on 2026-12-31:** they [work](phase-2b-downloads.md).

To see them, start the database and the server as in [Phase 1c](phase-1c-read-api.md#overview), and then the app. All commands run from `app/`, and [`README.md`](../../README.md) explains them:

```sh
npm run server          # in one terminal
npm start               # in another one, for the browser
```

The phone reaches the same server through its USB cable, with one [more command](#how-the-app-reaches-the-server).

**Words in this document:**

| Word | Meaning |
|---|---|
| Climb | A route or a boulder problem. In code and in the API it is a `route`. |
| Record | What one object of one source says about a climb or an area. One climb can have [several OSM objects](phase-1a-osm-import.md#which-objects-describe-one-climb), such as a line and a separate point for its **top**. |
| `beta-core` | The Rust library with the domain rules. The server uses it, and the app loads it as WebAssembly (WASM). |
| Tree link | The entry that says which area [contains](phase-1c-read-api.md#the-table-tree_link) a climb or an area. If all objects of a climb are gone from the sources, it has none. |
| Not placed | No source says which area contains it. It is then [listed directly below the region](phase-1c-read-api.md#how-the-tree-is-made), here Red River Gorge. |
| Order along the wall | The position of a climb from left to right, from [OpenBeta](phase-1b-openbeta-import.md#the-order-along-the-wall) |
| Hazard tag | An OSM tag about a danger, such as `climbing:hazard:long_runout=yes` |
| Safety rating | `PG`, `PG13`, `R` or `X` in OpenBeta, for how well a climb can be protected ([meaning](https://en.wikipedia.org/wiki/Yosemite_Decimal_System)) |
| List | The areas and climbs on the page of an area |

"Step" with a number from 7 on is a step of the [build plan](PLAN-OVERVIEW.md). "Work step" is a step of [this plan](#order-of-work).

**Decided by the author on 2026-12-25:**

*   **Lists show one grade, that of OpenBeta,** with a mark if there are more. The climb page shows all grades with their sources.
*   **What is not placed has its own section** at the end, with the number of climbs and the names of the first ones. Areas in it without climbs are left out.
*   **"May be closed" is a warning,** in lists and on the climb page, if a name contains the word "closed".
*   **The app opens the first area that offers a choice.**
*   **The server applies the rules of `beta-core`** and sends the results. The app only displays them. No records cross into WASM in this phase.
*   **The app has its own small set of styles** (SCSS), and no component library.

**Decided after the review, on the same day:**

*   **Climbs with and without an order along the wall are two lists.**
*   **A length without a unit is shown in metres,** with a sentence that says so.
*   **Red is only for "Not confirmed".** Real dangers are in a box in the warning color, at the top of the page.
*   **A hazard of an area is marked in the path** above each climb in it, and in lists.

## The Problem

### What the screens must handle

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-25 with a request for each of the 304 areas and 3,318 climbs of Red River Gorge.

| What | Count | Shown as |
|---|---|---|
| Climbs with records from both sources | 963 | One page, each value with its source |
| Climbs with more than one grade text | 208. All of them have a grade from OpenBeta. | [One grade and a mark](#the-area-page) in lists |
| Climbs whose grades don't overlap | 99, such as "Relay Race" with 5.10c and 5.11 | [A note](#the-climb-page) |
| Climbs without a grade | 41 | "No grade" on the page, nothing in lists |
| Climbs with an unreadable grade | 5: `3rd` and `4th` | The text of the source |
| Climbs without a name | 20 | "Unnamed climb" |
| Climbs called "Unknown" or "[Redacted]" | 8 | This text, because it is what the source says |
| Climbs with the word "closed" in a name | 16. For 8 of them, only another name says so, such as "Jac Mac (closed)". | A warning |
| Climbs with a safety rating | 120: 75 PG, 33 R and 12 X | With an explanation. R and X are warnings. |
| Climbs with a length | 1,422, all from OSM. **None states its unit,** and 42 say that the length covers the whole climb. | [In metres, "Not confirmed"](#length) |
| Climbs with bolts | 706 | The number |
| Climbs with a number of pitches | 49 | The number |
| Climbs with an anchor | 0 | ["Not confirmed"](#anchor) |
| Climbs with a first ascent | 2,317 | The text |
| Climbs with a description | 73. None contains HTML. | Plain text |
| Areas whose climbs all have an order along the wall | 141 | One list |
| Areas where only some climbs have one | 76, such as "Long Wall" with 40 of 61 | Two lists |
| Areas where no climb has one | 29 | One list |
| Areas that are not placed | 36. Two each are called "Left Side", "Left Wall" and "Right Side". | In [their own section](#the-area-page) |
| Areas of these that contain nothing | 21 | Only counted |
| Climbs that are not placed | 12. 11 have no name and no grade. | In the same section |
| Placed areas that contain nothing | 12 | "No climbs recorded" |

The longest list has 61 climbs, and the longest name 48 characters.

### Hazards are not read yet

`beta-core` reads only two of OSM's hazard tags, those about anchors. Worldwide, 14 such tags are in use. 209 climbing objects have at least one that warns of something, and **44 of these are crags or areas** and not climbs ([Overpass](https://overpass-api.de/), 2026-12-25). All values are `yes` or `no`. The [OSM wiki](https://wiki.openstreetmap.org/wiki/Climbing) also allows a number of metres for `long_runout` and `first_bolt_high`.

Red River Gorge has none today. But the next import can bring one, and a climber must not miss it.

### What can go wrong

*   **A screen looks more certain than its data.** "30" without a unit can be feet, and can be one pitch of several. A climber chooses a rope with it.
*   **An empty field looks like good news.** "No anchor recorded" and "there is no anchor" are different messages, and so are "no hazard recorded" and "no hazard".
*   **A real danger looks like routine.** Every known length is "Not confirmed", so this mark is on many pages. A hazard is rare.
*   **Text from the sources is shown as HTML.** Anyone can edit both sources.
*   **The app and the server disagree about the format.** The app then shows `undefined`, or nothing.
*   **The credit is missing.** The data is under the ODbL, which [requires attribution](../FEATURES.md#23-data-strategy).

## Goals

1.  **Every climb with a tree link can be reached** by tapping from the start page. Areas that are not placed and have no climbs are left out, and the page says how many.
2.  **The climb page shows every fact in [its table](#the-climb-page),** with its source. If the grades don't overlap, it says so.
3.  **Every known length and anchor is marked as unconfirmed,** by the [trust rule](../FEATURES.md#5-core-data-model-sketch). An unknown length, anchor or number of bolts is shown as unknown.
4.  **Every hazard tag of OSM is shown** on the page of its climb or area, unless its value is `no`. This also applies if `beta-core` does not know its name.
5.  **Every page with data shows the attribution and the license,** and each record links to its source.
6.  **A page that can't be loaded says why, and offers to try again.**
7.  **The screens work on Chromium 119,** the minimum version of the Android WebView, and on the author's phone (WebView 159).
8.  **The screens meet [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/)** in contrast, keyboard use and headings. Touch targets are at least 44 CSS pixels high.

## Non-Goals

*   **Working without a network** (steps 11 and 12). Without the server, the app says so.
*   **Choosing a grade system or feet** ([S1](../FEATURES.md#36-settings-and-accessibility), step 9). Grades are shown as the source wrote them, and lengths [nearly so](#length).
*   **Photos and topos** (step 10), **a map** (step 13), **search and filters** (step 14).
*   **Confirming lengths and anchors** ([open question 7](../FEATURES.md#6-open-questions)). Until then, every known value is unconfirmed.
*   **Dark mode and crag mode,** a display for bright sun (step 28). The colors are variables, so that these can be added.
*   **A server that others can reach** (step 25), and a deployed web app.
*   **Warnings for suspicious values,** such as a length of over 50 m without a unit. 4 climbs have one. "Not confirmed" stands next to each of them.
*   **Translations** (step 36). The texts are English and stay in the templates.
*   **A screen with all license notices** of the app. The [build plan](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features) asks for it before the first release.

## Technical Plan (Architecture)

```text
   Phone or browser                          Development computer

+------------------------+
| pages: start, area,    |
| climb                  |     display only
+------------------------+
            |
            v
+------------------------+   HTTP, JSON   +------------------------+
| core/server.ts         | -------------> | beta-server            |
| keeps answers for      |                | adds the results to    |
| 5 minutes              |                | its answers            |
+------------------------+                +------------------------+
                                              |              |
                                              v              v
                              +------------------+  +------------------+
                              | beta-core        |  | beta-db          |
                              | list grade,      |  | start area,      |
                              | conflict, closed,|  | number of climbs |
                              | hazards          |  |                  |
                              +------------------+  +------------------+
```

### The pages

| Address | Page |
|---|---|
| `/` | Opens the [start area](#the-start-area), in place of itself |
| `/areas/{id}` | One area |
| `/climbs/{id}` | One climb |
| Anything else | "Page not found", with a link to the start |

All pages share a top bar with the name of the app, which leads to the start, and a footer with the version and the commit. If the `beta-core` package can't be loaded, the footer shows the error instead. The pages still work, because they don't need the package yet.

**All text from the sources is shown as plain text,** and never as HTML.

### The area page

From top to bottom:

1.  **The path** from the top: `USA › Kentucky › Red River Gorge`. Each part is a link, and has the mark "Hazard" if that area has one. If there are several paths, each has its own line. If there is none, the page has a link to the start.
2.  **The name** as the heading, and other names below it.
3.  **Warnings,** in one box: gone from all sources, and hazards.
4.  **Areas.** Each has its name, the number of climbs in it at any depth, and the mark "Hazard" if it has one. An area with none says "No climbs recorded".
5.  **Climbs from left to right:** those with an order along the wall.
6.  **Place along the wall unknown:** the other climbs, by name. If no climb has an order, there is only this list, and it is called "Climbs".
7.  **Not sorted into an area yet:** areas and climbs that are not placed. An area here also has the names of its first three climbs, because the [names repeat](#what-the-screens-must-handle). Areas without climbs are left out, and a line counts them: "21 more areas have no recorded climbs".
8.  **Description, position, sources and attribution.**

**Climbs whose side is unknown:** a crag such as Chica Bonita Wall contains areas, and also climbs of which nobody recorded the side. They are listed on the page of the crag, below its areas. This answers the [question of the build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

**One climb in a list:** its name, one grade, the safety rating, and its types, such as "Sport". Then come the marks, each as an icon with a text:

| Mark | When |
|---|---|
| `+` after the grade | There are other grade texts |
| "May be closed" | A name says "closed" |
| "Hazard" | The climb or one of its pitches has a hazard tag |

**Changed on 2026-12-26:** if the climber chose a grade system, lists show the converted grade, and a line above them says so ([Phase 1e](phase-1e-grade-system-and-units.md#which-grade-is-shown)).

### The climb page

1.  **The path and the name,** as on the area page.
2.  **Warnings,** in one box and in this order: gone from all sources, may be closed, hazards of the climb and of its pitches, safety rating R or X.
3.  **Grades.** Each text once, with its sources: "5.10b, OpenStreetMap and OpenBeta". If they don't overlap: "The recorded grades disagree. It is also possible that they describe different climbs."
4.  **Facts:** the values of all records, each with its source. If two records differ, both values are there.
5.  **Pitches,** if the source describes them one by one, with grade, [length](#length) and hazards. **Added on 2026-12-25:** a pitch that is an object of its own has a link to it and the time of its last sync, so that a climber can check a hazard there. If one may be missing, the page says so.
6.  **Sources:** for each record a link to its page, the license, and the time of the last sync.
7.  **Attribution.**

**The facts, and what is shown if nothing is recorded:**

| Fact | Shown | Nothing recorded |
|---|---|---|
| Type | Sport, trad, … | Left out |
| Length | [In metres](#length) | "Unknown" |
| Bolts | The number, "Yes, number not stated", or the text of the source. `0` is "None". | "Unknown" |
| Anchor | [Its kind and bolts](#anchor) | "Unknown" |
| Number of pitches | The number, or the text of the source | Left out |
| Safety rating | The rating with an explanation | Left out |
| First ascent, description | The text | Left out |
| Position | The coordinates and what they describe. For `its_area`: "Position of the crag, not of the climb". | Left out |

**"Unknown" is only for length, bolts and anchor.** Climbers plan their gear with these. A missing safety rating is left out, because 3,198 climbs have none. If OSM has no hazard tag, the page says nothing about hazards. It never says "no hazards".

**Gone from all sources:** "No source has this climb any more", with the latest time in `missing_since`, because only since then do all sources agree. If only one source dropped the climb, the server [leaves its values out](phase-1c-read-api.md#how-a-climb-or-an-area-is-loaded), and the page shows the others without a warning. For areas it is the same.

### Length

Each known length has a small red danger icon and the text **"Not confirmed"**, as the [trust rule](../FEATURES.md#5-core-data-model-sketch) requires. The value is the text of the source. If that has no unit, " m" follows. So `30` is shown as "30 m", and `50 ft` stays as it is. The names in the first column are those of the [API](phase-1c-read-api.md#the-json-format).

| The API says | The page also says |
|---|---|
| `unit_stated: false` | "The source gives no unit. Metres are assumed." |
| `covers: not_stated` | "It may be the length of one pitch, and not of the whole climb." Not for the length of a pitch. |
| `metres: null` | "Unknown", with the text of the source and without the icon. A length of 0 is one of these, and the page never shows "0 m". |
| `longest_pitch` | "Longest pitch: 30 m", also "Not confirmed" |

**Changed on 2026-12-26:** if the climber chose metres or feet, lengths are converted, and the page quotes the source ([Phase 1e](phase-1e-grade-system-and-units.md#which-length-is-shown)).

The page never calls a length the length of the rope ([why](../research/confirming-lengths-and-anchors.md#lengths-that-nobody-can-interpret)).

### Anchor

A known anchor has the same icon and "Not confirmed".

| The API says | The page says |
|---|---|
| `kind` | "Bolted", "Sling", "Tree", "Trad gear", or "The source says that there is no anchor" |
| `bolt_count` | The number of bolts, as for the climb |
| `unstable: true` | "The source says that the anchor is in poor condition" |
| `tags` | All tags of the anchor as text, always. So a value that `beta-core` can't read is not lost. |

A missing or unstable anchor is also a hazard tag, so it is in the warnings at the top too. The repetition is intended. The page never says that lowering off is safe.

### The rules in `beta-core`

| Rule | What it says |
|---|---|
| Grade for lists | The first grade of the first record from OpenBeta that has one. Otherwise the first grade of any record. |
| Grades in conflict | Two records have grades that can be compared, and no grade of the one overlaps a grade of the other. A grade covers one or more [rows of a table](phase-0b-data-types-grades-topo.md#reading-grades), and two grades overlap if they share a row. "5.9" covers the rows of 5.9+ too, but "5.10c" none of 5.11. Grades can be compared if both are readable, and both or neither are for boulders. |
| May be closed | A main or other name contains "closed" as a whole word, without regard to case. "Close Encounters" does not. |
| Dangerous rating | The safety ratings `R` and `X`. **Added on 2026-12-25:** the app decided this at first. An installed app would then miss a changed rule until its next update. |
| Hazards | Every tag `climbing:hazard:<kind>`, unless its value is `no`. They are read for climbs, their pitches and tops, and areas. The two tags about anchors are also hazards, and still describe the [anchor](phase-0b-data-types-grades-topo.md#fields). |

**A hazard whose kind is unknown** is shown with its own name, such as "falling ice" for `climbing:hazard:falling_ice`. If the value is not `yes`, it follows in brackets, as the source wrote it: "Long runout (8)".

**Changed on 2026-12-26:** the server still applies all of these rules. Only the conversion of grades and lengths for display happens in the app, with the WASM package ([Phase 1e](phase-1e-grade-system-and-units.md#which-grade-is-shown)).

### The start area

The server goes down from the top as long as an area contains exactly one area and no climb. Today this gives Red River Gorge. With a second region in Kentucky, it gives Kentucky.

The answer to `GET /v1/areas`, which lists the areas at the top, says which area this is. If there are several areas at the top, there is no start area, and the start page lists them. If the list is empty, the page says "No data yet".

### How the app reaches the server

**The app calls `http://127.0.0.1:3000` everywhere.** On the phone, this address leads to the development computer after one command:

```sh
adb reverse tcp:3000 tcp:3000
```

**The server allows every web page to read its answers,** with the HTTP header [`Access-Control-Allow-Origin: *`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS) (CORS). The data is public, the server can only read, and there are no logins. So neither the browser nor the phone needs a proxy. Errors have the header too. Otherwise the app could not tell "not found" from "no server".

The address is in one place, `SERVER_URL`. A released app needs another address, and [step 25](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp) decides how it gets it.

### Loading, errors and going back

| Case | The page shows |
|---|---|
| Loading | "Loading…" |
| 404 | "No climb found at this address", or the same for an area, with a link to the start |
| No answer, or none for 10 s | "Can't reach the server", and "Try again" |
| Any other status, such as 500 or 503 | "The server has a problem", and "Try again" |

*   **Successful answers stay in memory for 5 minutes.** So the back button shows a list at once, at the position where the climber left it. After that time the app asks the server again, so that a new hazard does not stay hidden.
*   **The back button of Android** goes back one page, and on the first page it puts the app into the background. Capacitor does not do this by itself, so the app needs the official plugin [`@capacitor/app`](https://capacitorjs.com/docs/apis/app).

### One format for the app and the server

The server tests compare whole answers. These expected answers move into files in `fixtures/api/`. The Angular tests and the browser tests use **the same files**:

*   If the server changes its format, its test fails until the file is changed.
*   If a file changes, the TypeScript compiler reports each field that is missing from it or has another type there.

**What this does not find:** a new field that the app does not know, a field that is `null` in every file, and the type of the entries of an empty list.

The TypeScript types use `string` for all fixed texts, such as the kind of an anchor. The compiler can then compare them with a JSON file, and each `@switch` in a template needs a case for unknown texts. That is needed anyway, because the server can be newer than the app. A misspelled text would compile, so a test checks that each fixed text of the API has a label.

### What we have already tried

On 2026-12-25:

| What | Result |
|---|---|
| The rule for conflicts, on the real data | 99 climbs, as in the [earlier count](PLAN-OVERVIEW.md#phase-6-v1-public-release-with-ios) |
| The rule for "closed" | Exactly the 16 climbs, and not "Close Encounters with a Wench" |
| Counting the climbs below each area, in one query | 3,318 in total. Under 60 ms in two single runs. |
| The app of today on **Chromium 119**, from [Playwright 1.39](https://github.com/microsoft/playwright/releases/tag/v1.39.0) | Loads the WASM package and shows its version. The Playwright version of the project can drive this browser. The installer of 1.39 stopped while unpacking it, with Node 26, but `unzip` worked. |
| A request from the app on the phone to the server, through `adb reverse` | Arrives, and only the CORS header was missing. It was a normal debug build without any setting for plain HTTP, on a Pixel 9 Pro with Android API 37 and WebView 159. |
| **Going back to a list** of 61 entries, with answers kept in memory, in a throwaway app | At the old position in 5 of 5 tries, on Chromium 119 and 161, with one request |
| Moving the focus to the heading | The page jumps to the top. With the option `preventScroll` it stays. |
| A file from `fixtures/` in an Angular test | Works, and the compiler reports a missing field |
| The edges of the screen on the phone | The status bar does not cover the page. Capacitor takes care of this. |
| The back button in [Capacitor's source](https://github.com/ionic-team/capacitor/tree/main/android/capacitor/src/main/java/com/getcapacitor) | No code for it. That is why the plugin is needed. |

**Not tried:** the plugin.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust, without a database | Each rule, with real grades and names, and real OSM objects with hazard tags |
| Rust, with a database | Whole answers against `fixtures/api/`, the counts and the start area |
| Angular | Each page with these files, and each variant of a value |
| Browser (Playwright) | Walking from the start to a climb and back, also with the keyboard only, with these files as answers. Runs in CI, and by hand on Chromium 119. |
| Phone and accessibility | By hand |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A climber trusts a wrong length or anchor | Not detected | The red icon, the text "Not confirmed", and what is not known about the value |
| Every known length and anchor is red, and people learn to ignore it | Not detected | [Known since the trust rule](../research/confirming-lengths-and-anchors.md#accepted-and-open-risks). Red is a small mark next to the value. Real dangers have another color and form, and are at the top of the page. |
| The list shows the easier of two grades | The mark `+` | Decided by the author. The climb page shows all grades. |
| A closure is written in another way, such as "access banned" in a description, or belongs to a whole crag | Not detected | Accepted. A page without the warning says nothing about access. |
| "Closed Project" often means a climb that its developer reserves, and not a closure | Not detected | The warning says "may be", and the name is on the page |
| Text from a source contains something harmful | A test with a `<script>` as a name | Angular shows it as plain text, and nothing uses `innerHTML` |
| `Access-Control-Allow-Origin: *` stays when there are logins | Not detected | A [note for step 25](#notes-for-later-steps) |
| Red River Gorge has no hazard tag and no anchor, so its data does not show these parts of the screens | The tests | `fixtures/api/` has made-up examples, and the author looks at them once in the browser ([Verification Plan](#verification-plan)) |
| The new plugin does not work as documented | The check on the phone in [work step 5](#order-of-work) | Tell the author. The rest of the phase does not depend on it. |
| Another Android version blocks plain HTTP | "Can't reach the server" on that phone | A setting for debug builds only, if it happens. A released app uses HTTPS. |
| Chromium 119 on a computer is not the same as a WebView | Not detected | Accepted. The engine and its version are the same, but the Android parts are not tested. |
| The page of the region is slow, because it also loads the climbs of each area that is not placed | Will be measured in [work step 5](#order-of-work) | The goal is that of Phase 1c, 200 ms. Today these are 138 climbs. |

## Alternatives Considered

### Alternative A: The app runs the rules with WASM

*   **Pros**: Closer to offline use, where there is no server.
*   **Cons**: Whole records must cross into WASM. In an [earlier test](../research/import-storage-and-sync-notes.md#types-across-the-wasm-boundary) this made the package grow from 27 KB to 90 KB or more.
*   **Reason for Rejection**: Online use gains nothing from the larger package. The rules are in `beta-core` in any case, so step 11 can still move them to the app when it decides what a region pack contains. **Decided on 2026-12-31:** the server still applies them online, and the app applies them [to packs](phase-2a-region-packs.md#one-version-of-each-rule).

### Alternative B: Angular Material or Ionic

*   **Pros**: Finished and accessible components. Ionic also has page transitions.
*   **Cons**: More code in the app. Ionic adds its own routing on top of that of Angular.
*   **Reason for Rejection**: These pages need links, lists and text, and HTML has all of them.

### Alternative C: The list shows the harder grade

*   **Pros**: The list never shows less than the hardest recorded grade.
*   **Cons**: The list mixes the sources, and grades of different kinds can't be compared.
*   **Reason for Rejection**: One source for all lists is easier to understand, and OpenBeta has a grade for all 208 climbs in question.

### Alternative D: A proxy instead of the CORS header

*   **Pros**: The server does not change.
*   **Cons**: Works only with the development server of Angular. The app on the phone would need another way.
*   **Reason for Rejection**: One header works for both.

### Alternative E: The API leaves out empty areas

*   **Pros**: The app has nothing to filter.
*   **Cons**: Breaks a [goal of Phase 1c](phase-1c-read-api.md#goals): every area is in the tree. Nobody could count what is missing.
*   **Reason for Rejection**: What a page leaves out is a question of display.

### Alternative F: Generate the TypeScript types from Rust

*   **Pros**: The formats can't differ.
*   **Cons**: A new tool in the build, and attributes on every type.
*   **Reason for Rejection**: For three answers, the shared files find the most likely mistakes: a field that is missing, renamed or of another type.

### Alternative G: Only the position tells areas with the same name apart

*   **Pros**: The API already sends it, so no climbs must be loaded.
*   **Cons**: The two called "Left Side" are about 290 m apart. Without a map, coordinates say nothing to a climber.
*   **Reason for Rejection**: The names of the climbs say at once which wall it is.

## Detailed Implementation Plan

### Order of work

1.  **Rules in `beta-core`** (files 1 to 6). `check:rust`, `coverage:rust`, `wasm` and `test:wasm` pass.
2.  **The server sends the results** (files 7 to 13). `check:rust` and `test:db` pass.
3.  **The frame of the app** (files 14 to 25): styles, top bar and footer, address of the server, start page, errors. `lint`, `test`, `build` and `test:e2e` pass. Until work step 4, the start page leads to "Page not found".
4.  **The area and climb pages** (files 26 to 35). The same checks pass, and also `test:e2e` on Chromium 119.
5.  **Phone and documentation** (files 36 to 50): the back button, the [Verification Plan](#verification-plan), and the measurements.

Commit after each step. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them. Only `test:db` and `server` need the database. `Cargo.lock` does not change. `package-lock.json` changes in step 5.

### Target Files to Create/Modify

#### Step 1: Rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/route.rs` | Modify | [`Hazard`, the new fields, and the rules for grades and names](#rules-for-climbs-and-areas), with unit tests |
| 2 | `crates/beta-core/src/area.rs` | Modify | `AreaRecord.hazards` and `Area::has_hazards` |
| 3 | `crates/beta-core/src/grade.rs` | Modify | [`Grade::overlaps`](#rules-for-climbs-and-areas), with unit tests. `convert` has the same check for boulders, so both share it. |
| 4 | `crates/beta-core/src/osm.rs` | Modify | [Reads the hazard tags](#hazard-tags) |
| 5 | `crates/beta-core/tests/real_records.rs`, `tests/osm_join.rs` | Modify | The [cases for hazards](#test-cases). `osm_join.rs` has a list of all files in `fixtures/osm/`, which gets the new one. |
| 6 | `fixtures/osm/hazards.json`, `fixtures/README.md` | Create, modify | Four [real objects](#test-data) with hazard tags, and their date |

#### Step 2: The server sends the results

| # | File | Action | What |
|---|---|---|---|
| 7 | `crates/beta-db/src/tree.rs` | Modify | [`climb_counts` and `start`](#reading-the-tree) |
| 8 | `crates/beta-server/src/json.rs` | Modify | [The new fields](#changes-to-the-json-format) |
| 9 | `crates/beta-server/src/lib.rs` | Modify | [The start area, the counts, the first climbs, and the CORS header](#the-server) |
| 10 | `crates/beta-ingest/tests/load.rs` | Modify | The [cases for counts and the start area](#test-cases) |
| 11 | `crates/beta-server/tests/api.rs` | Modify | Compares with the files in `fixtures/api/`. The cases for the CORS header. |
| 12 | `fixtures/api/areas.json`, `region.json`, `long-wall.json`, `crag.json`, `climb.json` | Create | [Whole answers](#test-data) |
| 13 | `fixtures/README.md` | Modify | Describes `fixtures/api/`, and how to write the files again |

#### Step 3: The frame of the app

| # | File | Action | What |
|---|---|---|---|
| 14 | `app/src/styles.scss` | Modify | [Colors, sizes and basic elements](#styles) |
| 15 | `app/src/index.html` | Modify | `theme-color`. The text "Loading…" stays. |
| 16 | `app/src/app/core/api-types.ts` | Create | [The types of the answers](#the-types) |
| 17 | `app/src/app/core/server.ts`, `server.spec.ts` | Create | [`SERVER_URL`, the requests and the kept answers](#requests) |
| 18 | `app/src/app/app.config.ts` | Modify | `provideHttpClient` with the interceptor, and the router options |
| 19 | `app/src/app/app.routes.ts` | Modify | Only `/` and "Page not found". Each page is loaded when it is first opened. |
| 20 | `app/src/app/app.ts`, `app.html`, `app.scss`, `app.spec.ts` | Modify | Top bar, place for the page, and footer. The footer keeps the test IDs `core-version`, `core-commit` and `core-error`, so `e2e/wasm-loads.spec.ts` does not change. |
| 21 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Create | [Loading and errors](#shared-components) |
| 22 | `app/src/app/shared/attribution.ts`, `attribution.spec.ts` | Create | The attribution and the license of an answer |
| 23 | `app/src/app/shared/page-heading.ts`, `page-heading.spec.ts` | Create | [The heading, the title and the focus](#shared-components) |
| 24 | `app/src/app/pages/start.ts`, `start.spec.ts` | Create | [Opens the start area](#the-start-area) |
| 25 | `app/src/app/pages/not-found.ts` | Create | "Page not found" |

#### Step 4: The area and climb pages

| # | File | Action | What |
|---|---|---|---|
| 26 | `app/src/app/app.routes.ts` | Modify | `/areas/:id` and `/climbs/:id` |
| 27 | `app/src/app/shared/path-nav.ts`, `path-nav.spec.ts` | Create | The paths from the top, with the mark "Hazard" |
| 28 | `app/src/app/shared/warnings.ts`, `warnings.spec.ts` | Create | The box with the warnings |
| 29 | `app/src/app/shared/sources.ts`, `sources.spec.ts` | Create | Link, license and time for each record |
| 30 | `app/src/app/shared/icon.ts` | Create | [The icons](#styles) |
| 31 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Create | [English texts](#labels) for the fixed texts of the API |
| 32 | `app/src/app/pages/area.ts`, `area.html`, `area.scss`, `area.spec.ts` | Create | [The area page](#the-area-page) |
| 33 | `app/src/app/pages/climb.ts`, `climb.html`, `climb.scss`, `climb.spec.ts` | Create | [The climb page](#the-climb-page) |
| 34 | `app/e2e/browse.spec.ts` | Create | The [walk in the browser](#test-cases) |
| 35 | `app/playwright.config.ts` | Modify | [`E2E_CHROMIUM`](#the-old-browser) |

#### Step 5: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 36 | `app/package.json`, `package-lock.json` | Modify | `@capacitor/app` `~9.0.3` |
| 37 | `app/src/app/core/back-button.ts`, `back-button.spec.ts`, `app.config.ts` | Create, modify | [The back button](#the-back-button) |
| 38 | `app/android/app/capacitor.build.gradle`, `app/android/capacitor.settings.gradle` | Modify | Written by `cap sync` |
| 39 | [`README.md`](../../README.md) | Modify | The introduction and "The server" no longer say that the app does not use the server. `adb reverse`, with the phone and Android version that were tested. The check on Chromium 119. The manual Android check now walks to a climb. |
| 40 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status: the app shows areas and climbs, online only |
| 41 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | §5: the [rules](#the-rules-in-beta-core), `hazards` in the records, and the decisions of this design. §3: B1 and B3 work online. B6: the app starts at the climber's position. |
| 42 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | A link to this design. The note about the old WebView is done. The [notes for later steps](#notes-for-later-steps). |
| 43 | [`phase-0a-skeleton-wasm-ci.md`](phase-0a-skeleton-wasm-ci.md#open-questions) | Modify | Open question about older WebViews: answered, with the result on Chromium 119 |
| 44 | [`phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md#open-questions) | Modify | Open questions about disagreeing sources and placeholder names: answered here. The part about hazard tags in "Fields". |
| 45 | [`phase-1a-osm-import.md`](phase-1a-osm-import.md) | Modify | Open questions about climbs that are gone, and about crags called "Right Side": answered here |
| 46 | [`phase-1b-openbeta-import.md`](phase-1b-openbeta-import.md#open-questions) | Modify | Open questions about closed climbs, and about areas without a link: answered here |
| 47 | [`phase-1c-read-api.md`](phase-1c-read-api.md#the-json-format) | Modify | A link from the JSON format to [the changes](#changes-to-the-json-format). Both open questions for step 8: answered here. |
| 48 | [`import-storage-and-sync-notes.md`](../research/import-storage-and-sync-notes.md) | Modify | The two points for step 8 are decided. The files in `fixtures/api/` have made-up data and no OSM data. Records cross into WASM in step 11 at the earliest. |
| 49 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The worldwide counts of hazard tags, the counts of the order along the wall, and the measured times |
| 50 | `.claude/rules/rust-core.md`, `.claude/rules/angular.md` | Modify | `rust-core.md`: step 11 decides the format for records. `angular.md`: requests go only through `core/server.ts`, every `@switch` over a text of the API has a default case, and the screens need the server until step 12. |

### Component details

#### Rules for climbs and areas

```rust
/// A danger that the source names.
pub struct Hazard {
    /// The last part of the tag, such as `long_runout`.
    pub kind: String,
    /// `yes`, or another text such as a number of metres.
    pub text: String,
}

impl Grade {
    /// `None` if the two can't be compared: one is unreadable, or only one is for
    /// boulders.
    pub fn overlaps(&self, other: &Grade) -> Option<bool>
}

impl Names {
    /// A name contains the word "closed".
    pub fn say_closed(&self) -> bool
}

impl Route {
    /// For lists: the first grade of OpenBeta, or else the first one.
    pub fn list_grade(&self) -> Option<&Grade>
    /// There is more than one text or system.
    pub fn has_other_grades(&self) -> bool
    pub fn grades_conflict(&self) -> bool
    pub fn may_be_closed(&self) -> bool
    /// For lists: the safety rating of the first record that has one.
    pub fn safety(&self) -> Option<&str>
    /// A record or one of its pitches has a hazard.
    pub fn has_hazards(&self) -> bool
}

impl Area {
    pub fn has_hazards(&self) -> bool
}
```

*   `RouteRecord`, `Pitch` and `AreaRecord` get `hazards: Vec<Hazard>`.
*   `overlaps` compares the rows of the table, both ends included. Two systems share a table if `is_boulder` is the same for both.
*   `grades_conflict` looks at each pair of records. A pair is in conflict if at least one pair of its grades can be compared, and none of them overlaps. Grades inside one record are never compared with each other.
*   `has_other_grades` is `distinct_grades().len() > 1`.
*   A **word** in `say_closed` is a run of letters. So "(closed)" and "Closed Project" count, and "enclosed" does not. No regex library is needed.

#### Hazard tags

*   One function reads them from the tags. `read_route`, `read_top`, `pitches` and the areas in `read` call it.
*   It takes each tag that starts with `climbing:hazard:`, except those with the value `no`. There is no other exception. The order is that of the tags, which is alphabetical.
*   `Anchor` does not change. Its `kind` and `unstable` still come from the two tags about anchors.

#### Reading the tree

```rust
/// How many climbs are in each area directly in `parent`, at any depth. An area
/// without climbs is not in the map.
pub async fn climb_counts(
    db: &mut PgConnection,
    parent: Option<Uuid>,
) -> Result<BTreeMap<Uuid, i64>, Error>

/// The area that the app opens first. Goes down from the top while there is exactly
/// one area and no climb.
pub async fn start(db: &mut PgConnection) -> Result<Option<Uuid>, Error>
```

```sql
WITH RECURSIVE below (top, id) AS (
    SELECT t.child, t.child
    FROM tree_link t JOIN climbing_id a ON a.id = t.child
    WHERE t.parent = $1 AND a.what = 'area'
    UNION
    SELECT b.top, t.child FROM below b JOIN tree_link t ON t.parent = b.id
)
SELECT b.top, count(*) FROM below b JOIN climbing_id c ON c.id = b.id
WHERE c.what = 'route' GROUP BY b.top
```

`UNION` without `ALL` ends a loop, and counts a climb in two areas once. As in `children`, there is a second text for `parent IS NULL`.

`start` calls `children` once for each level:

| Children | At the top | Below an area |
|---|---|---|
| Exactly one, an area | Go on with it | Go on with it. If it was already visited, the result is the area above it. |
| Anything else, also none | `None` | The area whose children these are |

#### The server

*   **`GET /v1/areas`** gets the field `start` next to `areas`: the ID of the start area, or `null`. There is no new address.
*   **Counts:** the handlers `top_areas` and `area` call `climb_counts` once.
*   **First climbs:** `area` calls the existing `children` for each area in its list that is not placed. It loads all climbs directly in them with one call of `load::routes`, sorts those of each area with the existing `route_entries`, and takes the first three names. Climbs without a name are skipped. Areas without climbs are skipped, because the counts already say so. These are 15 small queries, and only for the region. If the [goal of 200 ms](#verification-plan) is missed, combine them into one. For `/v1/areas`, `first_climbs` is always empty.
*   **The CORS header** is added by a layer around the whole router (`axum::middleware::map_response`), after the two fallbacks, so that errors have it too. No new crate is needed. A `GET` without special headers has no [preflight request](https://developer.mozilla.org/en-US/docs/Glossary/Preflight_request), so `OPTIONS` still gives 405.

#### Changes to the JSON format

Only what changes. Everything else is as in [Phase 1c](phase-1c-read-api.md#the-json-format). The path stays `/v1`, because the app was not using it yet.

| Where | Field | Format |
|---|---|---|
| Answer to `/v1/areas` | `start` | An ID or `null` |
| Area in a list | `climb_count` | A number, at any depth |
| | `first_climbs` | Up to three names of climbs directly in it. Empty if the area is placed. |
| | `has_hazards` | `true` or `false`, for the area itself |
| Area in a path | `has_hazards` | The same |
| Climb in a list | `grade` | As a grade of a record, or `null`. **Replaces `grades`.** |
| | `has_other_grades` | `true` or `false` |
| | `safety` | `text` and `is_dangerous`, or `null`. **Changed on 2026-12-25:** it was only the text. |
| | `may_be_closed`, `has_hazards` | `true` or `false` |
| Climb | `grades` | The list with `sources` that lists had until now |
| | `grades_conflict`, `may_be_closed` | `true` or `false` |
| Record of a climb, record of an area, pitch | `hazards` | A list of `kind` and `text` |
| Record of a climb | `safety` | As for a climb in a list |

#### The types

`api-types.ts` has one interface for each object of the format, with the names of the API (`climb_count`, not `climbCount`). All fields are `readonly`. Fixed texts are `string`. A field that can be `null` says so, and none is optional.

#### Requests

```ts
/** The read API. A phone needs `adb reverse tcp:3000 tcp:3000`. */
export const SERVER_URL = new InjectionToken('SERVER_URL', {
  providedIn: 'root',
  factory: () => 'http://127.0.0.1:3000',
});
```

*   The service `Server` has the functions `topAreas()`, `area(id)` and `climb(id)`. The last two take a signal. Each returns an [`httpResource`](https://angular.dev/guide/http/http-resource), which is stable since Angular 22. `timeout` is 10 s.
*   `id` goes through `encodeURIComponent`, because it comes from the address.
*   **Kept answers:** an interceptor stores each successful answer by its URL, with the time, and returns it for the next request. Whenever it stores or reads one, it drops all that are older than 5 minutes. Errors are not stored, so "Try again" (`reload()`) asks the server.
*   **Position in a list:** `withInMemoryScrolling({ scrollPositionRestoration: 'enabled' })`. It works because a kept answer is on the screen before the router scrolls ([tried](#what-we-have-already-tried)).
*   `withComponentInputBinding()` gives `id` to the pages as an input. Angular keeps the same page when only the ID changes, so nothing may depend on code that runs once at the start.

#### Shared components

| Component | Inputs | What it does |
|---|---|---|
| `load-state` | The resource, and "climb" or "area" | The texts of [this table](#loading-errors-and-going-back). It decides by `status` of the `HttpErrorResponse`: 404, 0 or a timeout, and all others. |
| `page-heading` | The text, and if it is a stand-in such as "Unnamed climb" | The only `h1` of a page, with `tabindex="-1"`. Sets the title to the text and "Beta Bank". Once the answer for the current ID is on the screen, it calls `focus({ preventScroll: true })`, so that a screen reader reads it. Without this option, the page would [jump to the top](#what-we-have-already-tried). |
| `path-nav` | `paths` | The paths, or the link to the start |
| `warnings` | A list of texts | The box. Nothing if the list is empty. |
| `sources` | `records` | The sources |
| `attribution` | The answer | The attribution and the license |

*   While a page loads, it has no `h1`. For an error, `load-state` uses `page-heading` with the text of the error.
*   Lists are `ul` with `a routerLink`. The whole row is the link.
*   All text comes in with `{{ }}`. `innerHTML` is not used anywhere.
*   Links to sources have `target="_blank"` and `rel="noopener"`. In Capacitor, this opens the browser.
*   A page checks `error()` first, then `hasValue()`, because `value()` throws after an error.

#### Labels

`labels.ts` turns fixed texts into English. An unknown text is shown as it is, with spaces in place of underscores.

| Hazard ([OSM wiki](https://wiki.openstreetmap.org/wiki/Climbing)) | Label |
|---|---|
| `animal_nest` | Animal nest: birds, bees or other animals |
| `bad_protection` | Bad protection: old or unreliable gear |
| `death_fall_zone` | A fall here can be fatal |
| `dirty_rock` | Dirty rock |
| `first_bolt_high` | High first bolt |
| `highball` | Highball: a tall boulder |
| `long_runout` | Long runout: large distance between protection |
| `loose_rock` | Loose rock |
| `missing_anchor` | Missing anchor |
| `rockfall_zone` | Rockfall zone |
| `slippery_rock` | Slippery rock |
| `unstable_anchor` | Anchor in poor condition |
| `vegetation` | Vegetation |
| `wet` | Often wet, also in dry weather |

A hazard of a pitch starts with its number: "Pitch 2: Missing anchor".

| Safety rating ([source](https://en.wikipedia.org/wiki/Yosemite_Decimal_System)) | Label | Warning (by the [rule](#the-rules-in-beta-core)) |
|---|---|---|
| `PG` | PG: adequate protection, falls are not long | No |
| `PG13` | PG13: between PG and R | No |
| `R` | R: poor protection, a long fall with injuries is possible | Yes |
| `X` | X: little or no protection, a fall can be fatal | Yes |
| Any other | The text | No |

| Field | Labels |
|---|---|
| Styles, shown as "Type" | Sport, Trad, Boulder, Top rope, Alpine, Ice, Mixed, Aid, Deep water solo, Snow |
| Kind of an anchor | Bolted, Sling, Tree, Trad gear, "The source says that there is no anchor". For `other`, the tags say it. |
| What a position is | Start, Top, Centre, "Position of the crag, not of the climb" |
| Source | OpenStreetMap, OpenBeta |

Times are shown as a date and time of the phone, with Angular's `DatePipe` (`medium`). Coordinates have 5 decimals.

#### Styles

**Variables on `:root`** for colors, sizes and distances: text, muted text, background, surface, border, link, danger, warning. Components never name a color.

| Message | Color | Form |
|---|---|---|
| "Not confirmed" | Danger (red) | A small icon and text next to the value |
| Hazard, missing or unstable anchor, R and X, "May be closed", gone from all sources | Warning | A filled box at the top of the page. In lists and paths, an icon and text. |
| "The recorded grades disagree" | Warning | A line below the grades |

*   Color is never the only sign: every icon has a text next to it.
*   Fonts are those of the system. Nothing is loaded from the internet.
*   One column, at most 40 rem wide, for the phone and the browser.
*   **Icons** are a few SVG shapes inside `icon.ts`, drawn for this project: danger, warning, next. So there is no license to track.

#### The back button

`back-button.ts` runs once at the start, only if `Capacitor.isNativePlatform()`. On the event [`backButton`](https://capacitorjs.com/docs/apis/app#addlistenerbackbutton-) it calls `Location.back()` if `canGoBack` is true, and `App.minimizeApp()` otherwise. The start page replaces itself, so the first area is also the first page. The plugin comes in through an injection token, as `BETA_CORE_LOADER` does, so that a test can replace it.

#### The old browser

If `E2E_CHROMIUM` is set, `playwright.config.ts` uses this program in place of its own Chromium. The check is made by hand, after changes to the styles, after an update of Angular, and before a release:

```sh
E2E_CHROMIUM=<folder>/chrome-linux/chrome npm run test:e2e
```

`README.md` says where to get version 119: `https://cdn.playwright.dev/builds/chromium/1084/chromium-linux.zip`, with the SHA-256 `0a61e647350e8745c830ef726cf6a99b1655abec9476bd83b8a03b6dcd41eaaa`. Unpack it with `unzip`. CI does not run this check, because the file has 163 MB.

### Test data

**`fixtures/osm/hazards.json`** has real objects from OSM, prepared as the [README](../../fixtures/README.md#osm) says. If an object has changed since 2026-12-25, take another one with the same kinds.

| Object | What it is | `hazards` |
|---|---|---|
| `node/11580044121`, "Vlny" | A climb | `long_runout` |
| `way/694147020`, "Ephel Duath" | A crag with 13 hazard tags that all say `no` | None |
| `relation/21355220`, "Konstein" | An area | `bad_protection`, `first_bolt_high`, `long_runout` |
| `relation/17641260`, "Zubák - SZ stěna" | A crag | `loose_rock`, `missing_anchor` |

**`fixtures/api/`** has whole answers of the server to made-up data, under the MIT license of the code. All five files come from **one** data set, so each link in a file leads to the next one. A new helper in `api.rs` makes it from the existing `osm(1)` and `openbeta.json`. It changes them in memory, so the other tests and their counts stay the same:

| Object | Change |
|---|---|
| "Made-up Wall" (`osm/relation/102`) | `climbing:hazard:loose_rock=yes` |
| "Long" (`osm/relation/101`, with two pitches and the OpenBeta climb "The Long") | Grade 5.9, where OpenBeta has 5.7. 8 bolts, `climbing:anchor=bolted`, `climbing:hazard:unstable_anchor=yes`, `climbing:hazard:long_runout=8`. In OpenBeta: the name "The Long (closed)", the safety rating `R`, a first ascent and a description. |
| The pitch `osm/way/11` | `climbing:hazard:missing_anchor=yes` |
| New: a climb in "Made-up Wall" | A name and no grade |
| The climb of "Far Wall", which is not placed | The name "Far Climb" |
| New: "Empty Wall", a crag without members | Nothing else, so it is not placed either |

| File | Answer to | Contains |
|---|---|---|
| `areas.json` | `/v1/areas` | USA, and the region as `start` |
| `region.json` | Red River Gorge | "Long Wall" and "Other Wall" with their counts, "Far Wall" with a first climb, and "Empty Wall" with none |
| `long-wall.json` | "Long Wall" | "Made-up Wall" with a hazard |
| `crag.json` | "Made-up Wall" | Climbs with one grade, with two, with none, with "closed", with `R` and a hazard, and with and without an order along the wall |
| `climb.json` | "Long" | Two records and every warning except "gone" |

The helper replaces every ID by `00000000-0000-0000-0000-` and a number with 12 digits, counted in the order of the text of the main objects. If the environment variable `BETA_WRITE_FIXTURES` is set, the test writes the files instead of comparing them.

### Test cases

**Rules** (step 1, in `beta-core`):

| Case | Expected |
|---|---|
| `overlaps`: 5.9 and 5.9+ | `Some(true)` |
| `overlaps`: 5.10c and 5.11 | `Some(false)` |
| `overlaps`: 5.12a and French 7a+ | `Some(true)` |
| `overlaps`: V1 and 5.9; `3rd` and 5.2 | `None` |
| "Infectious": OSM has UIAA 9- and 5.12b, OpenBeta has 5.12b | No conflict, and the list has 5.12b |
| OSM 5.10c, OpenBeta 5.11 | Conflict, and the list has 5.11 |
| Only OSM has a grade; nobody has one | That grade; `None` |
| Names "Jac Mac (closed)", "Finger Lickin' Good (CLOSED)", "Closed Project" | May be closed, also if it is only another name |
| "Close Encounters with a Wench", "Enclosed" | Not closed |
| The four objects of `hazards.json` | The kinds of [the table](#test-data) |
| Made up: `climbing:hazard:falling_ice=yes`, `climbing:hazard:long_runout=8` | Both are hazards, with their texts |
| Made up: `missing_anchor=yes` on a pitch | In `hazards` of the pitch. `has_hazards` is true. |
| Made up: a hazard on the top of a climb | In the record of the top. `has_hazards` is true. |
| Made up: `unstable_anchor=yes` on a climb | In `hazards`, and `unstable` is true |

**Tree and server** (step 2, with a database):

| Case | Expected |
|---|---|
| Counts below the region | Each area with its climbs at any depth, no entry for an empty one, and none for a climb |
| Made up: a loop, and a climb in two areas of the same child | The query ends, and the climb counts once |
| `start` with the test data; with a second area in Kentucky; with two areas at the top; with an empty table; with a loop | The region; Kentucky; `None`; `None`; ends |
| The five answers | Equal to the files in `fixtures/api/` |
| An area that is not placed, with five climbs of which one has no name | Three names, in the order of its own page |
| An answer, a 404 and a 503 | All have `access-control-allow-origin: *` |

**App** (steps 3 to 5, Angular):

| Case | Expected |
|---|---|
| Each file of `fixtures/api/`, assigned to its type | Compiles |
| Each fixed text of the [API](phase-1c-read-api.md#the-json-format), each hazard and each safety rating | Has a label |
| Start: an ID; `null` with areas; an empty list | Opens the area; lists them; "No data yet" |
| 404; 500 and 503; no network and a timeout | The [texts](#loading-errors-and-going-back) |
| "Try again" after an error | A new request, and then the page |
| The same address twice; again after 5 minutes | One request; a second one |
| From an area to an area inside it | The new content, title and focus |
| Region | Placed areas with their counts, the section at the end, and the number of areas that were left out |
| Region without anything that is not placed | No such section |
| Climbs that all have an order, only some, none | The [lists](#the-area-page) and their headings |
| An area in the path with a hazard, and one in the list | The mark "Hazard" |
| Climb page, for each row of the tables for [length](#length) and [anchor](#anchor) | The text is there. "0 m" never is. |
| Lengths `30`, `50 ft` and `0` | "30 m", "50 ft", "Unknown" with the text |
| A climb with no length, bolts and anchor | "Unknown" three times, without the red icon |
| `climb.json` | The warnings in their [order](#the-climb-page), with "Pitch 2: Missing anchor", and the note about the grades |
| All records with `missing_since`, for a climb and an area | The warning with the latest time |
| A name `<script>alert(1)</script>` | Shown as text |
| An unknown style, kind of anchor and hazard | Shown with their own text |
| Back button: `canGoBack` true, and false | Goes back; minimizes |

**Browser** (`browse.spec.ts`, with the files as answers):

| Case | Expected |
|---|---|
| Start, region, "Long Wall", "Made-up Wall", "Long", by tapping | Each page has its heading, the path and the attribution |
| Back to a long list: `crag.json` with 60 copies of a climb, in a window of 400 × 800 pixels | The position before the tap is above 0, and is the same afterwards. One request for the address of the list. |
| No server, then "Try again" with a server | The message, then the page |
| Tab and Enter from the start to a climb | Works without a mouse, and the focus is on the heading |
| The `.wasm` file is blocked | The error in the footer, and the area is there |

### Verification Plan

Import the same saved answers as in [Phase 1c](phase-1c-read-api.md#verification-plan), if the database has other data. Counts and times come from temporary scripts, which are not committed.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI. The `.wasm` file is at most 1 KB larger than before step 1, because nothing new is exported. The build gives no warning about its size. |
| `test:db` | Passes |
| `test:e2e` on Chromium 119 | Passes |
| Start the app in the browser | Opens Red River Gorge, with 8 areas. Their counts add up to 3,168. |
| The section at the end of Red River Gorge | 15 areas and 12 climbs, and "21 more areas have no recorded climbs". The two "Left Side" have different first climbs. |
| Go through the whole API and count | 99 climbs with `grades_conflict`, 16 with `may_be_closed`, 208 with `has_other_grades`, none with `has_hazards` |
| "Long Wall" | 40 climbs from left to right, and 21 in the second list |
| "Jac Mac" | "May be closed", in the list and on its page, which also has the name "Jac Mac (closed)" |
| "Relay Race" | 5.11 in the list with `+`. Both grades and the note about them on its page. |
| A climb with a length | "Not confirmed", and the sentences about the unit and the pitch |
| The author opens "Long" from `fixtures/api/` in a browser window | The box at the top has, in this order: may be closed, long runout (8), anchor in poor condition, missing anchor of pitch 2, and R. The length and the anchor have the small red mark. The two look clearly different. |
| Time of the requests for `/v1/areas`, Red River Gorge and "Long Wall", 20 times each, with a debug build | At most 200 ms in the median. If it is missed, write it down and tell the author before going on. |
| On the phone, after `adb reverse`: from the start to a climb, back with the gesture of the system, then back on the first page | Each page opens. The list is at its old position. The app goes into the background. |
| On the phone, without the server | "Can't reach the server", and "Try again" works after the server has started |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on an area page and a climb page | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts can differ. The author explains every difference.

### Notes for later steps

File 42 adds these to the build plan:

| Step | Note |
|---|---|
| 9, grade system | `Route::list_grade` gives the grade to convert in lists. Lengths without a unit are shown in metres. |
| 11, region packs | Decide who applies the [rules](#the-rules-in-beta-core) offline: the server when it builds a pack, or the app with WASM. This is also the decision about records that cross into WASM. Decided in [Phase 2a](phase-2a-region-packs.md): the app with WASM, and the answers cross as JSON text. |
| 12, downloads | The answers kept for 5 minutes are no offline storage. Replace them. Decided in [Phase 2b](phase-2b-downloads.md#where-an-answer-comes-from): downloads are the offline storage, and the kept answers stay, because the back button needs them online. |
| 16, ticks | The app stores IDs from here on. If an ID leads to an answer with [another `id`](phase-1b-openbeta-import.md#how-ids-stay-the-same), store the new one. |
| 25, accounts | The released app needs the address of the server, over HTTPS. `Access-Control-Allow-Origin: *` is only right as long as no answer depends on a login. |
| 30, near me | The app starts at the climber's position if it is known, and otherwise at the start area (decided by the author on 2026-12-25) |
| Second region | Counting the climbs from the top goes through the whole tree with each start of the app. Measure it, and store the counts if it is too slow. |
| Web deployment | The web server must answer every unknown address with `index.html` |

## Open Questions

This does not block this phase.

*   **Closed areas:** no area in Red River Gorge has "closed" in its name, so only climbs are checked. Do areas need this too, or does [B7](../FEATURES.md#31-browse-and-discover) (access notes and closures) cover it?
