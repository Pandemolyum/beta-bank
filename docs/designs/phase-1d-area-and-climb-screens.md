# Phase 1d: Area and Climb Screens

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-25
*   **Last updated:** 2026-12-25

--------------------------------------------------------------------------------

## Overview

This design adds the first real screens to the app. A climber can walk from an area down to a single climb, and read what [OpenStreetMap](https://www.openstreetmap.org/copyright) (OSM) and [OpenBeta](https://openbeta.io/) say about it. It covers step 8 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path): the area hierarchy ([B1](../FEATURES.md#31-browse-and-discover)) and the climb page ([B3](../FEATURES.md#31-browse-and-discover)).

The screens work **online only**. They get their data from the [read API](phase-1c-read-api.md) of Phase 1c, on the development computer. Downloads follow in [step 12](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise).

To see them, start the database and the server as in [Phase 1c](phase-1c-read-api.md#overview), and then the app:

```sh
npm run server          # in one terminal
npm start               # in another one, for the browser
```

The phone reaches the same server through its USB cable, with one [more command](#how-the-app-reaches-the-server).

**Words in this document,** in addition to those of [Phase 1c](phase-1c-read-api.md#overview):

| Word | Meaning |
|---|---|
| Climb | A route or a boulder problem. In code and in the API it is a `route`. |
| Record | What one object of one source says about a climb or an area |
| Hazard tag | An OSM tag that warns of a danger, such as `climbing:hazard:long_runout=yes` |
| Safety rating | `PG`, `R` or `X` in OpenBeta. R and X mean that a fall can cause a serious injury or death. |
| List | The areas and climbs on the page of an area |

**Decided by the author on 2026-12-25:**

*   **Lists show one grade, that of OpenBeta,** with a mark if there are more. The climb page shows all grades with their sources.
*   **What is not placed has its own section** at the end. Areas in it without climbs are left out.
*   **"May be closed" is a warning,** in lists and on the climb page, if a name contains the word "closed".
*   **The app opens the first area that offers a choice.** Later, it should start from the climber's position, if it is known ([step 30](PLAN-OVERVIEW.md#phase-6-v1-public-release-with-ios)).
*   **The server applies the rules of `beta-core`** and sends the results. The app only displays them. No records cross into WebAssembly (WASM) in this phase.
*   **The app has its own small set of styles** (SCSS), and no component library.

## The Problem

### What the screens must handle

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-25 with a request for each of the 304 areas and 3,318 climbs of Red River Gorge.

| What | Count |
|---|---|
| Climbs with records from both sources | 963 |
| Climbs with more than one grade text | 208. All of them have a grade from OpenBeta. |
| Climbs whose grades don't overlap | 99, such as "Relay Race" with 5.10c and 5.11 |
| Climbs without a grade | 41 |
| Climbs with an unreadable grade | 5: `3rd` and `4th` |
| Climbs without a name | 20. Another 8 are called "Unknown" or "[Redacted]". |
| Climbs with the word "closed" in a name | 16. For 8 of them, only another name says so, such as "Jac Mac (closed)". |
| Climbs with a safety rating | 120: 75 PG, 33 R and 12 X |
| Climbs with a length | 1,422, all from OSM. **None states its unit,** and 42 say that the length covers the whole climb. |
| Climbs with bolts, pitches, an anchor | 706, 49 and 0 |
| Climbs with a first ascent, a description | 2,317 and 73. No description contains HTML. |
| Areas that are not placed | 36, of which 21 contain nothing. Two each are called "Left Side", "Left Wall" and "Right Side", and three have no name. |
| Climbs that are not placed | 12, of which 11 have no name and no grade |
| Placed areas that contain nothing | 12 |
| Longest list of climbs, longest name | 61 climbs, 48 characters |

### Hazards are not read yet

OSM has 14 hazard tags, and `beta-core` reads only the two about anchors. Worldwide, 212 climbing objects have at least one, and **45 of these are crags or areas** and not climbs ([Overpass](https://overpass-api.de/), 2026-12-25). All values are `yes` or `no`. The [OSM wiki](https://wiki.openstreetmap.org/wiki/Climbing) also allows a number of metres for `long_runout` and `first_bolt_high`.

Red River Gorge has none today. But the next import can bring one, and a climber must not miss it.

### What can go wrong

*   **A screen looks more certain than its data.** "30" without a unit can be feet, and can be one pitch of several. A climber chooses a rope with it.
*   **An empty field looks like good news.** "No anchor recorded" and "there is no anchor" are different messages, and so are "no hazard recorded" and "no hazard".
*   **Text from the sources is shown as HTML.** Anyone can edit both sources.
*   **The app and the server disagree about the format.** The app then shows `undefined`, or nothing.
*   **The credit is missing.** The data is under the ODbL, which [requires attribution](../FEATURES.md#23-data-strategy).

## Goals

1.  **Every climb with a tree link can be reached** by tapping from the start page. For an area that is not placed and has no climbs, the page says how many were left out.
2.  **The climb page shows every value that the API sends,** with its source. If the grades don't overlap, it says so.
3.  **Every known length and anchor is marked as unconfirmed,** by the [trust rule](../FEATURES.md#5-core-data-model-sketch). An unknown length, anchor or number of bolts is shown as unknown.
4.  **Every hazard tag of OSM is shown** on the page of its climb or area, also if `beta-core` does not know its name.
5.  **Every page with data shows the attribution and the license,** and each record links to its source.
6.  **A page that can't be loaded says why, and offers to try again.** There is never a blank screen.
7.  **The screens work on Chromium 119,** the minimum version of the Android WebView, and on the phone.
8.  **The screens meet [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/)** in contrast, keyboard use and headings. Touch targets are at least 44 pixels high.

## Non-Goals

*   **Working without a network** (steps 11 and 12). Without the server, the app says so.
*   **Choosing a grade system or feet** ([S1](../FEATURES.md#36-settings-and-accessibility), step 9). Grades and lengths are shown as the source wrote them.
*   **Photos and topos** (step 10), **a map** (step 13), **search and filters** (step 14).
*   **Confirming lengths and anchors** ([open question 7](../FEATURES.md#6-open-questions)). Until then, every known value is unconfirmed.
*   **Dark mode and crag mode** (step 28). The colors are variables, so that these can be added.
*   **A server that others can reach** (step 25), and a deployed web app.
*   **Warnings for suspicious values,** such as a length of over 50 m without a unit. 4 climbs have one. The basic warning stands next to each of them.
*   **Translations** (step 36). The texts are English and stay in the templates.

## Technical Plan (Architecture)

```text
   Phone or browser                          Development computer

+------------------------+
| pages: start, area,    |
| climb, about           |     display only
+------------------------+
            |
            v
+------------------------+   HTTP, JSON   +------------------------+
| core/server.ts         | -------------> | beta-server            |
+------------------------+                | adds the results to    |
| keeps recent answers   |                | its answers            |
+------------------------+                +------------------------+
                                                      |
                                                      v
                                          +------------------------+
                                          | beta-core              |
                                          | list grade, conflict,  |
                                          | closed, hazards        |
                                          +------------------------+
```

### The pages

| Address | Page |
|---|---|
| `/` | Asks the server for the [start area](#the-start-area) and opens it, in place of itself |
| `/areas/{id}` | One area |
| `/climbs/{id}` | One climb |
| `/about` | Version, commit, and the licenses of the data. The version moves here from the start page. |
| Anything else | "Page not found", with a link to the start |

All pages share a header with the name of the app, which leads to the start, and a link to `/about`. If the `beta-core` package can't be loaded, a message appears above the page. The pages still work, because none of them needs the package yet.

**If the ID in the address is another name,** the app replaces the address with the `id` of the answer. The back button is not affected.

### The area page

From top to bottom:

1.  **The path** from the top: `USA › Kentucky › Red River Gorge`. Each part is a link. If there are several paths, each has its own line.
2.  **The name** as the heading, and other names below it.
3.  **Hazards,** if there are any.
4.  **Areas.** Each has its name and the number of climbs in it. An area with none says "No climbs yet".
5.  **Climbs,** in the order of the API. If the first one has an order along the wall, a line above the list says "From left to right".
6.  **Not sorted into an area yet:** areas and climbs with `is_placed: false`. An area here also has the names of its first three climbs, because the [names repeat](#what-the-screens-must-handle). Areas without climbs are left out, and a line counts them: "21 more areas have no climbs yet".
7.  **Description, position, sources and attribution.**

**One climb in a list:** its name, one grade, the safety rating, and its styles. Then come the marks, each as an icon with a text for screen readers:

| Mark | When |
|---|---|
| `+` after the grade | There are other grade texts |
| "May be closed" | A name says "closed" |
| "Hazard" | OSM has a hazard tag for the climb |

### The climb page

1.  **The path and the name,** as on the area page.
2.  **Warnings,** in this order: gone from all sources, may be closed, hazards, safety rating R or X.
3.  **Grades.** Each text once, with its sources: "5.10b, OpenStreetMap and OpenBeta". If they don't overlap: "The sources disagree about the grade. It is also possible that they describe different climbs."
4.  **Facts:** the values of all records, each with its source.
5.  **Pitches,** if the source describes them one by one. If one may be missing, the page says so.
6.  **Sources:** for each record a link to its page, the license, and the time of the last sync.
7.  **Attribution.**

**The facts, and what is shown if nothing is recorded:**

| Fact | Shown | Nothing recorded |
|---|---|---|
| Type | Sport, trad, … | Left out |
| Length | [See below](#length-and-anchor) | "Unknown" |
| Bolts | The number, "Yes, number not stated", or the text of the source. `0` is "None". | "Unknown" |
| Anchor | [See below](#length-and-anchor) | "Unknown" |
| Number of pitches | The number, or the text of the source | Left out |
| Safety rating | `PG`, `R` or `X`, with a short explanation | Left out |
| First ascent, description | The text | Left out |
| Position | The coordinates and what they describe. For `its_area`: "Position of the crag, not of the climb". | Left out |

"Unknown" is shown where a climber could take a missing value for good news. If OSM has no hazard tag, the page says nothing about hazards. It never says "no hazards".

### Length and anchor

Both have a red danger icon and the text **"Not confirmed"**, as the [trust rule](../FEATURES.md#5-core-data-model-sketch) requires. Below it, the page says what is not known:

| The API says | The page adds |
|---|---|
| `unit_stated: false` | "The source gives no unit. Metres are assumed." |
| `covers: not_stated` | "It may be the length of one pitch, and not of the whole climb." |
| `metres: null` | "Unknown", with the text of the source. A length of 0 is one of these, and the page never shows "0 m". |
| `longest_pitch` | "Longest pitch: 30 m", also not confirmed |
| Anchor `missing` | "The source says that there is no anchor", as a warning |
| Anchor `unstable: true` | "The source says that the anchor is in poor condition", as a warning |
| Anchor with only tags | The tags, as text |

The page never calls a length the length of the rope, and never says that lowering off is safe ([why](../research/confirming-lengths-and-anchors.md#lengths-that-nobody-can-interpret)).

### The rules in `beta-core`

| Rule | What it says |
|---|---|
| Grade for lists | The first grade of the first record from OpenBeta that has one. Otherwise the first grade of any record. |
| Grades in conflict | Two records have grades that can be compared, and no grade of the one overlaps a grade of the other. Grades can be compared if both are readable, and both or neither are for boulders. |
| May be closed | A main or other name contains "closed" as a whole word, without regard to case. "Close Encounters" does not. |
| Hazards | Every tag `climbing:hazard:<kind>`, unless its value is `no`. The two about anchors [stay with the anchor](phase-0b-data-types-grades-topo.md#fields). They are read for climbs, pitches, tops and areas. |
| Start area | [See below](#the-start-area) |

**A hazard whose kind is unknown** is shown with its own name, such as "falling ice" for `climbing:hazard:falling_ice`. A value other than `yes` is shown too.

### The start area

The server goes down from the top as long as an area contains exactly one area and no climb. Today this gives Red River Gorge. With a second region in Kentucky, it gives Kentucky. If there are several areas at the top, there is no start area, and the start page lists them. If the database has no tree, the page says that there is no data yet.

### How the app reaches the server

**The app calls `http://127.0.0.1:3000` everywhere.** On the phone, this address leads to the development computer after one command:

```sh
adb reverse tcp:3000 tcp:3000
```

**The server allows every web page to read its answers,** with the header [`Access-Control-Allow-Origin: *`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS). The data is public, the server can only read, and there are no logins. So neither the browser nor the phone needs a proxy. Errors have the header too. Otherwise the app could not tell "not found" from "no server".

The address is in one place, `SERVER_URL`. A released app needs another address, and [step 25](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp) decides how it gets it.

### Loading, errors and going back

*   **While loading,** the page shows "Loading…" below the header.
*   **404:** "This climb does not exist" or "This area does not exist", with a link to the start.
*   **Anything else,** such as no answer for 10 s: "Can't reach the server", with the button "Try again".
*   **Recent answers stay in memory** (at most 50, until the app is closed). So the back button shows a list at once, at the position where the climber left it. "Try again" asks the server again, because only good answers are kept.
*   **The back button of Android** goes back one page, and on the first page it puts the app into the background. Capacitor does not do this by itself, so the app needs the official plugin [`@capacitor/app`](https://capacitorjs.com/docs/apis/app).

### One format for the app and the server

The server tests compare whole answers. These expected answers move into files in `fixtures/api/`. The Angular tests and the browser tests use **the same files**:

*   If the server changes its format, its test fails until the file is changed.
*   If a file changes, the TypeScript compiler reports each field that is missing or has another type.

The TypeScript types use `string` for all fixed texts, such as the kind of an anchor. The compiler can then compare them with a JSON file, and each `@switch` in a template needs a case for unknown texts. That is needed anyway, because the server can be newer than the app.

### What we have already tried

On 2026-12-25:

| What | Result |
|---|---|
| The rule for conflicts, on the real data | 99 climbs, as in the [earlier count](PLAN-OVERVIEW.md#phase-6-v1-public-release-with-ios) |
| The rule for "closed" | Exactly the 16 climbs, and not "Close Encounters with a Wench" |
| Counting the climbs below each area, in one query | 3,318 below Red River Gorge. 57 ms for the first query, 16 ms for a second one from USA. |
| The app of today on **Chromium 119**, from [Playwright 1.39](https://github.com/microsoft/playwright/releases/tag/v1.39.0) | Loads the WASM package and shows its version. The Playwright version of the project can drive this browser. |
| A request from the app on the phone (WebView 159) to the server, through `adb reverse` | Arrives, also from `https://localhost` to `http`. Only the header of [the section above](#how-the-app-reaches-the-server) was missing. |
| The edges of the screen on the phone | The page does not lie below the status bar. Capacitor takes care of this. |
| The back button in Capacitor's source | No code for it. That is why the plugin is needed. |

**Not tried:** the plugin, the return to the old position in a list, and the import of files from `fixtures/` in Angular tests.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust, without a database | Each rule, with real grades and names, and real OSM objects with hazard tags |
| Rust, with a database | Whole answers against `fixtures/api/`, the counts and the start area |
| Angular | Each page with these files, and each variant of a value |
| Browser (Playwright) | Walking from the start to a climb and back, with these files as answers. Runs in CI, and by hand on Chromium 119. |
| Phone | By hand |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A climber trusts a wrong length or anchor | Not detected | The red icon, the text "Not confirmed", and what is not known about the value |
| Everything is red, and people learn to ignore it | Not detected | [Known since the trust rule](../research/confirming-lengths-and-anchors.md#accepted-and-open-risks). Only lengths and anchors are red. All other warnings look different. |
| The list shows the easier of two grades | The mark `+` | Decided by the author. The climb page shows all grades. |
| "Closed" is written in another way, such as "access banned" in a description | Not detected | Accepted. The warning says "may be", and a page without it says nothing. |
| A hazard of a crag is not seen, because someone opens a climb by its address | Not detected | Accepted. On the way down through the app, the crag comes first. |
| Red River Gorge has no hazard tag and no anchor, so nobody sees these parts of the screens in real data | The tests | `fixtures/api/` has made-up examples, and the author looks at them once in the browser ([Verification Plan](#verification-plan)) |
| Chromium 119 on a computer is not the same as a WebView | Not detected | Same engine and version. A device with such an old WebView is rare, because the Play Store updates it. |
| The page of a region is slow, because it also loads the first climbs of each area that is not placed | Measured in [work step 5](#order-of-work) | The goal is that of Phase 1c, 200 ms. The names are only loaded for areas that are not placed. |
| The count of climbs gets slow with many regions | Not detected yet | Noted for the [second region](#notes-for-later-steps) |

## Alternatives Considered

### Alternative A: The app runs the rules with WASM

*   **Pros**: Closer to offline use, where there is no server.
*   **Cons**: Whole records must cross into WASM. In an [earlier test](../research/import-storage-and-sync-notes.md#types-across-the-wasm-boundary) this made the package grow from 27 KB to 90 KB or more.
*   **Reason for Rejection**: Decided by the author. The rules are in `beta-core` in any case. Step 11 decides what a region pack contains, and then also who runs them.

### Alternative B: Angular Material or Ionic

*   **Pros**: Finished and accessible components. Ionic also has page transitions.
*   **Cons**: A larger app. Ionic adds its own routing on top of that of Angular.
*   **Reason for Rejection**: Decided by the author. These pages need links, lists and text, and HTML has all of them.

### Alternative C: The list shows the harder grade

*   **Pros**: Nobody starts a climb that is harder than the list says.
*   **Cons**: The list mixes the sources, and grades of different kinds can't be compared.
*   **Reason for Rejection**: Decided by the author. OpenBeta has a grade for all 208 climbs in question.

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
*   **Reason for Rejection**: Three answers don't need it. The shared files find the same mistakes.

## Detailed Implementation Plan

### Order of work

1.  **Rules in `beta-core`** (files 1 to 7). `check:rust`, `coverage:rust`, `wasm` and `test:wasm` pass.
2.  **The server sends the results** (files 8 to 14). `check:rust` and `test:db` pass.
3.  **The frame of the app** (files 15 to 27): styles, header, address of the server, start page, about page, errors. `lint`, `test`, `build` and `test:e2e` pass.
4.  **The area and climb pages** (files 28 to 36). The same checks pass, and also `test:e2e` on Chromium 119.
5.  **Phone and documentation** (files 37 to 45): the back button, the [Verification Plan](#verification-plan), and the measurements.

Commit after each step. All commands run from `app/`. `Cargo.lock` does not change. `package-lock.json` changes in step 5.

### Target Files to Create/Modify

#### Step 1: Rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/route.rs` | Modify | [`Hazard`, the new fields, and the rules for grades and names](#rules-for-climbs), with unit tests |
| 2 | `crates/beta-core/src/area.rs` | Modify | `AreaRecord.hazards` |
| 3 | `crates/beta-core/src/grade.rs` | Modify | [`Grade::overlaps`](#rules-for-climbs), with unit tests |
| 4 | `crates/beta-core/src/osm.rs` | Modify | [Reads the hazard tags](#hazard-tags) |
| 5 | `crates/beta-core/tests/real_records.rs` | Modify | The [cases for hazards](#test-cases) |
| 6 | `fixtures/osm/hazards.json`, `fixtures/README.md` | Create, modify | Four [real objects](#test-data) with hazard tags |
| 7 | `crates/beta-core/src/openbeta.rs` | Modify | Only if a constructor names every field |

#### Step 2: The server sends the results

| # | File | Action | What |
|---|---|---|---|
| 8 | `crates/beta-db/src/tree.rs` | Modify | [`climb_counts`, `climbs_in` and `start`](#reading-the-tree) |
| 9 | `crates/beta-server/src/json.rs` | Modify | [The new fields](#changes-to-the-json-format) |
| 10 | `crates/beta-server/src/lib.rs` | Modify | `GET /v1/start`, the new fields of areas in lists, and the [header](#the-server) |
| 11 | `crates/beta-ingest/tests/load.rs` | Modify | The [cases for counts and the start area](#test-cases) |
| 12 | `crates/beta-server/tests/api.rs` | Modify | Compares with the files in `fixtures/api/`. The cases for the header and the start area. |
| 13 | `fixtures/api/start.json`, `region.json`, `crag.json`, `climb.json` | Create | [Whole answers](#test-data) |
| 14 | `fixtures/README.md` | Modify | Describes `fixtures/api/` |

#### Step 3: The frame of the app

| # | File | Action | What |
|---|---|---|---|
| 15 | `app/src/styles.scss` | Modify | [Colors, sizes and basic elements](#styles) |
| 16 | `app/src/index.html` | Modify | `theme-color`. The text "Loading…" stays. |
| 17 | `app/src/app/core/api-types.ts` | Create | [The types of the answers](#the-types) |
| 18 | `app/src/app/core/server.ts`, `server.spec.ts` | Create | [`SERVER_URL`, the requests and the kept answers](#requests) |
| 19 | `app/src/app/app.config.ts` | Modify | `provideHttpClient`, the router options, and the interceptor |
| 20 | `app/src/app/app.routes.ts` | Modify | [The addresses](#the-pages). Each page is loaded when it is first opened. |
| 21 | `app/src/app/app.ts`, `app.html`, `app.scss`, `app.spec.ts` | Modify | Header, message about `beta-core`, and the place for the page |
| 22 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Create | Loading, not found, and "Try again" |
| 23 | `app/src/app/shared/attribution.ts`, `attribution.spec.ts` | Create | The attribution and the license of an answer |
| 24 | `app/src/app/pages/start.ts`, `start.spec.ts` | Create | [Opens the start area](#the-start-area) |
| 25 | `app/src/app/pages/about.ts`, `about.spec.ts`, `not-found.ts` | Create | Version, commit and licenses. "Page not found". |
| 26 | `app/e2e/wasm-loads.spec.ts` | Modify | The version is on `/about`. The tests get there by a tap, because the test server only knows `/`. |
| 27 | `app/tsconfig.spec.json` | Modify | `resolveJsonModule` |

#### Step 4: The area and climb pages

| # | File | Action | What |
|---|---|---|---|
| 28 | `app/src/app/shared/path-nav.ts`, `path-nav.spec.ts` | Create | The paths from the top |
| 29 | `app/src/app/shared/hazards.ts`, `hazards.spec.ts` | Create | Hazards as a warning, for climbs, pitches and areas |
| 30 | `app/src/app/shared/sources.ts`, `sources.spec.ts` | Create | Link, license and time for each record |
| 31 | `app/src/app/shared/icon.ts` | Create | [The icons](#styles) |
| 32 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Create | [English texts](#labels) for the fixed texts of the API |
| 33 | `app/src/app/pages/area.ts`, `area.html`, `area.scss`, `area.spec.ts` | Create | [The area page](#the-area-page) |
| 34 | `app/src/app/pages/climb.ts`, `climb.html`, `climb.scss`, `climb.spec.ts` | Create | [The climb page](#the-climb-page) |
| 35 | `app/e2e/browse.spec.ts` | Create | The [walk in the browser](#test-cases) |
| 36 | `app/playwright.config.ts` | Modify | [`E2E_CHROMIUM`](#the-old-browser) |

#### Step 5: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 37 | `app/package.json`, `package-lock.json` | Modify | `@capacitor/app`, with the major version of the other Capacitor packages |
| 38 | `app/src/app/core/back-button.ts`, `back-button.spec.ts`, `app.config.ts` | Create, modify | [The back button](#the-back-button) |
| 39 | `app/android/app/capacitor.build.gradle`, `app/android/capacitor.settings.gradle` | Modify | Written by `cap sync` |
| 40 | `README.md` | Modify | The app needs the server. `adb reverse`. The check on Chromium 119. The manual Android check now walks to a climb. |
| 41 | `CLAUDE.md` | Modify | The status: the app shows areas and climbs, online only |
| 42 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | §5: the [rules](#the-rules-in-beta-core), `hazards` in the records, and the decisions of this design. §3: B1 and B3 work online. B6: the app starts at the climber's position. |
| 43 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | A link to this design. The note about the old WebView is done. The [notes for later steps](#notes-for-later-steps). |
| 44 | `phase-0a`, `0b`, `1a`, `1b` and `1c` in `docs/designs/`, `docs/research/import-storage-and-sync-notes.md` and `docs/research/osm-openbeta-data-coverage.md` | Modify | The open questions for step 8 are answered here. The measured times. The hazard tags worldwide. |
| 45 | `.claude/rules/rust-core.md`, `.claude/rules/angular.md` | Modify | Records don't cross into WASM yet, and step 11 decides about it. Requests go only through `core/server.ts`. Every `@switch` over a text of the API has a default case. |

### Component details

#### Rules for climbs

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
    pub fn grades_conflict(&self) -> bool
    pub fn may_be_closed(&self) -> bool
    /// For lists: the safety rating of the first record that has one.
    pub fn safety(&self) -> Option<&str>
    /// A record or a pitch has a hazard, or its anchor is missing or unstable.
    pub fn has_hazards(&self) -> bool
}
```

*   `RouteRecord`, `Pitch` and `AreaRecord` get `hazards: Vec<Hazard>`.
*   `overlaps` compares the rows of the table, both ends included. Two systems share a table if `is_boulder` is the same for both.
*   `grades_conflict` looks at each pair of records. A pair is in conflict if at least one pair of its grades can be compared, and none of them overlaps. Grades inside one record are never compared with each other.
*   A **word** in `say_closed` is a run of letters. So "(closed)" and "Closed Project" count, and "enclosed" does not. No regex library is needed.

#### Hazard tags

*   One function reads them from the tags. `read_route`, `read_top`, `pitches` and the areas in `read` call it.
*   It takes each tag that starts with `climbing:hazard:`, except `missing_anchor`, `unstable_anchor`, and any with the value `no`. The order is that of the tags, which is alphabetical.
*   **On areas,** nothing reads an anchor. There, `missing_anchor` and `unstable_anchor` are hazards like the others.
*   **An anchor tag with another value than `yes` or `no`** changes neither `kind` nor `unstable`. It stays in the tags of the anchor, which the page shows.

#### Reading the tree

```rust
/// How many climbs are in each child of `parent`, at any depth.
pub async fn climb_counts(db, parent: Option<Uuid>) -> Result<BTreeMap<Uuid, i64>, Error>

/// The climbs directly in these areas: area and climb.
pub async fn climbs_in(db, areas: &[Uuid]) -> Result<Vec<(Uuid, Uuid)>, Error>

/// The first area from the top that contains more than one area, or a climb.
pub async fn start(db) -> Result<Option<Uuid>, Error>
```

```sql
WITH RECURSIVE below (top, id) AS (
    SELECT child, child FROM tree_link WHERE parent = $1
    UNION
    SELECT b.top, t.child FROM below b JOIN tree_link t ON t.parent = b.id
)
SELECT b.top, count(*) FROM below b JOIN climbing_id c ON c.id = b.id
WHERE c.what = 'route' GROUP BY b.top
```

*   `UNION` without `ALL` ends a loop, and counts a climb in two areas once. As in `children`, there is a second text for `parent IS NULL`. A child without climbs has no row, and counts as 0.
*   `start` calls `children` again and again. It ends if there is not exactly one child, or if the child is a climb. An area that was already visited also ends it.

    | Children at a level | Result |
    |---|---|
    | None at the top, or several at the top | `None` |
    | One area | Go on with this area |
    | Anything else | The area whose children these are |

#### The server

*   **`GET /v1/start`** answers `{"license": …, "attribution": …, "start": {"id": "<uuid>"}}`, or `"id": null`.
*   **Areas in lists:** the handlers `top_areas` and `area` call `climb_counts` once. `area` then calls `climbs_in` for the areas that are not placed, loads these climbs with one call of `load::routes`, sorts them with `list_key`, and takes the first three names. Climbs without a name are skipped.
*   **The header** is added by a layer around the whole router (`axum::middleware::map_response`), so that errors have it too. No new crate is needed. A `GET` without special headers has no [preflight request](https://developer.mozilla.org/en-US/docs/Glossary/Preflight_request), so `OPTIONS` still gives 405.

#### Changes to the JSON format

Only what changes. Everything else is as in [Phase 1c](phase-1c-read-api.md#the-json-format). The path stays `/v1`, because the app was not using it yet.

| Where | Field | Format |
|---|---|---|
| Area in a list | `climb_count` | A number |
| | `first_climbs` | Up to three names. Always empty if the area is placed. |
| | `has_hazards` | `true` or `false`, for the area itself |
| Climb in a list | `grade` | As a grade of a record, or `null`. **Replaces `grades`.** |
| | `has_other_grades` | `true` if there is more than one text or system |
| | `safety` | Text or `null` |
| | `may_be_closed`, `has_hazards` | `true` or `false` |
| Climb | `grades` | The list with `sources` that lists had until now |
| | `grades_conflict`, `may_be_closed` | `true` or `false` |
| Record of a climb | `hazards` | A list of `kind` and `text` |
| | `says_closed` | `true` or `false`, for the names of this record |
| Record of an area, pitch | `hazards` | A list of `kind` and `text` |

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

*   The service `Server` has three functions, `start()`, `area(id)` and `climb(id)`. Each takes a signal and returns an [`httpResource`](https://angular.dev/guide/http/http-resource), which is stable since Angular 22. `timeout` is 10 s.
*   `id` goes through `encodeURIComponent`, because it comes from the address.
*   **Kept answers:** an interceptor stores each successful answer by its URL, and returns it for the next request. The 51st answer removes the oldest one. `reload()` of a failed page asks the server, because errors are not stored.
*   **Position in a list:** `withInMemoryScrolling({ scrollPositionRestoration: 'enabled' })`. It only works if the list is there at once, which the kept answers should give. **If it does not work,** the page scrolls by itself after it has rendered, with the position from the router's [`Scroll`](https://angular.dev/api/router/Scroll) event.
*   `withComponentInputBinding()` gives `id` to the pages as an input.

#### The pages in Angular

*   Every page has exactly one `h1`, and sections with `h2`. After a navigation, the focus moves to the `h1`, so that a screen reader reads it. The title of the document is the name, then "Beta Bank".
*   Lists are `ul` with `a routerLink`. The whole row is the link.
*   All text comes in with `{{ }}`. `innerHTML` is not used anywhere.
*   Links to sources open outside the app: `target="_blank"` and `rel="noopener"`. In Capacitor, this opens the browser.
*   A page checks `error()` first, then `hasValue()`, because `value()` throws after an error.
*   A climb or area without a name is called "Unnamed climb" or "Unnamed area", in italics. The names "Unknown" and "[Redacted]" are shown as they are, because that is what the source says.

#### Labels

`labels.ts` turns fixed texts into English: styles, kinds of anchors and areas, hazards, and sources. An unknown text is shown as it is, with spaces in place of underscores.

| Hazard | Label |
|---|---|
| `animal_nest` | Animal nest: birds, bees or other animals |
| `bad_protection` | Bad protection: old or unreliable gear |
| `death_fall_zone` | A fall here can be fatal |
| `dirty_rock` | Dirty rock |
| `first_bolt_high` | High first bolt |
| `highball` | Highball: a tall boulder |
| `long_runout` | Long runout: large distance between protection |
| `loose_rock` | Loose rock |
| `missing_anchor`, `unstable_anchor` (areas only) | Missing anchor, unstable anchor |
| `rockfall_zone` | Rockfall zone |
| `slippery_rock` | Slippery rock |
| `vegetation` | Vegetation on the route |
| `wet` | Often wet |

If the value is a number, it follows as metres: "Long runout: large distance between protection (8 m)". Any other value than `yes` follows as it is. `R` is "Serious injury is possible in a fall", and `X` is "A fall can be fatal".

#### Styles

*   **Variables on `:root`** for colors, sizes and distances: text, muted text, background, surface, border, link, danger, warning. Components never name a color.
*   **Danger is only for unconfirmed values, missing anchors and hazards.** "May be closed" and "The sources disagree" use warning.
*   Color is never the only sign: every icon has a text next to it or for screen readers.
*   Fonts are those of the system. Nothing is loaded from the internet.
*   One column, at most 40 rem wide, for the phone and the browser.
*   **Icons** are a few SVG shapes inside `icon.ts`, drawn for this project: danger, warning, closed, next. So there is no license to track.

#### The back button

`back-button.ts` runs once at the start, only if `Capacitor.isNativePlatform()`. On the event [`backButton`](https://capacitorjs.com/docs/apis/app#addlistenerbackbutton-) it calls `Location.back()` if `canGoBack` is true, and `App.minimizeApp()` otherwise. The start page replaces itself, so the first area is also the first page.

#### The old browser

If `E2E_CHROMIUM` is set, `playwright.config.ts` uses this program in place of its own Chromium. The check is made by hand, before a release and after an update of Angular:

```sh
E2E_CHROMIUM=<folder>/chrome-linux/chrome npm run test:e2e
```

`README.md` says where to get version 119: `https://playwright.azureedge.net/builds/chromium/1084/chromium-linux.zip`, 163 MB. Unpack it with `unzip`. The installer of Playwright 1.39 stopped while unpacking it, with Node 26. CI does not run this check, because the file is large and the result rarely changes.

### Test data

**`fixtures/osm/hazards.json`** has real objects from OSM, prepared as the [README](../../fixtures/README.md#osm) says:

| Object | Why |
|---|---|
| `node/11580044121`, "Vlny" | A climb with `long_runout=yes` |
| `way/694147020` | A crag with 13 hazard tags that all say `no` |
| `relation/21355220` | A crag with three hazards |
| `relation/17641260` | A crag with `missing_anchor=yes` |

**`fixtures/api/`** has whole answers of the server to the made-up data of its tests, under the MIT license of the code. The test replaces every ID by a fixed one: `00000000-0000-0000-0000-` and a number, in the order of the main objects. The test adds tags to the made-up data so that the files contain these cases:

| File | Contains |
|---|---|
| `start.json` | The ID of the region |
| `region.json` | Placed areas, an area that is not placed with one climb, and one without climbs |
| `crag.json` | Climbs with one grade, with two, with none, with a safety rating, with "closed" in another name, and with a hazard |
| `climb.json` | Two records, grades in conflict, a length without a unit, bolts, an anchor in poor condition, a hazard, a safety rating, "closed" in one name, and two pitches |

If no single climb can have all of this with the existing made-up data, the test adds a new climb. It does not change `import.json` or `openbeta.json`, because other tests count their objects.

### Test cases

**Rules** (step 1, in `beta-core`):

| Case | Expected |
|---|---|
| `overlaps`: 5.9 and 5.9+; 5.10c and 5.11; 5.12a and French 7a+; V1 and 5.9; `3rd` and 5.2 | True; false; true; `None`; `None` |
| "Infectious": OSM has UIAA 9- and 5.12b, OpenBeta has 5.12b | No conflict, and the list has 5.12b |
| OSM 5.10c, OpenBeta 5.11 | Conflict, and the list has 5.11 |
| Only OSM has a grade; nobody has one | That grade; `None` |
| Names "Jac Mac (closed)", "Finger Lickin' Good (CLOSED)", "Closed Project" | May be closed, also if it is only another name |
| "Close Encounters with a Wench", "Enclosed" | Not closed |
| The four objects of `hazards.json` | "Vlny" has one hazard, the crags have none, three, and `missing_anchor` with the others |
| Made up: `climbing:hazard:falling_ice=yes`, `climbing:hazard:long_runout=8` | Both are hazards, with their texts |
| Made up: a hazard on a pitch, and on a top | On the pitch, and in the record of the top. `has_hazards` is true. |
| Made up: `unstable_anchor=yes` on a climb | Not in `hazards`, `unstable` is true, and `has_hazards` is true |

**Tree and server** (step 2, with a database):

| Case | Expected |
|---|---|
| Counts below the region | Each area with its climbs at any depth, and no row for an empty one |
| Made up: a loop, and a climb in two areas of the same child | The query ends, and the climb counts once |
| `start` with the test data; with a second area in Kentucky; with two areas at the top; with an empty table | The region; Kentucky; `None`; `None` |
| The four answers | Equal to the files in `fixtures/api/` |
| An area that is not placed, with four climbs of which one has no name | Three names, in the order of its own page |
| An answer, a 404 and a 503 | All have `access-control-allow-origin: *` |

**App** (steps 3 to 5, Angular):

| Case | Expected |
|---|---|
| Each file of `fixtures/api/`, assigned to its type | Compiles |
| Start: an ID; `null` with areas; `null` without areas | Opens the area; lists them; "No data yet" |
| 404; 503; no network; an answer after an error and "Try again" | The [texts](#loading-errors-and-going-back); then the page |
| The same address twice | One request |
| An ID that is another name | The address changes, and no page is added to the history |
| Region | Placed areas with their counts, the section at the end, and the number of areas that were left out |
| Region without anything that is not placed | No such section |
| Climb page, for each row of [the table for lengths and anchors](#length-and-anchor) | The text is there. "0 m" never is. |
| A climb with no length, bolts and anchor | "Unknown" three times |
| All records with `missing_since`; one without | The warning with the earliest time; no warning |
| A name `<script>alert(1)</script>` | Shown as text |
| An unknown style, kind of anchor and hazard | Shown with their own text |
| Back button: `canGoBack` true, and false | Goes back; minimizes |

**Browser** (`browse.spec.ts`, with the files as answers):

| Case | Expected |
|---|---|
| Start, region, crag, climb, by tapping | Each page has its heading, the path and the attribution |
| Back from the climb to a long list | The list is at the old position, with one request in total |
| No server, then "Try again" with a server | The message, then the page |
| Tab and Enter from the start to a climb | Works without a mouse, and the focus is on the heading |
| The `.wasm` file is blocked | The message above the page, and the area is there |

### Verification Plan

Import the same saved answers as in [Phase 1c](phase-1c-read-api.md#verification-plan), if the database has other data.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI. The `.wasm` file is at most 1 KB larger, because nothing new is exported. The build gives no warning about its size. |
| `test:db` | Passes |
| `test:e2e` on Chromium 119 | Passes |
| Start the app in the browser | Opens Red River Gorge, with 8 areas. Their counts add up to 3,168. |
| The section at the end of Red River Gorge | 15 areas and 12 climbs, and "21 more areas have no climbs yet". The two "Left Side" have different first climbs. |
| Go through the whole API with a script and count | 99 climbs with `grades_conflict`, 16 with `may_be_closed`, 208 with `has_other_grades`, none with `has_hazards` |
| "Jac Mac" | "May be closed", in the list and on its page, with OpenBeta as the source |
| "Relay Race" | 5.11 in the list with `+`. Both grades and the note about the conflict on its page. |
| A climb with a length | "Not confirmed", and the sentences about the unit and the pitch |
| The files of `fixtures/api/` as answers in a browser window | The author looks at the page with a hazard and an unstable anchor |
| Time of the requests for Red River Gorge and for the area with 61 climbs, 20 times each, with a debug build | At most 200 ms in the median. If it is missed, write it down and tell the author before going on. |
| On the phone, after `adb reverse`: from the start to a climb, back with the gesture of the system, then back on the first page | Each page opens. The list is at its old position. The app goes into the background. |
| On the phone, without the server | "Can't reach the server", and "Try again" works after the server has started |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on an area page and a climb page | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts can differ. The author explains every difference.

### Notes for later steps

File 43 adds these to the build plan:

| Step | Note |
|---|---|
| 9, grade system | `Route::list_grade` gives the grade to convert in lists. Lengths are shown in metres, as the source wrote them. |
| 11, region packs | Decide who applies the [rules](#the-rules-in-beta-core) offline: the server when it builds a pack, or the app with WASM. This is also the decision about records that cross into WASM. |
| 12, downloads | The kept answers in memory are no offline storage. Replace them. |
| 25, accounts | The released app needs the address of the server, over HTTPS. `Access-Control-Allow-Origin: *` is only right as long as no answer depends on a login. |
| 30, near me | The app starts at the climber's position if it is known, and otherwise at the start area |
| Second region | Counting the climbs from the top goes through the whole tree with each request. Measure it, and store the counts if it is too slow. |
| Web deployment | The web server must answer every unknown address with `index.html` |

## Open Questions

None of these block this phase.

*   **Closed areas:** no area in Red River Gorge has "closed" in its name, so only climbs are checked. Do areas need this too, or does [B7](../FEATURES.md#31-browse-and-discover) (access notes and closures) cover it?
*   **Hazards of a crag on the pages of its climbs:** should a climb also show them? Today only the page of the crag does.
