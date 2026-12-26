# Phase 1e: Preferred Grade System and Units

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-26
*   **Last updated:** 2026-12-26

--------------------------------------------------------------------------------

## Overview

This design lets a climber choose the grade systems and the unit of length that the app shows. Someone who thinks in French grades then sees `≈ 5b – 5c` in the list instead of `5.9`. It covers step 9 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path): the setting [S1](../FEATURES.md#36-settings-and-accessibility), and the first use of grade conversion ([B5](../FEATURES.md#31-browse-and-discover)) on a screen.

The app gets a settings page. It keeps the choice on the phone and converts the values itself, with the rules of `beta-core`. The app already loads this library at the start as WebAssembly (WASM), but until now it only shows its version in the footer, or an error if loading failed. The answers of the server don't change. To run it, use the same commands as in [Phase 1d](phase-1d-area-and-climb-screens.md#overview).

**Words in this document:**

| Word | Meaning |
|---|---|
| Source | OpenStreetMap (OSM) or OpenBeta. One climb can have grades from both. The tables for converting grades also come from OpenBeta, but they are [not climbing data](../../crates/beta-core/data/sandbag/README.md). |
| Recorded | As the source wrote it, such as `5.9` or `30` |
| Converted | Calculated by `beta-core` from the recorded value. Always marked with `≈` for grades. |
| Grade system | YDS, French and UIAA for routes, V scale and Font for boulders. `beta-core` can [read and convert](phase-0b-data-types-grades-topo.md#reading-grades) these five. |
| Range | The lowest and the highest matching grade, because one grade can [match several](phase-0b-data-types-grades-topo.md#reading-grades) in another system |
| Not confirmed | The [mark on every known length](phase-1d-area-and-climb-screens.md#length), until users can confirm it |
| `beta-core`, list, record | As in [Phase 1d](phase-1d-area-and-climb-screens.md#overview) |

Steps 1 to 4 are those of [this plan](#order-of-work). Steps from 9 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-26:**

*   **The app converts, with the WASM package.** This is an exception to the [rule of Phase 1d](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core) that the server applies the rules and the app only displays results. The rules stay in `beta-core`.
*   **Lists show only the converted grade,** with the mark `≈`. The climb page shows the recorded grade too.
*   **Until someone chooses, the app shows the same values as today:** grades as recorded, and lengths in metres if the source gives no unit.
*   **A length without a unit is converted to feet too.** The page then always quotes the source.

**Decided by the author after the review, on the same day:**

*   **Once a grade system is chosen, every grade that is in no chosen system and can't be converted has the name of its system,** such as "6A Font" or "V3 V scale".
*   **The quote uses the sentences that the app already has:** 'The source says "30".' and "The source gives no unit. Metres are assumed."
*   **If a choice can't be stored, the settings page says so.**
*   **The start waits at most 1 second for the stored choices.**

## The Problem

### What conversion does to real data

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Measured on 2026-12-26 with the answers of the server for all 304 areas and 3,318 climbs of Red River Gorge, and the WASM package of today.

**The grades in lists:**

| Grade in the list | Climbs |
|---|---|
| YDS, readable | 3,172 |
| V scale | 99 |
| No grade | 41 |
| YDS, unreadable: `3rd` and `4th` | 5 |
| UIAA | 1 |

**Converted to another system:**

| To | Climbs that can be converted | Become a range | Examples |
|---|---|---|---|
| French | 3,173 | 2,041 (64%) | 5.9 is 5b – 5c, 5.12a is 7a+, 5.10 is 5c – 6b+ |
| UIAA | 3,172 | 1,923 (61%) | 5.9 is 5+ – 6, 5.11b is 7+/8- – 8- |
| Font | 99 | 96 (97%) | V3 is 5C+ – 6A+ |

**Lengths:** 1,422, all without a unit. One is `0.0` and so unknown. Of the 1,421 others, 76 are not whole metres, and **every one of these 76 is a multiple of 5 feet:** `18.29` is 60 ft and `30.48` is 100 ft. Their mappers probably converted from feet. This supports the assumption of metres for these 76. It says nothing about the other 1,345.

### What can go wrong

*   **A converted grade looks like a recorded one.** Conversion tables differ, and a climber compares the grade with a guidebook.
*   **A grade that can't be converted looks like one in the chosen system.** The British technical grade `6a` is much harder than the French `6a`. Someone who chose French must not confuse them.
*   **Two converted grades look alike.** French `6a+` for a route and Font `6A+` for a boulder differ only in the letter case, and are very different in difficulty.
*   **A converted length hides that its unit was a guess.** If "30" meant feet, "98 ft" is more than three times the real length.
*   **Converting a value into its own system, or back into it, changes it.** `5.9+` read and written as YDS becomes `5.9`. 60 ft is stored as 18.29 m, which is 60.007 ft.
*   **The setting is lost,** or the app does not start because it can't be read.

## Goals

1.  **A climber can choose** a grade system for routes, one for boulders, and a unit of length. The choice applies at once and is still there after the app is closed and opened again.
2.  **Without a choice, every page shows the same values as before** this phase.
3.  **Every converted grade has the mark `≈`,** and the page says to which system it was converted. The page of the climb shows the recorded grade next to it. Every converted length that a source recorded quotes its text.
4.  **A value that is already in the chosen system is never changed.**
5.  **A grade that is neither converted nor in a chosen system names its system,** if any grade system was chosen.
6.  **All rules for conversion are in `beta-core`,** and give the same results natively and as WASM.
7.  **If `beta-core` can't be loaded, all pages still work** and show the recorded values. If a grade system was chosen, each grade has the name of its system.
8.  The [accessibility goals of Phase 1d](phase-1d-area-and-climb-screens.md#goals) also apply to the settings page.

## Non-Goals

*   **More systems to choose from.** [B5](../FEATURES.md#31-browse-and-discover) also names British grades. `beta-core` can't read them yet. Its tables have more columns, such as Ewbank, for later.
*   **Choosing the system by the region of the phone,** or asking at the first start.
*   **Another grade in the list.** The server still sends [one grade for lists](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core), see [Risks](#risks--mitigations).
*   **Converting text,** such as a description that says "30 m rope".
*   **Settings on several devices** ([step 26](PLAN-OVERVIEW.md#phase-5-accounts-and-sync-completes-the-mvp)), **dark mode** (step 28) and **languages** (step 36). They can use the same page.
*   **Grade filters** ([B4](../FEATURES.md#31-browse-and-discover), step 14).

## Technical Plan (Architecture)

```text
+-----------------+   choice    +--------------------+   get, set   +---------------------+
| pages/settings  | ----------> | core/settings      | -----------> | plugin Preferences  |
+-----------------+             | the three choices  | <----------- | on Android a file,  |
                                +--------------------+              | in a browser        |
                                          |                         | localStorage        |
                                          v                         +---------------------+
+-----------------+   value     +--------------------+    WASM      +---------------------+
| pages/area      | ----------> | core/conversion    | -----------> | beta-core           |
| pages/climb     | <---------- | recorded value +   | <----------- | what to show        |
+-----------------+  what to    | choice             |              +---------------------+
        ^            show       +--------------------+
        |
   server answers, unchanged
```

### The settings page

The address is `/settings`. A link "Settings" is in the top bar of every page. The page has three groups of radio buttons:

| Group | Choices, the first is the default |
|---|---|
| Grades of routes | As recorded · YDS · French · UIAA |
| Grades of boulders | As recorded · V scale · Font |
| Lengths | As recorded · Metres · Feet |

*   **There is no save button.** Each choice applies at once and is stored at once.
*   Below "As recorded" for lengths: "In metres if the source gives no unit".
*   One sentence explains the mark: "≈ marks a grade that Beta Bank converted. One grade can match several in another system."
*   One sentence names the origin of the tables: "Grades are converted with the tables of OpenBeta's sandbag." The license itself gets a link on the "Licenses" screen that the [build plan](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features) asks for before the first release.
*   If `beta-core` is not loaded: "Values can't be converted now, because a part of the app did not load. Your choice is still saved."
*   If a choice can't be stored: "Your choice could not be saved. It applies until you close the app." This stays until every choice that failed was stored.
*   For all lengths of today, "As recorded" and "Metres" show the same. They differ only if a source states feet.

### Which grade is shown

The rule is in `beta-core`. It takes a grade and the two choices, and gives one of three results:

| Result | When, in this order |
|---|---|
| As recorded | No grade system was chosen, or the grade is already in a chosen system |
| Converted, from low to high, with the target system | A system was chosen for this kind of grade, and the grade can be converted to it |
| Named | Anything else: the grade is unreadable, in a system that `beta-core` keeps only as text, or nothing was chosen for its kind |

**The system of the grade decides which choice counts,** and not the type of the climb: V scale and Font are for boulders, all others for routes. Two boulders in Red River Gorge have a YDS grade, and that becomes a French one.

**If `beta-core` is not loaded** and a grade system was chosen, every grade is "Named". The server sends the system with each grade, so the app needs no rule for this.

**On the screen,** if French and Font were chosen:

| Recorded | In a list | On the climb page and for a pitch |
|---|---|---|
| YDS `5.9` | `≈ 5b – 5c` | `5.9 YDS ≈ 5b – 5c French` |
| YDS `5.12a` | `≈ 7a+` | `5.12a YDS ≈ 7a+ French` |
| YDS `5.9?`, which its source marks as uncertain | `≈ 5b – 5c?` | `5.9? YDS ≈ 5b – 5c? French` |
| V scale `V3` | `≈ 5C+ – 6A+` | `V3 V scale ≈ 5C+ – 6A+ Font` |
| French `7a+` | `7a+` | `7a+` |
| YDS `3rd` | `3rd YDS` | `3rd YDS` |
| Saxon `VI` | `VI saxon` | `VI saxon` |

If only French was chosen, `V3` is `V3 V scale` in both places. If no grade system was chosen, both places show the text of the source.

*   **If a list has at least one converted grade,** one line above the first section names the systems: "≈ Converted to French (routes) and Font (boulders). The page of each climb shows the recorded grade." It has a link to the settings.
*   **Screen readers** get words and the system: "about 5b to 5c French".
*   The [`+` for other grades](phase-1d-area-and-climb-screens.md#the-area-page) stays, and so does the note if the recorded grades disagree. The server decides both from the recorded grades.

### Which length is shown

Also a rule in `beta-core`. A length is converted if it is readable, a unit was chosen, and the source does not already use this unit. A length without a unit counts as metres.

**Rounding:** to whole feet, or to 0.1 m, always to the nearest. So a converted length is wrong by at most half a foot. Always rounding up would seem safer for the choice of a rope, but it makes 61 ft of `18.29`, which was 60 ft. If the result would be 0, the length stays as recorded, because the app [never shows 0](../FEATURES.md#5-core-data-model-sketch).

| Recorded | As recorded | Metres | Feet |
|---|---|---|---|
| `30` | 30 m | 30 m | 98 ft |
| `18.29` | 18.29 m | 18.29 m | 60 ft |
| `30 m` | 30 m | 30 m | 98 ft |
| `50 ft` | 50 ft | 15.2 m | 50 ft |
| `0`, `zero` | Unknown | Unknown | Unknown |

**The notes below a length,** in this order. Only the first one changes:

| Note | When |
|---|---|
| 'The source says "30".' | The length was converted. As today, also if it is unknown. |
| "The source gives no unit. Metres are assumed." | As today |
| "It may be the length of one pitch, and not of the whole climb." | As today |

*   **"Not confirmed" stays,** whatever was chosen.
*   **"Longest pitch"** is a number in metres that the server calculated, so there is no text to quote. In feet it is "Longest pitch: 98 ft", with the note "Calculated from the pitches below." There, each pitch has its own text and notes. Otherwise it looks as it does today.

### Where the choice is stored

With the official plugin [`@capacitor/preferences`](https://capacitorjs.com/docs/apis/preferences): on Android in a file of the app, and in a browser in `localStorage`. A browser can delete that, but then only three choices are lost. The [rule against `localStorage`](../../.claude/rules/angular.md) is about downloaded content.

| Key | Values |
|---|---|
| `route-grades` | `yds`, `french`, `uiaa` |
| `boulder-grades` | `hueco` (the V scale), `font` |
| `length-unit` | `m`, `ft` |

*   "As recorded" removes the key. So a later change of the default also applies to someone who chose "As recorded".
*   **An unknown value counts as "as recorded",** for example after going back to an older version of the app.
*   The app reads the choices before it shows the first page, together with loading `beta-core`. **It waits at most 1 second for them.** After that, or after an error, it writes to the console and starts with the defaults. A late answer is ignored, and what is stored stays unchanged.

### What we have already tried

On 2026-12-26:

| What | Result |
|---|---|
| Converting all real grades with the WASM package of today | The numbers [above](#what-conversion-does-to-real-data). No crash. |
| Time for the longest list, 61 grades, in Node on the development computer | 0.24 ms, without the new rule for display. Not measured on a phone. |
| Rounding to the nearest foot and rounding up, for the 76 lengths from feet | Nearest gives the original foot value for all 76, rounding up for 44 |
| The source of `@capacitor/preferences` 9.0.3 | Needs `@capacitor/core` 9, which the app has. Uses `SharedPreferences` on Android and `localStorage` in a browser. |
| The longest ranges next to a long name, with the styles of today in Chromium | At 320 pixels they wrap to two lines, and the name keeps 127 pixels. At 412 pixels every grade fits on one line. Nothing is cut off. |
| Size of the `.wasm` file before this phase | 64,982 bytes |

**Not tried:** the plugin in the app, and the speed on the phone.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust and WASM | The rules natively, with the shared list for lengths also in Node. One grade for each of the three results in Node. |
| Angular | Storing and reading the choices, and each variant of a grade and a length on the pages |
| Browser (Playwright) | Choosing, going back, opening the app again, and the pages without `beta-core`. Here the real WASM package runs. |
| Phone | By hand: the choice is still there after the app was stopped |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A climber takes a converted grade in a list for a recorded one | Not detected | The mark `≈`, the line above the list, and the recorded grade on the climb page. Decided by the author. |
| **The list converts a grade although another source recorded one in the chosen system.** The server sends one grade for lists: that of OpenBeta, or else the first one recorded. | Not detected | Accepted for now. Today it can affect one climb in Red River Gorge. `+` shows that there are more, and the climb page has all. It can be more frequent in other regions, which was not measured: a note for [step 11 and the second region](#notes-for-later-steps). |
| A boulder with a YDS grade gets a French grade, which looks like Font | Not detected | Accepted. Two climbs in Red River Gorge. The climb page names the system. |
| A length in feet was recorded without a unit, and is converted as if it were metres | Not detected | "Not confirmed" and the quote of the source next to the value. The number is then too long. For the choice of a rope, this is the less harmful mistake. |
| The rules for display are in WASM, so an old app keeps an old rule. A wrong length can be dangerous. | Not detected | Accepted. Each converted length has "Not confirmed" and the text of the source next to it, and the climb page has the recorded grade. Hazards and warnings stay on the server. |
| The server has a newer `beta-core` than the app, and reads a text that the app can't read | Not detected | What the app can't read is not converted: a length stays as recorded, and a grade is "Named" |
| `beta-core` fails to load | The error in the footer | Recorded values, grades with the name of their system, and a sentence on the settings page |
| The plugin does not answer at the start | A message in the console | The app starts with the defaults after 1 second |
| A long range pushes the name out of the row | A test at 320 pixels | The name keeps half of the space in the row ([`styles.scss`](../../app/src/styles.scss)), and the grade wraps |

## Alternatives Considered

### Alternative A: The server sends each grade in all systems

*   **Pros**: Keeps the rule of Phase 1d. The app picks a text.
*   **Cons**: Larger answers and a new format. Region packs need the same again in step 11.
*   **Reason for Rejection**: The WASM package can already convert, and conversion in the app also works offline. Phase 1d kept its rules on the server because [whole records](phase-1d-area-and-climb-screens.md#alternative-a-the-app-runs-the-rules-with-wasm) would have to cross into WASM. Here only short texts do.

### Alternative B: The app sends its choice with each request

*   **Pros**: Small answers.
*   **Cons**: Each change of a setting needs the network, and the answers that the app keeps for 5 minutes can't be reused.
*   **Reason for Rejection**: It can't work offline.

### Alternative C: Lists show the recorded grade below the converted one

*   **Pros**: Always clear what the source says.
*   **Cons**: More text in each row.
*   **Reason for Rejection**: The recorded grade is one tap away on the climb page. On a narrow screen, a second grade takes space that the name and the warnings need.

### Alternative D: One grade instead of a range

*   **Pros**: Shorter, such as "5b+" for 5.9.
*   **Cons**: Looks more exact than the tables are.
*   **Reason for Rejection**: Decided in [Phase 0b](phase-0b-data-types-grades-topo.md#goals): a single result would hide the others.

### Alternative E: `localStorage` without a plugin

*   **Pros**: No new dependency, and reading needs no waiting.
*   **Cons**: Android can delete the storage of a WebView when space is low, [says Capacitor](https://capacitorjs.com/docs/guides/storage).
*   **Reason for Rejection**: Android is the main target, and the choices should not get lost there. The price is one more plugin, and waiting for it at the start.

### Alternative F: Lengths without a unit are not converted

*   **Pros**: No guess about the unit is inside the number.
*   **Cons**: No known length in Red River Gorge states its unit, so "Feet" would change nothing there.
*   **Reason for Rejection**: The setting would look broken. "Not confirmed", the quote and the sentence about the unit show the guess.

## Detailed Implementation Plan

### Order of work

1.  **The rules in `beta-core`** (files 1 to 7). `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db` and `lint` pass.
2.  **Settings** (files 8 to 13): plugin, service, page and link. `lint`, `test`, `build` and `test:e2e` pass. The choices have no effect yet. Run `npm run build` before `npx cap sync android`, because it copies the web app.
3.  **Converted values on the pages** (files 14 to 23). The same checks pass, and also `test:e2e` on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
4.  **Phone and documentation** (files 24 to 32): the [Verification Plan](#verification-plan) and the measurements.

Commit after each step. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them. Only `test:db` and `server` need the database. `Cargo.lock` does not change. `package-lock.json` changes in step 2.

### Target Files to Create/Modify

#### Step 1: The rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/grade.rs` | Modify | [`ShownGrade` and `Grade::show_in`](#rules-for-grades-and-lengths), with unit tests for all [cases](#test-cases) |
| 2 | `crates/beta-core/src/length.rs` | Modify | [`Unit`, `Length.unit` in place of `unit_stated`, and `Length::convert`](#rules-for-grades-and-lengths) |
| 3 | `crates/beta-core/src/boundary.rs` | Modify | [The exports](#exports-to-typescript) |
| 4 | `crates/beta-server/src/json.rs` | Modify | `unit_stated` is now `length.unit.is_some()`. The answers don't change. |
| 5 | `fixtures/expected/lengths.json` | Modify | [`convert` and four new entries](#format-of-the-expected-lengths) |
| 6 | `crates/beta-core/tests/expected.rs`, `real_records.rs`, `random_text.rs` | Modify | `expected.rs` checks `convert`, and compares `unit_stated` with `length.unit.is_some()`. `real_records.rs` uses `unit`. `random_text.rs` also calls `Grade::show_in` and `Length::convert`. |
| 7 | `app/wasm-tests/expected.test.mjs` | Modify | Checks `convert`, and one grade for each result of `showGrade` |

#### Step 2: Settings

| # | File | Action | What |
|---|---|---|---|
| 8 | `app/package.json`, `package-lock.json` | Modify | `@capacitor/preferences` `~9.0.3` |
| 9 | `app/android/app/capacitor.build.gradle`, `app/android/capacitor.settings.gradle` | Modify | Written by `npx cap sync android` |
| 10 | `app/src/app/core/settings.ts`, `settings.spec.ts` | Create | [The three choices](#the-settings-service) |
| 11 | `app/src/app/pages/settings.ts`, `settings.html`, `settings.scss`, `settings.spec.ts` | Create | [The page](#the-settings-page), with the class `SettingsPage`. It says that values can't be converted if `BetaCore.state` is `failed`. |
| 12 | `app/src/app/app.config.ts`, `app.routes.ts` | Modify | Reads the settings before the first page. The address `/settings`. |
| 13 | `app/src/app/app.html`, `app.scss`, `app.spec.ts` | Modify | [The link in the top bar](#the-app) |

#### Step 3: Converted values on the pages

| # | File | Action | What |
|---|---|---|---|
| 14 | `app/src/app/core/beta-core.ts`, `beta-core.spec.ts` | Modify | [`showGrade` and `convertLength`](#the-app) |
| 15 | `app/src/app/core/conversion.ts`, `conversion.spec.ts` | Create | [Joins a value with the choice](#the-app). No English texts. |
| 16 | `app/src/app/shared/grade-text.ts`, `grade-text.spec.ts` | Create | [One grade](#the-app), with all its texts |
| 17 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | `GRADE_SYSTEMS`: YDS, V scale, French, Font, UIAA. `lengthText` also takes a converted value. |
| 18 | `app/src/app/pages/area.ts`, `area.html`, `area.scss`, `area.spec.ts` | Modify | `GradeText` in the rows, and the line about converted grades |
| 19 | `app/src/app/pages/climb.ts`, `climb.html`, `climb.scss`, `climb.spec.ts` | Modify | `GradeText` for the climb and its pitches, and the [lengths with their notes](#which-length-is-shown). A comma stays between the grades of a pitch. |
| 20 | `app/src/app/testing.ts` | Modify | [Helpers](#the-app) for the page tests |
| 21 | `app/e2e/server.ts` | Create | `load`, the answers, `serve`, `heading` and `rowLink` move here from `browse.spec.ts` |
| 22 | `app/e2e/browse.spec.ts` | Modify | Uses `server.ts` |
| 23 | `app/e2e/settings.spec.ts` | Create | The [cases for the browser](#test-cases) |

#### Step 4: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 24 | [`README.md`](../../README.md) | Modify | The introduction: the settings. The Android check: choose French, stop the app, start it again. |
| 25 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status: the app converts grades and lengths |
| 26 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3](../FEATURES.md#3-features): S1 works since this phase, and B3 (the climb page) has the preferred grade. [§5](../FEATURES.md#5-core-data-model-sketch): `Length` has `unit?` in place of `unit_stated`, the rules for converted values, and the exception to "the server applies them". |
| 27 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 9: a link to this design, and what it does with lengths. The [notes for later steps](#notes-for-later-steps). |
| 28 | [`phase-1d-area-and-climb-screens.md`](phase-1d-area-and-climb-screens.md#length) | Modify | Links from "Length", "The area page" and "The rules in `beta-core`" to this design |
| 29 | [`phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md) | Modify | `unit` in place of `unit_stated`, with a link |
| 30 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The [numbers about ranges and about lengths from feet](#what-conversion-does-to-real-data), the new size of the `.wasm` file, and the time on the phone |
| 31 | `.claude/rules/rust-core.md`, `.claude/rules/angular.md` | Modify | The app converts for display through `core/conversion.ts`. All other rules are still applied by the server. |
| 32 | [`.claude/agents/wasm-boundary-reviewer.md`](../../.claude/agents/wasm-boundary-reviewer.md) | Modify | One call of `showGrade` for each grade is accepted, as for the points of `TopoLine` |

### Component details

#### Rules for grades and lengths

```rust
/// What to show for a grade, if someone prefers other systems.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShownGrade {
    /// No system was chosen, or the grade is already in a chosen one.
    AsRecorded,
    /// The lowest and the highest matching grade in the chosen system.
    Converted { system: System, low: String, high: String },
    /// The text of the source, with the name of its system.
    Named,
}

impl Grade {
    /// `None` means that nothing was chosen.
    pub fn show_in(&self, routes: Option<&System>, boulders: Option<&System>) -> ShownGrade
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit { Metres, Feet }

impl Unit {
    /// `m` or `ft`.
    pub fn from_name(name: &str) -> Option<Unit>
}

pub struct Length {
    pub text: String,
    pub metres: Option<f64>,
    /// `None` if metres were assumed because the text has no unit, or if it is unreadable.
    pub unit: Option<Unit>,
    pub covers: Covers,
}

impl Length {
    /// Rounded for display. `None` if the length stays as recorded: it is unreadable,
    /// already in this unit, or would become 0 or infinite.
    pub fn convert(&self, target: Unit) -> Option<f64>
}
```

*   `show_in` picks the choice with the same check for boulders that [`shares_table`](../../crates/beta-core/src/grade.rs) uses, and converts with `Grade::convert`.
*   `Length::convert` treats `unit: None` as metres, so `30` stays as recorded if metres were chosen. It rounds feet to 1 and metres to 0.1.

#### Exports to TypeScript

| Export | Gives |
|---|---|
| `showGrade(system, text, routes?, boulders?)` | A class `GradeDisplay`: `system` and `converted` (two texts) for a converted grade, otherwise `undefined`, and `isNamed` |
| `LengthReading.convertTo(unit)` | A number, or `undefined` if the length stays as recorded or the unit is unknown |

*   In Rust, the optional arguments are `Option<String>`, because `wasm-bindgen` does not accept `Option<&str>`.
*   `LengthReading` keeps the whole `Length`. `unitStated` stays.
*   **`GradeReading` stays** for the tests that compare the native build with WASM. The app can't use it for display: it gives nothing for an unreadable grade, and it does not choose the system.
*   The app gives the text of a length to `beta-core` again. The result is that of the server if both have the same version of `beta-core`. If not, see [Risks](#risks--mitigations).

#### Format of the expected lengths

```json
{ "text": "50 ft", "metres": 15.24, "unit_stated": true, "convert": { "m": 15.2, "ft": null } }
```

Each readable entry of `lengths.json` gets `convert` with both units. `null` means that the length stays as recorded. New entries: `30`, `30 m`, `18.29` and `0.1`. The key `unit_stated` stays.

#### The settings service

```ts
export interface Choices {
  readonly routeGrades: 'yds' | 'french' | 'uiaa' | null;
  readonly boulderGrades: 'hueco' | 'font' | null;
  readonly lengthUnit: 'm' | 'ft' | null;
}
```

*   `Settings` has a signal `choices`, `load()`, `choose(name, value)` and a signal `isSaved`. `name` is a key of `Choices`, and `null` removes the stored key.
*   `load()` and `choose()` never throw. `choose()` first changes the signal and then stores the value.
*   **`isSaved` is true at the start.** It is false as long as there is a choice whose last attempt to store it failed. So storing feet does not hide that French was not stored. An error in `load()` does not change it.
*   The plugin comes from an `InjectionToken`, as in [`back-button.ts`](../../app/src/app/core/back-button.ts), so that tests can replace it.

#### The app

```ts
// core/beta-core.ts
export interface BetaCoreApi {
  coreVersion(): string;
  buildCommit(): string;
  showGrade(system: string, text: string, routes?: string, boulders?: string): {
    readonly system?: string;
    readonly converted?: string[];
    readonly isNamed: boolean;
    free(): void;
  };
  /** `LengthReading.read` of the package. */
  readLength(text: string): { convertTo(unit: string): number | undefined; free(): void } | undefined;
}

export type ShownGrade =
  | { readonly kind: 'recorded' }
  | { readonly kind: 'converted'; readonly system: string; readonly low: string; readonly high: string }
  | { readonly kind: 'named' };

// core/conversion.ts
export interface ConvertedLength {
  readonly value: number;
  readonly unit: 'm' | 'ft';
}
```

*   **`BetaCore`** keeps the loaded package and has `showGrade(system, text, routes, boulders): ShownGrade` and `convertLength(text, unit): number | null`. It copies each result into a plain object and calls `free()`. If the package is not loaded, or if a call throws, a grade is "named" if any grade system was chosen and "recorded" otherwise, and a length is not converted. An error of a call is written to the console.
*   **`Conversion`** has `grade(grade: Grade): ShownGrade` and `length(text: string): ConvertedLength | null`. They read the signals of `Settings` and `BetaCore`, so a page changes at once with a new choice.
*   **`GradeText`** (`<app-grade-text [grade] [isShort]>`) shows one grade as in [the table](#which-grade-is-shown): the text for lists if `isShort` is true, and otherwise the text for the climb page. The `?` comes from `uncertain` in the answer of the server.
    *   The name of a system is smaller and in the muted color, so `V3 V scale` does not read as one text.
    *   The dash has spaces, because UIAA grades contain `-`: `7-–7` is hard to read.
    *   `≈` and the dash have `aria-hidden`. "about" and "to" are only for screen readers.
*   **The climb page** writes the notes of a length. `length()` and `lengths()` in `climb.ts` get the function `Conversion.length` as an argument. For the longest pitch they pass a text such as `30.48 m`. If the result is `null`, the page shows what it shows today.
*   **The settings page** uses `fieldset`, `legend` and native radio buttons. Each label is at least 44 pixels high.
*   **The link "Settings"** in the top bar has the class `touch-link` and is not inside a `nav`, because tests expect only the path there. The left margin and the large bold text of `header a` then apply only to the first link. The link in the line above a list has `touch-link` too.
*   **Going back from the settings** shows the previous page with the new choice. For 5 minutes its answer comes from [memory](phase-1d-area-and-climb-screens.md#loading-errors-and-going-back), without a new request.
*   **`testing.ts`** gets a made-up `BetaCoreApi` for `BETA_CORE_LOADER`, made-up settings, and two helpers next to `clean`: one gives only the visible text, and one only the text for screen readers.

### Test cases

**Rules** (step 1). Grades are unit tests in `grade.rs`. Lengths are in `lengths.json`, natively and as WASM:

| Case | Expected |
|---|---|
| 5.9, routes French | Converted: French, 5b, 5c |
| 5.12a, routes French | Converted: French, 7a+, 7a+ |
| V3, routes French and boulders Font | Converted: Font, 5C+, 6A+ |
| UIAA 5, routes YDS | Converted: YDS, 5.8, 5.8 |
| 5.9+, routes YDS | As recorded |
| Any grade, nothing chosen | As recorded |
| 5.9, only boulders chosen; V3, only routes chosen | Named |
| `3rd`, routes French | Named |
| `3rd`, routes YDS | As recorded |
| Saxon VI and `uk_tech` 6a, routes French; Saxon VI, only boulders chosen | Named |
| `30`, `30 m` and `18.29` to feet | 98, 98, 60 |
| `30`, `30 m` to metres; `50 ft` to feet | `null` |
| `50 ft` and `50'` to metres | 15.2 |
| `0.1` to feet | `null`, because it would be 0 |
| A text of 308 nines, to feet (unit test) | `None`, because it would be infinite |
| Random texts, in `random_text.rs` | No crash. If a grade is converted, both texts can be read in the target system, and the first is not harder than the second. |
| As WASM: 5.9, `3rd` and French 7a+, with French chosen; an unknown unit | One of each result; `undefined` |

**App** (steps 2 and 3, Angular):

| Case | Expected |
|---|---|
| Nothing stored; stored values; an unknown value; a plugin that fails | Defaults; the choices; default for this one; defaults and no exception |
| A plugin that never answers; one that answers after 2 seconds | The start goes on after 1 second with the defaults; the late answer changes nothing |
| Choosing French, then "As recorded" | Stored; the key is removed |
| Storing French fails, then storing feet works; then French again works | Both choices apply. The page says that a choice was not saved; the sentence is gone. |
| Settings page without `beta-core` | The sentence about it, and the choices still work |
| Each row of the table for [grades](#which-grade-is-shown), short and complete, and `V3` with only French chosen | The visible texts, and those for screen readers |
| `BetaCore` not loaded, and a call that throws: with French chosen; with nothing chosen | `5.9 YDS`; `5.9`. `free()` was called where there was an object. |
| Each row of the table for [lengths](#which-length-is-shown) | The text, the notes in their order and "Not confirmed" |
| Longest pitch 30.48 m: feet; metres; nothing chosen | "Longest pitch: 100 ft" with the note; "Longest pitch: 30.5 m" without it, twice |
| A list with a converted grade, with one and with two systems chosen; without a converted one | The line above it with these systems; no line |
| A new choice while a page is open | The page changes without a request |
| All tests of Phase 1d, with nothing chosen | Pass with the same expected texts |

**Browser** (`settings.spec.ts`, with the real WASM package and the files in `fixtures/api/`). Every test starts at `/` and reaches `/settings` through the link, because the test server answers 404 for all addresses inside the app:

| Case | Expected |
|---|---|
| Choose French and feet, then walk to "Made-up Wall" | 5b – 5c, 5c – 6a, 4a – 4b and 4b – 4c, each with `≈`. "Nobody Graded This" has no grade. |
| On to "Long" | `5.9 YDS ≈ 5b – 5c French` and `5.7 YDS ≈ 4b – 4c French`. Length 164 ft with the quote "50", and pitch 2 with 98 ft and the quote "30". |
| Open `/` again in the same browser, and walk to "Long" | The same |
| From a climb to the settings, choose UIAA, and back | The climb with UIAA grades, and no second request |
| Choose French, block the `.wasm` file, open `/` again and walk to "Made-up Wall" | `5.9 YDS`, and the sentence on the settings page |
| A window of 320 pixels, UIAA, and the first climb of `crag.json` changed to `5.11b` | `≈ 7+/8- – 8-`. The name is at least 120 pixels wide, and nothing is cut off. |
| Settings with the keyboard only | Tab reaches each group, the arrow keys change the choice |
| Heights of links, buttons and labels | At least 44 pixels |

### Verification Plan

Use the database of [Phase 1d](phase-1d-area-and-climb-screens.md#verification-plan). Counts come from temporary scripts, which are not committed. "Long Wall" and "Relay Race" are real entries there.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI. `fixtures/api/` has not changed. The build gives no warning about its size. |
| Size of the `.wasm` file | At most 5 KB larger than 64,982 bytes. Write the new size into file 30. |
| `test:e2e` on Chromium 119 | Passes |
| All list grades of Red River Gorge through `showGrade` with French and Font | 3,272 converted, 5 named (`3rd`, `4th`), 41 without a grade |
| The same with YDS and V scale | 1 converted (the UIAA grade), 3,276 as recorded, 41 without a grade. The 5 unreadable grades are already YDS. |
| All lengths, with feet | 1,421 converted, 1 unknown. The 76 that are not whole metres give multiples of 5. |
| "Relay Race" with French | The list has `≈ 6b+ – 7a+` and `+`. The page has `5.10c YDS ≈ 6b French`, `5.11 YDS ≈ 6b+ – 7a+ French`, and the note that the grades disagree. |
| Nothing chosen | The area page of "Long Wall" and the page of "Relay Race" show the same grades, lengths and notes as before this phase. Only the link "Settings" is new. |
| On the phone: choose French and feet, swipe the app away, start it again | The choice is still there. Going back from the settings leads to the previous page. |
| On the phone: open "Long Wall", 61 climbs, with French | The list appears with converted grades, and the recorded ones are not visible first. The conversion of all its grades takes at most 16 ms, measured once with the remote debugger of Chrome. Write the time into file 30. If it is missed, tell the author before going on. |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the settings page and on an area page with French | No failed check |
| The agent [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts can differ. The author explains every difference.

### Notes for later steps

File 27 adds these to the build plan:

| Step | Note |
|---|---|
| 11, region packs | The app already converts grades and lengths itself. If the rules for lists move to the app too, a list can prefer a grade that was recorded in the chosen system. |
| 14, filters | The climber chooses the filter in their own system. The filter must compare rows of the table and not converted texts. |
| 26, user data | The three choices are only on the phone, or in its Android backup. Decide whether they are synced. |
| 28, dark mode | Add the choice to the settings page, and store it with the service `Settings`. |
| Second region | If it has recorded French, UIAA or Font grades, count how often a list converts a grade although one in the chosen system is recorded. If that is common, let lists prefer the recorded one. |

## Open Questions

This does not block this phase.

*   **More systems:** which step adds the systems that `beta-core` can't read yet, such as British and Ewbank? They matter once the app covers regions that use them.
