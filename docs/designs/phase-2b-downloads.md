# Phase 2b: Downloads

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-31
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

This design lets a climber save an area with its photos on the phone and use it without a network. It covers step 12 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise): [O1 and O2](../FEATURES.md#32-offline), without map tiles, which come with step 13.

The page of an area gets a button to download it. The app shows the size of the photos before it loads them. After that, the pages of everything in this area come from the phone. A new page lists the downloads, and updates and deletes them.

**What exists today:** the server sends an area as a [pack](phase-2a-region-packs.md#the-format-of-a-pack), and the photos in it as separate [images](phase-2a-region-packs.md#copies-of-the-photos). The WebAssembly (WASM) package `beta-pack` reads a pack and gives the same answers as the server. The app uses neither of them. It asks the server for each page, and keeps the answers in memory for 5 minutes.

To try it, with a phone or an emulator, from `app/`:

```sh
npm run server            # in one terminal
npm run build             # in another one
npm run android:run
adb reverse tcp:3000 tcp:3000
```

Open Vermont in the app, tap "Download this area", and confirm. Then stop the server, turn on airplane mode, and start the app again.

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack, inside, reader, copy, old ID | As in [Phase 2a](phase-2a-region-packs.md#overview) |
| Image | The file of a copy, on the server or on the phone |
| Download | An area that is saved on the phone: its pack, a description of it, and its images |
| Complete | All images of a download are on the phone. An incomplete download has the whole pack, but not all images. |
| Plugin | A Capacitor package that gives the app access to a function of the phone |

Steps 1 to 5 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-31:**

*   **The pages of a downloaded area always come from the download,** also with a network. So a climber sees at home what will be there at the crag.
*   **A download is updated by a tap.** Every page from a download shows its date, and after 30 days a warning.
*   **A link that leads out of a download stays as it is.** Without a network, the page then says that it is not in the downloads, and links to them.
*   **Downloads can overlap.** Each stays on its own, and a page comes from the newest one that has it.

**Smaller decisions in this document:**

*   [Only the Android app has downloads](#alternative-c-downloads-in-the-browser-too), and not the page in a browser.
*   [One download runs at a time](#downloading), and only while the app runs.
*   [Downloads are not in the backup of Android](#the-backup-of-android).
*   Lists [don't prefer a recorded grade yet](#non-goals), although the build plan allows it from this step on.

## The Problem

At a crag without a network, the app shows only "Can't reach the server". The server can already send all that is needed. What is missing is the part on the phone: loading it, storing it so that nothing is lost or half there, and using it for the pages.

### What can go wrong

*   **A climber believes that an area is saved, but a part is missing,** and notices it at the crag.
*   **The connection ends or the app is closed during a download,** or the storage is full.
*   **The app shows an old hazard or closure as if it were current.**
*   **After an update of the app, it can't read the downloads any more.**
*   **Downloads fill the phone,** and nobody sees which one is large. Or files stay that no download needs.
*   **Android backs up the downloads** to the account of the climber, or stops the backup of the app because of them.

## Goals

1.  **In airplane mode, every area, climb and photo inside a complete download opens,** with the same content, warnings and credits as online at the time of the download.
2.  **The app shows the size of the photos before it loads them,** and the size of each download afterwards.
3.  **An interrupted download loses nothing that was loaded,** and the app shows that it is not complete. "Continue" loads only what is missing.
4.  **An update never leaves less than before.** Until the new pack is stored completely, the old one is used.
5.  **Every page from a download shows its age.**
6.  **Deleting a download frees its storage,** except for images that another download needs.
7.  **The start of the app does not get slower,** and the second WASM package is loaded only for a download.
8.  **The backup of the settings keeps working,** however large the downloads are.

## Non-Goals

*   **Map tiles** (step 13) and **search** (step 14).
*   **Updates without a tap, and loading only what changed** ([O3](../FEATURES.md#32-offline), step 29). Images that are already there are not loaded again.
*   **Downloads that go on after the app was closed.** This would need a service of Android with a notification.
*   **The free storage of the phone.** No official plugin that the app has gives it. If the storage is full, [the app says so](#when-something-fails).
*   **Sharper photos while online.** Inside a download, the viewer has only the copy with at most 1920 pixels.
*   **Preferring a grade that was recorded in the chosen system.** It would change `beta-core` and also the pages online. Today it would matter for at most 2 of 3,356 climbs: those with a UIAA grade in OSM. The [note](#notes-for-later-steps) stays for a region with more of them.
*   **Changes of the server or of the format of a pack.** Neither is necessary.

## Technical Plan (Architecture)

```text
 Pages: area, climb, photo                       Page "Downloads", button on the area page
        |  the same requests as today                       |  start, update, delete
        v                                                   v
 Server (service) -- "area X" --> answerFromDownload --> Downloads (service)
        |                          |        |               |          |
        |            not in a      |        | in one:       |          |
        |            download      v        v               v          v
        |                    keepAnswers   PackReaders     DeviceFiles (service)
        |                          |       (WASM, loaded    |
        |                          v        when needed)    v
        +--- packs and images --> server on the computer   files on the phone
```

### Where an answer comes from

The pages don't change how they ask. Between the service `Server` and the network there is already an interceptor, a function that sees every request: it keeps answers for 5 minutes. A second one, `answerFromDownload`, comes before it:

1.  It finds the newest download that has the ID of the area or climb, or the name of the photo. Old IDs count too.
2.  If there is one, the reader answers from its pack. The network is not used.
3.  If there is none, or the reader has no answer, the request goes on as today.

*   **A page from a download has a header in its answer** with the date of the download. The page reads the date from there, so it always describes the content that is on the screen, also if a download ends or is deleted at this moment.
*   **The app keeps only one pack in memory,** the last one that was used. Kentucky needs [15 MB](../research/osm-openbeta-data-coverage.md#packs). Once a pack is in memory, its answers come at once, so the back button still leads to the old position in a list.
*   **The answers kept for 5 minutes stay for pages that come from the server.** The build plan says that they are no offline storage: they aren't one now either, and answers from a download are never kept there.
*   **The page of an area above,** such as "USA", comes from the server, because it is [only partly in the pack](phase-2a-region-packs.md#what-is-in-a-pack).

### Files on the phone

```text
downloads/
├── images/<name>            each image once, for all downloads
└── <ID of the area>/
    ├── info.json            describes the download
    └── pack-<time>.json     the text from the server, unchanged
```

*   **`info.json` makes a download exist.** It names the file of the pack. An update first stores a new pack under a new name, and then replaces `info.json`. So at each moment, one whole version is there.
*   **A file gets its name only once it is complete.** It is first written with the ending `.part` and then renamed. An image is named after its content, so a file with this name is always the right one.
*   **What is inside is listed in `info.json`** ([format](#the-file-infojson)). So the app finds the download for an ID without reading each pack. For Kentucky this is about 0.2 MB.
*   **Whether a download is complete is never stored.** The app compares the list of images with the files that are there.
*   **Cleaning up:** after the start of the app, after a download, and after deleting, the app removes files that no `info.json` names. It never does this while a download runs.

The folder is `Directory.LibraryNoCloud` of the plugin. On Android these are the internal files of the app, which no other app can read. They stay until the climber deletes them, the app, or its data. On iOS it is the folder that iCloud leaves out.

### Downloading

1.  **Load the pack.** It is at most [1.7 MB](phase-2a-region-packs.md#the-requests) compressed. The author decided in Phase 2a that there is no separate request for the size.
2.  **Read it with the reader,** which says what is inside and which images it needs. A pack that can't be read is never stored.
3.  **Ask the climber,** with the number and size of the images that are not on the phone yet. An update without new images does not ask.
4.  **Store the pack and `info.json`.** From here on, the pages use it.
5.  **Load the images one after the other.** Each one must have the size and the SHA-256 value that the pack and its name say. Then it is stored.
6.  **Clean up.**

*   **"Cancel"** before step 4 leaves no trace. Later it keeps what is there, and the download is incomplete, with "Continue" and "Delete".
*   **One download runs at a time.** The buttons of other areas say so.
*   **In the background** the download goes on for as long as Android lets the app run. If Android ends it, "Continue" loads the rest.
*   **A photo without a copy** is in the pack without an image. The page then says that there is no image for it.

### When something fails

| Problem | The app shows | The download |
|---|---|---|
| No answer, or no data for 30 s | "Can't reach the server" | Stays as it was. With a stored pack: incomplete. |
| 422 | "This area is too large to download. Choose an area in it." | None |
| 404 for the pack | "The server does not have this area any more" | An old one stays |
| 404 for an image: its photo was [replaced or is gone](phase-2a-region-packs.md#the-requests) | Nothing. The app loads the pack once more and goes on. After a second 404: "The photos changed during the download. Try again." | Incomplete |
| Wrong size or SHA-256 value | "A photo arrived damaged" | Incomplete |
| A file can't be written | "Could not save the download. The storage may be full." | Stays as it was, or incomplete |
| Any other status | "The server has a problem" | Stays as it was, or incomplete |
| The pack has [another format](phase-2a-region-packs.md#if-the-app-and-the-server-have-different-versions) than the app, or is damaged | On the page "Downloads": "This version of the app can't read this download. Update it." | Stays, but pages don't use it |

**Another format** can only happen after an update of the app. `info.json` has the number of the format, so the page "Downloads" shows the problem before the climber is at the crag, without opening each pack.

### What the climber sees

**On the page of an area,** below its name and warnings:

| State | Shown |
|---|---|
| Not downloaded | "Download this area" |
| Loading the pack | "Checking the size…" and "Cancel" |
| Asking | "4 photos, 7.1 MB. Everything else is already loaded." with "Download" and "Cancel" |
| Loading images | "2.5 of 7.1 MB" as text and as a bar, and "Cancel" |
| Incomplete | "Download not complete: 2 photos are missing", and "Continue" |
| Complete | A link to the page "Downloads" |
| Inside a larger download | As "Not downloaded", because it can be downloaded on its own too |

**On each page from a download,** also of a climb and a photo: "From your download of 31 Dec 2026". After 30 days it is a warning: "This download is 34 days old. Hazards and closures may have changed since then." Both have a link to the page "Downloads".

**The page "Downloads"** has its own link at the top of every page. It lists each download with its name, the number of climbs, the date, the size, and its state, and has "Update" or "Continue", and "Delete". "Delete" asks once more. The sum at the end counts each image once. If there is none, it explains how to download an area. Areas come from open data, so this page has the attribution too.

**Without a network:**

*   The start page says "Can't reach the server" and lists the downloads below.
*   Any other page that is not in a download says: "Can't reach the server. This page is not in your downloads.", with "Try again" and a link to the downloads.

### The backup of Android

Android saves the files of an app in the account of its user, up to 25 MB. With [more than that](#what-we-have-already-tried), it saves **nothing** of the app, so the settings would be lost too. Two files with rules leave out `downloads/`: one for Android 12 and newer, and one for older versions. A new phone then has the settings, and the climber downloads the areas again.

### What we have already tried

On 2026-12-31, with a temporary app on an emulator with Android API 37 and WebView 145, and the development database:

| What | Result |
|---|---|
| The plugins [`@capacitor/filesystem`](https://capacitorjs.com/docs/apis/filesystem) 9.0.0 and `@capacitor/file-transfer` 3.0.2 with our Android project | The app builds and runs |
| Writing the pack of Kentucky, 3.4 MB | 0.6 to 1.4 s |
| Reading it through the plugin; through its local address with `fetch` | 350 to 560 ms; 35 to 89 ms. Both give the same text. |
| Reading the pack of Vermont, 0.05 MB | 6 to 9 ms |
| The reader in the WebView, for Kentucky | 84 ms |
| Renaming over a file that exists | Works |
| Each of the 4 images of Vermont: loading, checking the SHA-256 value, and writing it through the plugin | 72 to 260 ms. All values fit. |
| Showing a stored image with `crossorigin="anonymous"` | Works, in 23 to 39 ms |
| A local address without a file | 404 |
| A page that asks the server each second, after the home button | Goes on, for the 12 s of the trial |
| Backup with 5 MB more than the images; with 46 MB; with 46 MB and the rules | 22.8 MB saved; "Size quota exceeded", nothing saved; 0.2 MB saved |
| `CapacitorCustomPlatform` in Chromium, with the browser version of the plugin | The page counts as an app. Writing, renaming, reading and showing an image work, so the [browser tests](#how-it-is-tested) can use real downloads. |

**Not tried:**

*   **A real phone.** None was connected. [Step 5](#order-of-work) does it.
*   **The backup rules for Android 11 and older.** The emulator is newer.
*   **A longer time in the background.** Android can stop an app after some minutes.
*   **A full storage.**

### How it is tested

| Kind | What it checks |
|---|---|
| Rust and WASM | What the reader says about the content of a pack |
| Angular | Each service with stand-ins for the files, the reader and the server |
| Browser | The whole way in Chromium with the production build, the real WASM package and `fixtures/api/pack.json`: download, stop the server, open every page, update, and delete. The page [counts as the Android app](#the-browser-tests). |
| By hand | On the phone: airplane mode, closing the app during a download, and the backup |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A climber ignores the age of a download, and does not see a new hazard, although the phone has a network | Not detected | Accepted by the author: the date is on every page, and the warning after 30 days |
| A deleted or replaced photo stays on the phone | Certain | It changes with the next update. As decided in [Phase 2a](phase-2a-region-packs.md#risks--mitigations). |
| The date of the phone is wrong, so the age is wrong too | A date in the future is shown, but never gives a warning | Accepted |
| The climber goes to another app, and Android stops the download | The download is incomplete, and the app says so at each place where it is listed | "Continue" |
| Two large downloads are used in turns, so each change reads a pack again | The change takes about 0.1 s for Kentucky. The position in a list can then be lost. | Accepted: rare |
| A file is damaged on the phone later | A pack: the reader fails, and the page "Downloads" says so. An image: "This photo could not be loaded." | Update, or delete and download again |
| The new plugin makes the app larger or slower to start | The [Verification Plan](#verification-plan) compares both | Ask the author if a limit is missed |
| The browser version of the plugin behaves differently than that of Android | The check on the phone | The browser tests check our code and not the plugin |
| A pack contains the name of an image that leads out of the folder | The reader leaves out each name that is not 64 hexadecimal digits with a known ending | The files are internal to the app |

## Alternatives Considered

### Alternative A: The server first, and the download without a network

*   **Pros**: A new hazard is visible at once if there is a network.
*   **Cons**: With a weak network, each page waits. At home, nobody sees what the download has.
*   **Reason for Rejection**: Decided by the author. The date on each page makes the difference visible.

### Alternative B: The pages ask the downloads themselves

*   **Pros**: No hidden step between a page and the network.
*   **Cons**: Each of the three pages would need a second way to load and to fail.
*   **Reason for Rejection**: The reader gives the same texts as the server, so the interceptor can answer and no page has to know it.

### Alternative C: Downloads in the browser too

*   **Pros**: Easier to try with `npm start`.
*   **Cons**: A browser can delete its storage at any time, which is why the spec [rejects it](../FEATURES.md#platform-delivery). A second way to store files would need its own code and tests.
*   **Reason for Rejection**: The web page is for desktops with a network. The browser tests can still use downloads, see [above](#what-we-have-already-tried).

### Alternative D: The plugin `@capacitor/file-transfer` loads the images

*   **Pros**: The images don't go through the WebView. In the trial, it needed 55 to 99 ms for each image, and our way 72 to 260 ms.
*   **Cons**: One more plugin. The app would have to read each file again to check its SHA-256 value.
*   **Reason for Rejection**: Loading over a mobile network takes much longer than either.

### Alternative E: One file with the list of all downloads

*   **Pros**: One file to read at the start.
*   **Cons**: Every change writes the descriptions of all downloads again, and one damaged file loses all of them.
*   **Reason for Rejection**: Goal 4.

## Detailed Implementation Plan

### Order of work

1.  **The reader says what a pack contains, and the app has the package** (files 1 to 7). `check:rust`, `wasm`, `test:wasm`, `test`, `build` and `test:e2e` pass.
2.  **Storing and loading** (files 8 to 17). Nothing is visible yet. `lint`, `test`, `build` and `android:apk` pass.
3.  **Pages from downloads** (files 18 to 27). `lint`, `test`, `build` and `test:e2e` pass.
4.  **The page "Downloads", and the button** (files 28 to 38). The same checks pass, with the new browser tests, also on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
5.  **Phone and documentation** (files 39 to 47): the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them.

**New dependency:** `@capacitor/filesystem` `~9.0.0` (MIT), the official plugin of Capacitor. It brings `@capacitor/synapse`, and `ionfilesystem-android` in the Android app.

### Target Files to Create/Modify

#### Step 1: The content of a pack

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-pack/src/reader.rs` | Modify | [`contents`](#what-the-reader-says-about-a-pack), with unit tests |
| 2 | `crates/beta-pack/src/boundary.rs` | Modify | `PackReader.contents()` |
| 3 | `app/wasm-tests/pack.test.mjs` | Modify | The contents of `fixtures/api/pack.json` |
| 4 | `app/package.json` | Modify | `prebuild`, `prestart` and `pretest` build both packages |
| 5 | `app/angular.json` | Modify | `*.wasm` of `src/wasm/beta-pack` goes to `wasm/`. The license notice of the grade tables is already there, with the same text for both packages. |
| 6 | `app/scripts/build-wasm.mjs` | Modify | The comment about the license notice |
| 7 | `app/e2e/wasm-loads.spec.ts` | Modify | Both `.wasm` files are in the build, and the start of the app does not load the second one |

#### Step 2: Storing and loading

| # | File | Action | What |
|---|---|---|---|
| 8 | `app/package.json`, `app/package-lock.json` | Modify | `@capacitor/filesystem` |
| 9 | `app/android/capacitor.settings.gradle`, `app/android/app/capacitor.build.gradle` | Modify | Changed by `npx cap sync android` |
| 10 | `app/android/app/src/main/res/xml/data_extraction_rules.xml`, `backup_rules.xml` | Create | [The rules for the backup](#rules-for-the-backup) |
| 11 | `app/android/app/src/main/AndroidManifest.xml` | Modify | Names both |
| 12 | `app/src/app/core/pack-reader.ts`, `pack-reader.spec.ts` | Create | [`PackReaders`](#the-services): the only file that imports the package `beta-pack` |
| 13 | `app/eslint.config.js` | Modify | Allows this import only there, and that of `beta-core` only in `beta-core.ts` |
| 14 | `app/src/app/core/device-files.ts`, `device-files.spec.ts` | Create | [`DeviceFiles`](#the-services): the only file that uses the plugin |
| 15 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | [`pack` and `image`](#requests), whose answers are never kept |
| 16 | `app/src/app/core/downloads.ts`, `downloads.spec.ts` | Create | [`Downloads`](#the-services) |
| 17 | `app/src/app/testing.ts` | Modify | Stand-ins for `DeviceFiles` and the reader |

#### Step 3: Pages from downloads

| # | File | Action | What |
|---|---|---|---|
| 18 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | Each request for an area, climb or photo [says what it asks for](#requests) |
| 19 | `app/src/app/core/download-answers.ts`, `download-answers.spec.ts` | Create | [`answerFromDownload`](#requests) |
| 20 | `app/src/app/app.config.ts` | Modify | The interceptor, before `keepAnswers`. Reads the downloads at the start, without waiting for them. |
| 21 | `app/src/app/core/api-types.ts` | Modify | `images` can be empty |
| 22 | `app/src/app/shared/photo-preview.ts`, `photo-preview.spec.ts` | Modify | Without an image: "There is no image of this photo in your download.", with the credit and the link to the viewer |
| 23 | `app/src/app/pages/view.ts`, `view.spec.ts`, `photo.ts`, `photo.html`, `photo.spec.ts` | Modify | `chooseImage` gives `undefined` for an empty list. The viewer shows the same text and the list of climbs. |
| 24 | `app/src/app/shared/download-note.ts`, `download-note.spec.ts` | Create | [The date and the warning](#what-the-climber-sees), from the header of the answer |
| 25 | `app/src/app/pages/area.*`, `climb.*`, `photo.*` | Modify | The note: below the warnings, and in the viewer below the credit |
| 26 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts` | Modify | [The text without a network](#what-the-climber-sees), only in the app |
| 27 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | `sizeText`: 1 MB is 1,000,000 bytes, with one digit after the point, and "less than 0.1 MB" |

#### Step 4: The page and the button

| # | File | Action | What |
|---|---|---|---|
| 28 | `app/src/app/shared/download-area.ts`, `download-area.spec.ts` | Create | [The button and its states](#what-the-climber-sees) |
| 29 | `app/src/app/pages/area.ts`, `area.html`, `area.spec.ts` | Modify | Shows it, only in the app |
| 30 | `app/src/app/shared/download-row.ts`, `download-row.spec.ts` | Create | A download in a list, with a link to its area |
| 31 | `app/src/app/shared/download-progress.ts`, `download-progress.spec.ts` | Create | The question, the bar and the problem. The button and the page "Downloads" use it. |
| 32 | `app/src/app/pages/downloads.ts`, `downloads.html`, `downloads.scss`, `downloads.spec.ts` | Create | [The page](#what-the-climber-sees) |
| 33 | `app/src/app/app.routes.ts` | Modify | `/downloads` |
| 34 | `app/src/app/app.html`, `app.ts`, `app.scss`, `app.spec.ts` | Modify | The link at the top, only in the app |
| 35 | `app/src/app/pages/start.ts`, `start.spec.ts` | Modify | The list of downloads without a network |
| 36 | `app/e2e/device.ts` | Create | [The page counts as the app](#the-browser-tests) |
| 37 | `app/e2e/server.ts` | Modify | Answers `/v1/packs/` with `fixtures/api/pack.json`, and `/v1/images/` with images made for the test. It can be "stopped". |
| 38 | `app/e2e/downloads.spec.ts` | Create | The [cases for the browser](#test-cases) |

#### Step 5: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 39 | [`README.md`](../../README.md) | Modify | The status, `npm run wasm` and the commands that build both packages, and downloads in the check on Android |
| 40 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, and which commands build which package |
| 41 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3.2](../FEATURES.md#32-offline): O1 without map tiles and O2 work. [§4](../FEATURES.md#4-architecture-overview): the files on the phone. [§5](../FEATURES.md#5-core-data-model-sketch): the four decisions of the author. |
| 42 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 12 with a link in place of its notes, and the [notes for later steps](#notes-for-later-steps) |
| 43 | [1d](phase-1d-area-and-climb-screens.md#loading-errors-and-going-back), [1f](phase-1f-topo-viewer.md#notes-for-later-steps) and [2a](phase-2a-region-packs.md#notes-for-later-steps) | Modify | Links to this design where they say that step 12 decides |
| 44 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements on the phone |
| 45 | `.claude/rules/angular.md` | Modify | Downloads work. Only `PackReaders` imports `beta-pack`, and only `DeviceFiles` uses the plugin and reads local addresses. An answer can come from a download. `images` can be empty. |
| 46 | `.claude/rules/data-licensing.md` | Modify | The app also loads copies from our server, and stores them only together with the pack that has their credit |
| 47 | `.claude/skills/build-wasm/SKILL.md`, [`.claude/agents/wasm-boundary-reviewer.md`](../../.claude/agents/wasm-boundary-reviewer.md) | Modify | The app uses both packages. `contents` is a part of the interface. |

### Component details

#### What the reader says about a pack

```rust
// reader.rs
/// What the app must know about a pack without opening it again, as JSON.
#[derive(Serialize)]
struct Contents<'a> {
    format: u64,
    license: License,
    attribution: [Attribution; 2],
    /// The chosen area. The app may have asked with an old ID.
    area: Uuid,
    name: Option<&'a str>,
    area_count: usize,
    climb_count: usize,
    /// Everything that `area` and `route` answer for, also old IDs. Sorted.
    ids: Vec<Uuid>,
    /// Everything that `photo` answers for. Sorted.
    photos: Vec<&'a str>,
    /// Each file once, also if two photos have the same content. Sorted by name.
    images: Vec<ContentImage<'a>>,
}
struct ContentImage<'a> { name: &'a str, bytes: u32 }

impl Reader {
    pub fn contents(&self) -> Option<String>;
}
```

*   `name` is the name that the page of the area shows. The counts include the chosen area.
*   **An image counts only if its name is 64 hexadecimal digits in lower case with `.jpg`, `.png` or `.webp`,** because the app uses it as the name of a file.
*   `Reader` must keep `area` and the copies, which it drops today.
*   As everywhere in this crate, maps and sets are made with `collect.rs`, which keeps the package small.

#### The file `info.json`

```json
{
  "version": 1,
  "downloaded_at": "2026-12-31T21:35:00.000Z",
  "pack": "pack-1798752921729.json",
  "pack_bytes": 50917,
  "contents": { "format": 1, "area": "…", "name": "Vermont", "area_count": 10, "climb_count": 38, "ids": [], "photos": [], "images": [] }
}
```

*   `contents` is the answer of the reader, unchanged, with its license and attribution.
*   `downloaded_at` is the time at which the pack arrived, from the clock of the phone.
*   **If `info.json` can't be read,** or has another `version`, the download is listed as one that can't be read. The name of the folder is the ID of the area, so "Update" still works.
*   **`PACK_FORMAT`** in `downloads.ts` is the number that this app reads. A test compares it with `fixtures/api/pack.json`, which the test of the server writes, so it can't be forgotten.

#### The services

```ts
// pack-reader.ts
export type Asked = { readonly kind: 'area' | 'route' | 'photo'; readonly id: string };
/** `read` throws `other format: …` or `damaged: …`, or if the package can't be loaded. */
@Service() export class PackReaders {
  /** Loads the package with the first call. The caller must call `free()`. */
  read(pack: string, images: string): Promise<PackReaderApi>;
}

// device-files.ts
@Service() export class DeviceFiles {
  /** Only in the app. Otherwise nothing else may be called. */
  readonly isAvailable: boolean;
  /** Empty if the folder does not exist. */
  list(folder: string): Promise<readonly { name: string; isFolder: boolean }[]>;
  /** Through the local address, which is ten times faster than the plugin. */
  readText(path: string): Promise<string>;
  /** Writes `<path>.part` and renames it. */
  writeText(path: string, text: string): Promise<void>;
  writeBlob(path: string, blob: Blob): Promise<void>;
  /** No error if it does not exist. */
  remove(path: string): Promise<void>;
  /** The address of a folder for `<img>`, with `/` at the end. */
  address(folder: string): Promise<string>;
}

// downloads.ts
export interface Download {
  readonly area: string;
  /** `undefined` if `info.json` can't be read. */
  readonly info: DownloadInfo | undefined;
  readonly state: 'complete' | 'incomplete' | 'unreadable';
  readonly missing: { readonly count: number; readonly bytes: number };
}
export type Activity =
  | { readonly step: 'checking'; readonly area: string }
  | { readonly step: 'asking'; readonly area: string; readonly count: number; readonly bytes: number }
  | { readonly step: 'loading'; readonly area: string; readonly done: number; readonly bytes: number };

@Service() export class Downloads {
  readonly isAvailable: boolean;
  /** The newest first. */
  readonly list: Signal<readonly Download[]>;
  /** Each image once. */
  readonly totalBytes: Signal<number>;
  readonly activity: Signal<Activity | null>;
  readonly problem: Signal<{ readonly area: string; readonly text: string } | null>;
  /** Reads what is on the phone, and cleans up. Never throws. Call it once. */
  load(): Promise<void>;
  /** For a new download and for an update. Does nothing while another one runs. */
  start(area: string): Promise<void>;
  /** The answer to the question. */
  confirm(): void;
  cancel(): void;
  /** Loads the missing images. */
  resume(area: string): Promise<void>;
  remove(area: string): Promise<void>;
  /** Not a promise if the pack is in memory. `undefined` if no download has it. */
  answer(asked: Asked): Found | undefined | Promise<Found | undefined>;
}
interface Found { readonly body: unknown; readonly downloadedAt: string }
```

*   **`answer` waits for `load`,** because the first page can ask before the list is known. IDs are compared in lower case.
*   **If the newest download can't be read,** `answer` tries the next one that has the ID, and marks the first one as `unreadable` until the app starts again.
*   **The pack in memory** is freed before another one is read, and when its download is updated or deleted.
*   **`remove`** deletes `info.json` first, then the folder, and then the images that no other download names.
*   **Tests** give `DeviceFiles` a made-up plugin, and `Downloads` a made-up `DeviceFiles` that stores files in memory.

#### Requests

```ts
// server.ts
/** What a request asks for. A download can answer it. */
export const ASKED = new HttpContextToken<Asked | null>(() => null);
/** Packs and images are large, and stored in files. */
const IS_KEPT = new HttpContextToken<boolean>(() => true);

/** Fails if no data arrives for 30 s. `progress` gets the number of bytes. */
pack(area: string): Observable<string>;
image(name: string, progress: (bytes: number) => void): Observable<Blob>;

// download-answers.ts
export const DOWNLOADED_AT = 'beta-downloaded-at';
export const answerFromDownload: HttpInterceptorFn;
```

*   `httpResource` accepts a `context`, and gives the headers of the answer as a signal, so the pages keep their code.
*   `pack` and `image` use `reportProgress` and the operator `timeout({ each: 30_000 })`. The limit of 10 s for a whole answer stays for pages only: an image can need minutes with a weak network.
*   `keepAnswers` skips requests with `IS_KEPT` set to `false`.

#### Rules for the backup

```xml
<!-- data_extraction_rules.xml, for Android 12 and newer: android:dataExtractionRules -->
<data-extraction-rules>
    <cloud-backup><exclude domain="file" path="downloads/" /></cloud-backup>
    <device-transfer><exclude domain="file" path="downloads/" /></device-transfer>
</data-extraction-rules>

<!-- backup_rules.xml, for older versions: android:fullBackupContent -->
<full-backup-content><exclude domain="file" path="downloads/" /></full-backup-content>
```

Each file starts with a comment that says why.

#### The browser tests

`device.ts` runs before the app and sets `window.CapacitorCustomPlatform = { name: 'android' }`. Capacitor then says that the page is an app, but uses the browser version of each plugin, which stores files in IndexedDB. The local address of a file is then a path of the test server, starting with `/LIBRARY_NO_CLOUD/`. `device.ts` answers these requests with the content from IndexedDB, or with 404. The browser version gives the length of the Base64 text as the size of a file, so our code must not use the sizes from `readdir`.

The made-up copies in `pack.json` have the SHA-256 values of short texts as names, which are no images. `server.ts` therefore makes two small images, and puts their names and sizes into the pack that it sends.

### Test cases

**The reader** (step 1):

| Case | Expected |
|---|---|
| `fixtures/api/pack.json` | The area, its name, the counts, all IDs inside with the old ones, 2 photos and 2 images |
| Each ID and each photo of `contents` | The reader has an answer |
| Two photos with the same copy; a photo without a copy | One image; none |
| `../x.jpg`, a name with 63 digits, `<64 digits>.svg` | Not in `images` |
| A photo without a complete credit | Not in `photos` |
| An area without a name | `null` |

**Files and downloads** (step 2):

| Case | Expected |
|---|---|
| A new download with 2 images, confirmed | `info.json`, the pack and 2 images. The state is `complete`. No `.part`. |
| "Cancel" while the pack is loaded; at the question; after the first image | Nothing on the phone; nothing; incomplete with 1 missing image |
| "Continue" | Only the missing image is requested |
| Start of the app with an incomplete download | It is listed as incomplete, and nothing is loaded |
| Update without new images; with one new image | No question, and a new date; the question has the size of this image only |
| Update that fails while the pack is loaded, or is written | The old download still answers |
| The app ends between the new pack and the new `info.json` | The next start uses the old pack, and removes the new one |
| 404 for an image, once; twice | The pack is loaded again and the download becomes complete; the message |
| Another size, or another SHA-256 value | The message, and no file |
| 422, 404 and 500 for the pack; no data for 30 s | The [messages](#when-something-fails) |
| Writing fails | The message about the storage |
| Two downloads share an image, and one is deleted | The image stays. `totalBytes` counts it once. |
| A damaged `info.json`; another `version`; another `format` | `unreadable`. "Update" repairs it. |
| Files that nothing names, at the start; the same while a download runs | Removed; not touched |
| `start` for a second area while one is loading | Nothing happens |
| `PACK_FORMAT` and `fixtures/api/pack.json` | The same number |

**Answers** (step 3):

| Case | Expected |
|---|---|
| An area, a climb and a photo inside; an old ID; an ID in capital letters | From the download, without a request |
| An ID of an area above; the ID of a climb as an area | A request to the server |
| Two downloads with the same climb | The answer and the date of the newest one |
| The newest one has a damaged pack | The answer of the other one |
| The pack is in memory | The answer is there at once, without a promise |
| Not in the app | Never asks `DeviceFiles` |
| The note after 0, 29 and 30 days, and with a date in the future | The date; the date; the warning; the date |
| A photo without an image, in the preview and in the viewer | The text, the credit, and the list of climbs |
| No network, on the start page; on a climb; the same in a browser | The list of downloads; the text with the link; as today |

**Browser** (step 4, `downloads.spec.ts`):

| Case | Expected |
|---|---|
| Download the made-up area, stop the server, load the app again, and walk from "Downloads" to a climb and its photo | Every page has its content, its credit and the date. The images are visible. No request reaches the server or Wikimedia. |
| Go back in a long list from a download | The old position |
| A link to an area above, with the server stopped | The text and the link to the downloads. "Try again" works once the server runs. |
| Stop the server after the first image, then start it and tap "Continue" | Incomplete, then complete |
| Delete, and load the app again | The list is empty, and the area comes from the server |
| The page "Downloads" with a window of 320 × 568 pixels, and with the keyboard only | No text is cut off. Every link and button is at least 44 pixels high and can be reached. The focus is never lost after "Delete". |
| In a browser that does not count as the app | No link and no button. `/downloads` says that downloads need the Android app. |

### Verification Plan

Start with the database of [Phase 2a](phase-2a-region-packs.md#verification-plan), without deleting it.

| Check | Expected result |
|---|---|
| `check:rust`, `coverage:rust`, `wasm`, `test:wasm`, `test:db`, `lint`, `test`, `build`, `test:e2e` | Pass, also in CI |
| `test:e2e` on Chromium 119 | Passes |
| Size of the package `beta-pack` | At most 10 KB more than 535,826 bytes |
| Size of the JavaScript that the start of the app loads | At most 15 KB more than before this phase, not compressed |
| Size of the APK | At most 2 MB more |
| On the phone, `adb shell am start -W`, 5 times each, before this phase and at its end with two downloads | The median of `TotalTime` is at most 50 ms longer |
| On the phone: download Vermont | The question says 4 photos and 7.1 MB. The page "Downloads" shows 7.1 MB, and 38 climbs. |
| Airplane mode, swipe the app away, and start it again | The start page lists Vermont. "The Box" has two photos with lines and credits, and the date. |
| In airplane mode: open "USA" from the path of Vermont | The text about the downloads |
| Download Kentucky, and open "Long Wall" in airplane mode | The first page appears after at most 500 ms, and the next ones at once. Going back leads to the old position in the list. |
| Start the download of Vermont, and swipe the app away after the first image | After the next start: incomplete. "Continue" loads the rest. |
| The same, but with the home button, and back after 2 minutes | Complete, or incomplete with "Continue". Note which one. |
| Delete both | `adb shell run-as dev.local.betabank ls -R files/downloads` shows no file |
| Set the date of the phone forward by 31 days | The warning on each page of the download |
| Backup with more than 25 MB in `downloads/`, with [`bmgr`](https://developer.android.com/identity/data/testingbackup) and the local transport, on the emulator | Success, with less than 1 MB |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the page "Downloads" and on the page of an area | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts and sizes can differ. The author explains every difference.

### Notes for later steps

File 42 adds these to the build plan:

| Step | Note |
|---|---|
| 13, map | The tiles of an area are one more file in the folder of its download, and `info.json` names it. Its size belongs to the question before the download. |
| 14, search | The index can be a file in the folder of a download, named in `info.json`. Overlapping downloads have the same climb twice: show it once. |
| 15, offline audit | The start page without a network waits up to 10 s for the server if the network is weak, and only then lists the downloads. |
| 16, ticks | The backup of Android leaves out only `downloads/`. The database of the climber must stay in it, and below 25 MB. |
| 25, accounts | The released app loads packs and images over HTTPS from the real server |
| 29, deltas | Updates without a tap, and loading only what changed |
| Each new region | If it has recorded French, UIAA or Font grades, decide whether lists prefer the recorded one. Offline and online use the same rule in `beta-core`. |
| iOS | `LibraryNoCloud` is not in the backup of iCloud. Try it. |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
