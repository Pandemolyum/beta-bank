# Phase 1e: Preferred Grade System and Units

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-26
*   **Last updated:** 2026-12-26

--------------------------------------------------------------------------------

## Overview

This design lets a climber choose the grade systems and the unit of length that the app shows. Someone who thinks in French grades then sees `≈ 5b – 5c` in the list instead of `5.9`. It covers step 9 of the [build plan](PLAN-OVERVIEW.md#phase-1-read-only-data-path): the setting [S1](../FEATURES.md#36-settings-and-accessibility), and the first use of grade conversion ([B5](../FEATURES.md#31-browse-and-discover)) on a screen.

The app gets a settings page. It keeps the choice on the phone and converts the values itself, with the rules of `beta-core`. The server and its answers don't change. To run it, use the same commands as in [Phase 1d](phase-1d-area-and-climb-screens.md#overview).

**Words in this document:**

| Word | Meaning |
|---|---|
| Recorded | As the source wrote it, such as `5.9` or `30` |
| Converted | Calculated by us from the recorded value. Always marked with `≈` for grades. |
| Grade system | YDS, French and UIAA for routes, V scale and Font for boulders. `beta-core` can [read and convert](phase-0b-data-types-grades-topo.md#reading-grades) these five. |
| Other system | Any system that `beta-core` only keeps as text, such as British or Saxon |
| Range | The lowest and the highest matching grade, because one grade can [match several](phase-0b-data-types-grades-topo.md#reading-grades) in another system |
| `beta-core`, WASM, list, record | As in [Phase 1d](phase-1d-area-and-climb-screens.md#overview) |

"Step" with a number from 9 on is a step of the [build plan](PLAN-OVERVIEW.md). "Work step" is a step of [this plan](#order-of-work).

**Decided by the author on 2026-12-26:**

*   **The app converts, with the WASM package.** This is an exception to the [rule of Phase 1d](phase-1d-area-and-climb-screens.md#the-rules-in-beta-core) that the server applies the rules and the app only displays results. The rules stay in `beta-core`.
*   **Lists show only the converted grade,** with the mark `≈`. The climb page shows the recorded grade too.
*   **Until someone chooses, the app looks as it does today:** grades as recorded, and lengths in metres if the source gives no unit.
*   **A length without a unit is converted to feet too.** The page then always quotes the source: 'The source says "30" without a unit. Metres are assumed.'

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
| UIAA | 3,173 | 1,923 (61%) | 5.9 is 5+ – 6, 5.11b is 7+/8- – 8- |
| Font | 99 | 96 (97%) | V3 is 5C+ – 6A+ |

**Lengths:** 1,422, all without a unit. One is `0.0` and so unknown. Of the 1,421 others, 76 are not whole metres, and **every one of these 76 is a multiple of 5 feet:** `18.29` is 60 ft and `30.48` is 100 ft. Their mappers converted from feet. This supports the assumption of metres for these 76. It says nothing about the other 1,345.

### What can go wrong

*   **A converted grade looks like a recorded one.** Conversion tables differ, and a climber compares the grade with a guidebook.
*   **A grade that can't be converted looks like one in the chosen system.** The British technical grade `6a` is much harder than the French `6a`. Someone who chose French must not confuse them.
*   **A converted length hides that its unit was a guess.** If "30" meant feet, "98 ft" is more than three times too long.
*   **Converting twice changes a value.** `5.9+` read and written as YDS becomes `5.9`. 60 ft is stored as 18.29 m, which is 60.007 ft.
*   **The setting is lost,** or the app does not start because it can't be read.

## Goals

1.  **A climber can choose** a grade system for routes, one for boulders, and a unit of length. The choice applies at once and is still there after the app was closed.
2.  **Without a choice, every page shows the same values as before** this phase.
3.  **Every converted grade has the mark `≈`,** and the page of the climb shows the recorded grade next to it. Every converted length quotes the text of the source.
4.  **A value that is already in the chosen system is never changed.**
5.  **A grade that can't be converted names its system,** if a system was chosen.
6.  **All rules are in `beta-core`,** and give the same results natively and as WASM.
7.  **If `beta-core` can't be loaded, all pages still work** and show the recorded values.
8.  The [accessibility goals of Phase 1d](phase-1d-area-and-climb-screens.md#goals) also apply to the settings page.

## Non-Goals

*   **More systems to choose from.** [B5](../FEATURES.md#31-browse-and-discover) also names British grades. `beta-core` can't read them yet. The tables contain more columns, such as Ewbank, for later.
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
*   One sentence names the origin of the tables: "Grades are converted with the tables of OpenBeta's sandbag", with a link to its license, which is [already in the build](../../crates/beta-core/data/sandbag/README.md) as `wasm/sandbag-LICENSE.txt`.
*   If `beta-core` is not loaded: "Values can't be converted now, because a part of the app did not load. Your choice is still saved."
*   If the choice can't be stored: "Your choice could not be saved. It applies until you close the app."

### Which grade is shown

The rule is in `beta-core`. It takes a grade and the two choices, and gives one of three results:

| Result | When, in this order |
|---|---|
| As recorded | Nothing was chosen for this kind of grade, or the grade is already in the chosen system |
| Converted, from low to high | The grade can be converted to the chosen system |
| Not convertible | Anything else: the grade is unreadable, or in another system |

**The system of the grade decides which choice counts,** and not the type of the climb: V scale and Font are for boulders, all others for routes. Two boulders in Red River Gorge have a YDS grade, and that becomes a French one.

**On the screen,** if French and Font were chosen:

| Recorded | In a list | On the climb page and for a pitch |
|---|---|---|
| YDS `5.9` | `≈ 5b – 5c` | `5.9 YDS ≈ 5b – 5c` |
| YDS `5.12a` | `≈ 7a+` | `5.12a YDS ≈ 7a+` |
| YDS `5.9?` | `≈ 5b – 5c?` | `5.9? YDS ≈ 5b – 5c?` |
| V scale `V3` | `≈ 5C+ – 6A+` | `V3 V scale ≈ 5C+ – 6A+` |
| French `7a+` | `7a+` | `7a+` |
| YDS `3rd` | `3rd YDS` | `3rd YDS` |
| Saxon `VI` | `VI saxon` | `VI saxon` |
| Nothing chosen, any grade | The text of the source | The text of the source |

*   The name of the system is smaller and in the muted color, so `V3 V scale` does not read as one text.
*   **The dash has spaces,** because UIAA grades contain `-`: `7-–7` is hard to read.
*   Screen readers get words: "about 5b to 5c".
*   **If a list has at least one converted grade,** one line above the first section says: "≈ Converted grades. The page of a climb has the recorded one.", with a link to the settings.
*   The [`+` for other grades](phase-1d-area-and-climb-screens.md#the-area-page) stays, and so does the note if the recorded grades disagree. The server decides both from the recorded grades.

### Which length is shown

Also a rule in `beta-core`. A length is converted if it is readable, a unit was chosen, and the source does not already use this unit. A length without a unit counts as metres.

**Rounding:** to whole feet, or to 0.1 m, always to the nearest. Rounding up would seem safer for the choice of a rope. But 32 of the 76 values that were converted from feet would then be wrong, such as 61 ft for `18.29`. If the result would be 0, the length stays as recorded, because the app [never shows 0](../FEATURES.md#5-core-data-model-sketch).

| Recorded | As recorded | Metres | Feet | Note if converted |
|---|---|---|---|---|
| `30` | 30 m | 30 m | 98 ft | 'The source says "30" without a unit. Metres are assumed.' |
| `18.29` | 18.29 m | 18.29 m | 60 ft | The same, with "18.29" |
| `30 m` | 30 m | 30 m | 98 ft | 'The source says "30 m".' |
| `50 ft` | 50 ft | 15.2 m | 50 ft | 'The source says "50 ft".' |
| `0`, `zero` | Unknown | Unknown | Unknown | As [today](phase-1d-area-and-climb-screens.md#length) |

*   If a length without a unit is not converted, the sentence of today stays: "The source gives no unit. Metres are assumed."
*   **"Not confirmed" and all other sentences stay,** whatever was chosen.
*   **"Longest pitch"** is a number in metres that the server calculated, so there is no text to quote. In feet it is "Longest pitch: 98 ft", with the note "Converted from 30 m".

### Where the choice is stored

With the official plugin [`@capacitor/preferences`](https://capacitorjs.com/docs/apis/preferences): on Android in a file of the app, and in a browser in `localStorage`. A browser can delete that, but then only three choices are lost. The [rule against `localStorage`](../../.claude/rules/angular.md) is about downloaded content.

| Key | Values |
|---|---|
| `route-grades` | `yds`, `french`, `uiaa` |
| `boulder-grades` | `hueco`, `font` |
| `length-unit` | `m`, `ft` |

*   "As recorded" removes the key. So a phone where nobody chose anything follows later changes of the default.
*   **An unknown value counts as "as recorded",** for example after going back to an older version of the app.
*   The app reads the choices before it shows the first page, together with loading `beta-core`. An error is written to the console, and the app starts with the defaults.

### What we have already tried

On 2026-12-26:

| What | Result |
|---|---|
| Converting all real grades with the WASM package of today | The numbers [above](#what-conversion-does-to-real-data). No crash. |
| Time for the longest list, 61 grades, in Node on the development computer | 0.24 ms. A phone is slower, but there is room for a factor of 50 before one frame (16 ms) is over. |
| Rounding to the nearest foot and rounding up, for the 76 lengths from feet | Nearest gives the original foot value for all 76, rounding up for 44 |
| The source of `@capacitor/preferences` 9.0.3 | Needs `@capacitor/core` 9, which the app has. Uses `SharedPreferences` on Android and `localStorage` in a browser. |
| Size of the `.wasm` file before this phase | 64,982 bytes |

**Not tried:** the plugin in the app, the speed on the phone, and the look of a long range in a narrow row.

### How it is tested

| Kind | What it checks |
|---|---|
| Rust and WASM | The same lists of expected results, natively and in Node |
| Angular | Storing and reading the choices, and each variant of a grade and a length on the pages |
| Browser (Playwright) | Choosing, going back, reloading, and the pages without `beta-core`. Here the real WASM package runs. |
| Phone | By hand: the choice is still there after the app was stopped |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A climber takes a converted grade in a list for a recorded one | Not detected | The mark `≈`, the line above the list, and the recorded grade on the climb page. Decided by the author. |
| **The list converts a grade although another source recorded one in the chosen system.** The server sends only the grade of OpenBeta for lists. | One climb in Red River Gorge has grades in two systems | Accepted for now. `+` shows that there are more, and the climb page has all. In Europe this will be common: a note for [step 11 and the second region](#notes-for-later-steps). |
| A length in feet was recorded without a unit, and is converted as if it were metres | Not detected | "Not confirmed" and the quote of the source next to the value. The number is too long, not too short. |
| The rule for display is in WASM, and an old app keeps an old rule | Not detected | Accepted. A mistake here changes a display and hides no danger. Hazards and warnings stay on the server. |
| `beta-core` fails to load | The error in the footer | Recorded values, and a sentence on the settings page |
| The plugin does not answer at the start, and the app stays empty | The check on the phone | An error is handled. A plugin that never answers is not, as for `beta-core` today. |
| A long range pushes the name out of the row | A test at 320 pixels | The name keeps [half of the row](phase-1d-area-and-climb-screens.md#the-area-page), and the grade wraps |

## Alternatives Considered

### Alternative A: The server sends each grade in all systems

*   **Pros**: Keeps the rule of Phase 1d. The app picks a text.
*   **Cons**: Larger answers and a new format. Region packs need the same again in step 11.
*   **Reason for Rejection**: Decided by the author. The WASM package can already convert, and later offline use needs it in the app anyway.

### Alternative B: The app sends its choice with each request

*   **Pros**: Small answers.
*   **Cons**: Each change of a setting needs the network and makes the kept answers useless.
*   **Reason for Rejection**: It can't work offline.

### Alternative C: Lists show the recorded grade below the converted one

*   **Pros**: Always clear what the source says.
*   **Cons**: More text in each row.
*   **Reason for Rejection**: Decided by the author. The mark `≈` is enough in a list.

### Alternative D: One grade instead of a range

*   **Pros**: Shorter, such as "5b+" for 5.9.
*   **Cons**: Looks more exact than the tables are.
*   **Reason for Rejection**: Decided in [Phase 0b](phase-0b-data-types-grades-topo.md#goals): a single result would hide the others.

### Alternative E: `localStorage` without a plugin

*   **Pros**: No new dependency, and reading needs no waiting.
*   **Cons**: Android can delete the storage of a WebView when space is low, [says Capacitor](https://capacitorjs.com/docs/guides/storage).
*   **Reason for Rejection**: The plugin is small and official, and avoids this.

## Detailed Implementation Plan

### Order of work

1.  **The rules in `beta-core`** (files 1 to 8). `check:rust`, `coverage:rust`, `wasm`, `test:wasm` and `test:db` pass.
2.  **Settings** (files 9 to 14): plugin, service, page and link. `lint`, `test`, `build` and `test:e2e` pass. The choices have no effect yet.
3.  **Converted values on the pages** (files 15 to 22). The same checks pass, and also `test:e2e` on Chromium 119.
4.  **Phone and documentation** (files 23 to 30): the [Verification Plan](#verification-plan) and the measurements.

Commit after each step. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them. Only `test:db` and `server` need the database. `Cargo.lock` does not change. `package-lock.json` changes in step 2.

### Target Files to Create/Modify

#### Step 1: The rules in `beta-core`

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-core/src/grade.rs` | Modify | [`ShownGrade` and `Grade::show_in`](#rules-for-grades-and-lengths), with unit tests |
| 2 | `crates/beta-core/src/length.rs` | Modify | [`Unit`, `Length.unit`, `Length::convert` and `Unit::from_metres`](#rules-for-grades-and-lengths), with unit tests |
| 3 | `crates/beta-core/src/boundary.rs` | Modify | [The exports](#exports-to-typescript) |
| 4 | `crates/beta-server/src/json.rs` | Modify | `unit_stated` is now `length.unit.is_some()`. The answers don't change. |
| 5 | `fixtures/expected/shown-grades.json` | Create | [Cases](#test-cases) for the rule for grades |
| 6 | `fixtures/expected/lengths.json` | Modify | Each readable entry gets `convert`, with the results for `m` and `ft`, or `null` |
| 7 | `crates/beta-core/tests/expected.rs`, `real_records.rs`, `random_text.rs` | Modify | `expected.rs` reads both lists. `real_records.rs` uses `unit`. `random_text.rs` also calls the two new functions. |
| 8 | `app/wasm-tests/expected.test.mjs` | Modify | Reads both lists |

#### Step 2: Settings

| # | File | Action | What |
|---|---|---|---|
| 9 | `app/package.json`, `package-lock.json` | Modify | `@capacitor/preferences` `~9.0.3` |
| 10 | `app/android/app/capacitor.build.gradle`, `app/android/capacitor.settings.gradle` | Modify | Written by `npx cap sync android` |
| 11 | `app/src/app/core/settings.ts`, `settings.spec.ts` | Create | [The three choices](#the-settings-service) |
| 12 | `app/src/app/pages/settings.ts`, `settings.html`, `settings.scss`, `settings.spec.ts` | Create | [The page](#the-settings-page). The sentence about `beta-core` reads `BetaCore.state`. |
| 13 | `app/src/app/app.config.ts`, `app.routes.ts` | Modify | Reads the settings before the first page. The address `/settings`. |
| 14 | `app/src/app/app.html`, `app.scss`, `app.spec.ts` | Modify | The link in the top bar, at its right end |

#### Step 3: Converted values on the pages

| # | File | Action | What |
|---|---|---|---|
| 15 | `app/src/app/core/beta-core.ts`, `beta-core.spec.ts` | Modify | [`showGrade`, `convertLength` and `fromMetres`](#the-app) |
| 16 | `app/src/app/core/conversion.ts`, `conversion.spec.ts` | Create | [Joins a value with the choice](#the-app) |
| 17 | `app/src/app/shared/grade-text.ts`, `grade-text.spec.ts` | Create | [One grade](#the-app), short for lists or complete |
| 18 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | `GRADE_SYSTEMS`: YDS, V scale, French, Font, UIAA. `lengthText` moves to `conversion.ts`. |
| 19 | `app/src/app/pages/area.ts`, `area.html`, `area.scss`, `area.spec.ts` | Modify | `GradeText` in the rows, and the line about converted grades |
| 20 | `app/src/app/pages/climb.ts`, `climb.html`, `climb.scss`, `climb.spec.ts` | Modify | `GradeText` for the climb and its pitches, and the [lengths](#which-length-is-shown) |
| 21 | `app/src/app/testing.ts` | Modify | A made-up `beta-core` and made-up settings for the page tests |
| 22 | `app/e2e/settings.spec.ts`, `browse.spec.ts` | Create, modify | The [cases for the browser](#test-cases). `serve` and the answers move to `app/e2e/server.ts`, because both files use them. |

#### Step 4: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 23 | [`README.md`](../../README.md) | Modify | The introduction: the settings. The Android check: choose French, stop the app, start it again. |
| 24 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status: the app converts grades and lengths |
| 25 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | §3: S1 works since this phase, and B3 has the preferred grade. §5: `Length` has `unit?` in place of `unit_stated`, the rules for converted values, and the exception to "the server applies them". |
| 26 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | A link to this design, and the [notes for later steps](#notes-for-later-steps) |
| 27 | [`phase-1d-area-and-climb-screens.md`](phase-1d-area-and-climb-screens.md#length) | Modify | Links from "Length", "The area page" and "The rules in `beta-core`" to this design |
| 28 | [`phase-0b-data-types-grades-topo.md`](phase-0b-data-types-grades-topo.md) | Modify | `unit` in place of `unit_stated`, with a link |
| 29 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The [numbers about ranges and about lengths from feet](#what-conversion-does-to-real-data) |
| 30 | `.claude/rules/rust-core.md`, `.claude/rules/angular.md` | Modify | The app converts for display through `core/conversion.ts`. All other rules are still applied by the server. |

### Component details

#### Rules for grades and lengths

```rust
/// What to show for a grade, if someone prefers other systems.
pub enum ShownGrade {
    /// Nothing was chosen, or the grade is already in the chosen system.
    AsRecorded,
    /// The lowest and the highest matching grade.
    Converted(String, String),
    /// Unreadable, or in a system without a table.
    NotConvertible,
}

impl Grade {
    /// `None` means that nothing was chosen.
    pub fn show_in(&self, routes: Option<&System>, boulders: Option<&System>) -> ShownGrade
}

pub enum Unit { Metres, Feet }

impl Unit {
    /// `m` or `ft`.
    pub fn from_name(name: &str) -> Option<Unit>
    /// Rounded for display. `None` if that gives 0.
    pub fn from_metres(self, metres: f64) -> Option<f64>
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
    /// already in this unit, or would become 0.
    pub fn convert(&self, target: Unit) -> Option<f64>
}
```

*   `show_in` picks the choice with the same check for boulders that [`shares_table`](../../crates/beta-core/src/grade.rs) uses, and converts with `Grade::convert`.
*   `convert` for lengths treats `unit: None` as metres, so `30` stays as recorded if metres were chosen.
*   `from_metres` rounds feet to 1 and metres to 0.1.

#### Exports to TypeScript

| Export | Gives |
|---|---|
| `showGrade(system, text, routes?, boulders?)` | A class `GradeDisplay` with `converted` (two texts or `undefined`) and `isConvertible`. `isConvertible` is false only for `NotConvertible`. |
| `LengthReading.convertTo(unit)` | A number, or `undefined` if the length stays as recorded or the unit is unknown |
| `fromMetres(metres, unit)` | The same for a number in metres. Only for "Longest pitch". |

`LengthReading.unitStated` stays. The app gives the text of a length to `beta-core` again. The server read it with the same code, so both have the same result.

#### The settings service

```ts
export interface Choices {
  readonly routeGrades: 'yds' | 'french' | 'uiaa' | null;
  readonly boulderGrades: 'hueco' | 'font' | null;
  readonly lengthUnit: 'm' | 'ft' | null;
}
```

*   `Settings` has a signal `choices`, `load()`, `choose(name, value)` and a signal `isSaved`, which is false after an error and true after the next success.
*   `load()` and `choose()` never throw. `choose()` first changes the signal and then stores the value.
*   The plugin comes from an `InjectionToken`, as in [`back-button.ts`](../../app/src/app/core/back-button.ts), so that tests can replace it.

#### The app

*   **`BetaCore`** copies each result into a plain object and calls `free()`, also after an error. If the package is not loaded, `showGrade` answers "as recorded", and the lengths are not converted.
*   **`Conversion`** has `grade(grade)`, `length(length)` and `longestPitch(metres)`. They read the signals of `Settings` and `BetaCore`, so a page changes at once with a new choice. They return the texts to show, and for lengths also the note.
*   **`GradeText`** (`<app-grade-text [grade] [isShort]>`) shows one row of [the table](#which-grade-is-shown). `≈` and the dash have `aria-hidden`, and "about" and "to" are only for screen readers.
*   **The settings page** uses `fieldset`, `legend` and native radio buttons. Each label is at least 44 pixels high.
*   **Going back from the settings** shows the page before from [memory](phase-1d-area-and-climb-screens.md#loading-errors-and-going-back), with the new choice and without a request.

### Test cases

**Rules** (step 1, `shown-grades.json` and `lengths.json`, natively and as WASM):

| Case | Expected |
|---|---|
| 5.9, routes French | 5b, 5c |
| 5.12a, routes French | 7a+, 7a+ |
| 5.9+, routes YDS | As recorded |
| 5.9, nothing chosen; only boulders chosen | As recorded |
| V3, routes French and boulders Font | 5C+, 6A+ |
| V3, only routes chosen | As recorded |
| UIAA 5, routes YDS | 5.8, 5.8 |
| `3rd`, routes French | Not convertible |
| Saxon VI and `uk_tech` 6a, routes French | Not convertible |
| Saxon VI, only boulders chosen | As recorded |
| `30`, `30 m` and `18.29` to feet | 98, 98, 60 |
| `30`, `30 m` to metres; `50 ft` to feet | `null` |
| `50 ft` and `50'` to metres | 15.2 |
| `0.1` to feet | `null`, because it would be 0 |
| A made-up text of any kind, in `random_text.rs` | No crash, and a converted range is never in the wrong order |

`random_text.rs` already creates grades and lengths, so it also calls the two new functions.

**App** (steps 2 and 3, Angular):

| Case | Expected |
|---|---|
| Nothing stored; stored values; an unknown value; a plugin that fails | Defaults; the choices; default for this one; defaults and no exception |
| Choosing French, then "As recorded" | Stored; the key is removed |
| Storing fails | The choice applies, and the page says that it was not saved |
| Settings page without `beta-core` | The sentence about it, and the choices still work |
| Each row of the table for [grades](#which-grade-is-shown), short and complete | The texts, also those for screen readers |
| Each row of the table for [lengths](#which-length-is-shown) | The text, the note and "Not confirmed" |
| Longest pitch 30.48 m, in feet | "Longest pitch: 100 ft", "Converted from 30.5 m" |
| A list with a converted grade; without one | The line above it; no line |
| A new choice while a page is open | The page changes without a request |
| All tests of Phase 1d, with nothing chosen | Pass with the same expected texts |

**Browser** (`settings.spec.ts`, with the real WASM package and the files in `fixtures/api/`):

| Case | Expected |
|---|---|
| Choose French and feet, then walk to "Made-up Wall" | 5b – 5c, 5c – 6a, 4a – 4b and 4b – 4c, each with `≈`. "Nobody Graded This" has no grade. |
| On to "Long" | `5.9 YDS ≈ 5b – 5c` and `5.7 YDS ≈ 4b – 4c`. Length 164 ft with the quote "50", and pitch 2 with 98 ft and the quote "30". |
| Reload the page | The same |
| From a climb to the settings, choose UIAA, and back | The climb with UIAA grades, and no second request |
| With French chosen, and the `.wasm` file blocked | Recorded grades and lengths, and the sentence on the settings page |
| A window of 320 pixels with the range `7+/8- – 8-` | The name has at least 45% of the row, and nothing is cut off |
| Settings with the keyboard only | Tab reaches each group, the arrow keys change the choice |
| Heights of links, buttons and labels | At least 44 pixels |

### Verification Plan

Use the database of [Phase 1d](phase-1d-area-and-climb-screens.md#verification-plan). Counts come from temporary scripts, which are not committed.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI. `fixtures/api/` has not changed. The build gives no warning about its size. |
| Size of the `.wasm` file | At most 5 KB larger than 64,982 bytes. Write it down. |
| `test:e2e` on Chromium 119 | Passes |
| All list grades of Red River Gorge through `showGrade` with French and Font | 3,272 converted, 5 not convertible (`3rd`, `4th`), 41 without a grade |
| The same with YDS and V scale | 1 converted, 5 as recorded because they are already YDS, no other change |
| All lengths, with feet | 1,421 converted, 1 unknown. The 76 that are not whole metres give multiples of 5. |
| "Relay Race" with French | The list has `≈ 6b+ – 7a+` and `+`. The page has 5.10c with `≈ 6b`, 5.11 with `≈ 6b+ – 7a+`, and the note that the grades disagree. |
| Nothing chosen | The area page of "Long Wall" and the page of "Relay Race" look the same as before this phase |
| On the phone: choose French and feet, swipe the app away, start it again | The choice is still there. Going back from the settings leads to the page before. |
| On the phone: open "Long Wall", 61 climbs, with French | Opens without a visible delay |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the settings page and on an area page with French | No failed check |
| The agent [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts can differ. The author explains every difference.

### Notes for later steps

File 26 adds these to the build plan:

| Step | Note |
|---|---|
| 11, region packs | The app already converts grades and lengths itself. If the rules for lists move to the app too, a list can prefer a grade that was recorded in the chosen system. |
| 14, filters | The climber chooses the filter in their own system. The filter must compare rows of the table and not converted texts. |
| 26, user data | The three choices are only on the phone. Decide whether they are synced. |
| 28, dark mode | The settings page and the service exist. |
| Second region | If it has recorded French, UIAA or Font grades, check how often a list converts a grade although one in the chosen system is recorded. |

## Open Questions

None of these block this phase.

*   **More systems:** which step adds the systems that `beta-core` can't read yet, such as British and Ewbank? They matter once the app covers regions that use them.
