# Phase 2b: Downloads

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-31
*   **Last updated:** 2027-01-02

--------------------------------------------------------------------------------

## Overview

This design lets a climber save an area with its photos on the phone and use it without a network. It covers step 12 of the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise): [O1 and O2](../FEATURES.md#32-offline), without map tiles, which come with step 13.

The page of an area gets a button to download it. The app shows the size of the photos before it loads them. After that, the pages of everything in this area come from the phone. On a new page, the climber sees, updates and deletes the downloads.

**What exists today:** the app is an Angular app that runs in the WebView of [Capacitor](https://capacitorjs.com/docs), which is the browser inside an Android app. The same code also runs as a page in a normal browser. The app asks the server for each page, keeps the answers in memory for 5 minutes, and loads the photos directly from Wikimedia Commons. It has one WebAssembly (WASM) package, made from the Rust crate `beta-core`, which converts grades and lengths.

The server can also send an area as a [pack](phase-2a-region-packs.md#the-format-of-a-pack), and copies of its photos as separate [images](phase-2a-region-packs.md#copies-of-the-photos). A second WASM package, `beta-pack`, reads a pack and answers in the same JSON format as the server. The app uses none of these three yet.

To try it, with a phone or an emulator, and with both regions imported as in [Phase 2a](phase-2a-region-packs.md#overview), from `app/`:

```sh
npm run db:start
npm run server                  # in one terminal
npm run build                   # in another one
adb reverse tcp:3000 tcp:3000
npm run android:run
```

Open Vermont in the app, tap "Download this area", and confirm. Then stop the server, turn on airplane mode, and start the app again.

**Words in this document:**

| Word | Meaning |
|---|---|
| Pack, inside, reader, copy, old ID | As in [Phase 2a](phase-2a-region-packs.md#overview) |
| Image | The file of a copy, on the server or on the phone. Its name is the SHA-256 value of its content. |
| Download | An area that is saved on the phone: its pack, a description of it, and its images. Also the process that loads it: a download "runs" or "ends". |
| Complete | All images of a download are on the phone. An incomplete download has the whole pack, but not all images. |
| Plugin | A Capacitor package that gives the app access to a function of the phone |
| Local address | The address under which the WebView can load a file of the phone, as if it came from a server. Capacitor makes it from the path of the file. |
| Recorded grade | A grade as a source has it, in contrast to one that the app [converted](phase-1e-grade-system-and-units.md) |

In the code, a climb is called `route`, as in the addresses of the server.

Steps 1 to 5 are those of [this plan](#order-of-work). Steps from 10 on are those of the [build plan](PLAN-OVERVIEW.md).

**Decided by the author on 2026-12-31:**

*   **The pages of a downloaded area always come from the download,** even with a network. So a climber sees at home what will be there at the crag, and no page waits for a weak network.
*   **A download is updated by a tap.** Every page from a download shows its date, and from day 30 on a warning. Updates without a tap would use mobile data that nobody asked for.
*   **A link that leads out of a download stays as it is.** Without a network, the page then says that it is not in the downloads, and links to them. Marks on such links would stand next to those for hazards, and would be wrong while there is a network.
*   **Downloads can overlap.** Each stays on its own, and a page comes from the newest one that has it. If a larger one replaced the smaller ones, deleting it would take them away too.
*   **An update stores the data first, and then loads the photos.** New hazards count at once.
*   **"Cancel" at the question about the photos changes nothing,** also for an update.

**Smaller decisions in this document:**

*   [Only the Android app has downloads](#alternative-c-downloads-in-the-browser-too), and not the page in a browser.
*   [One download runs at a time](#downloading), and only while the app runs.
*   [Downloads are not in the backup of Android](#the-backup-of-android).
*   The files are stored with the official plugin [`@capacitor/filesystem`](https://capacitorjs.com/docs/apis/filesystem).
*   The answers that the app keeps for 5 minutes [stay](#where-an-answer-comes-from), although the [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise) says to replace them.
*   Lists [don't prefer a recorded grade yet](#non-goals), although the build plan allows it from this step on.

## The Problem

At a crag without a network, the app shows only "Can't reach the server". The server can already send all that is needed. What is missing is the part on the phone: loading it, storing it so that an interruption does not break it, and using it for the pages.

### What can go wrong

*   **A climber believes that an area is saved, but a part is missing,** and notices it at the crag.
*   **The connection ends or the app is closed during a download,** or the storage is full.
*   **The app shows an old hazard or closure as if it were current.**
*   **After an update of the app, it can't read the downloads any more.**
*   **Downloads fill the phone,** and nobody sees which one is large. Or files stay that no download needs.
*   **Android backs up the downloads** to the account of the climber, or stops the backup of the app because of them.

## Goals

1.  **In airplane mode, every area, climb and photo inside a complete download opens,** with the same content, warnings and credits as online at the time of the download. Two things differ: photos are at most 1920 pixels wide, and a photo without a copy has only its credit and its climbs.
2.  **The app shows the size of the photos before it loads them,** and the size of each download afterwards.
3.  **After an interruption, the stored pack and every stored image stay,** and the app shows that the download is not complete. "Continue" loads no image again that is already there.
4.  **A failed update never damages the old pack.** It is used until the new one is stored completely. After that, only a photo that was replaced can be missing until its new image is loaded.
5.  **Every page from a download shows the date of the download.**
6.  **Deleting a download frees its storage,** except for images that another download needs.
7.  **The start of the app gets at most 50 ms slower,** and the second WASM package is loaded only for a download.
8.  **The backup of the settings keeps working,** however large the downloads are.

## Non-Goals

*   **Map tiles** ([step 13](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise), [open question 6](../FEATURES.md#6-open-questions)) and **search** ([step 14](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise)).
*   **Updates without a tap, and loading only what changed** ([O3](../FEATURES.md#32-offline), step 29). Images that are already there are not loaded again.
*   **Downloads that go on after the app was closed.** This would need a service of Android with a notification.
*   **The free storage of the phone.** None of the plugins in the app can read it. If a file can't be written, [the app says that the storage may be full](#when-something-fails).
*   **Sharper photos while online.** Inside a download, the viewer has only the copy with at most 1920 pixels in width.
*   **Preferring a recorded grade.** Lists show one grade for each climb, and convert it if the climber chose another system, even if another source has recorded one in this system. Changing this would change `beta-core` and also the pages online. On 2026-12-31, only 2 of the 3,356 climbs in the development database had a UIAA grade, and none a French or Font grade in OSM. The [note](#notes-for-later-steps) stays for a region with more of them.
*   **Changes of the server or of the format of a pack.** Neither is necessary.

## Technical Plan (Architecture)

```text
 Pages: area, climb, photo                       Page "Downloads", button on the area page
        |  the same requests as today                       |  start, delete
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

The pages load their data as before. Between the service `Server` of the app and the network there is already an interceptor, a function that sees every request: it keeps answers for 5 minutes. A second one, `answerFromDownload`, comes before it:

1.  It finds the newest download that has the ID of the area or climb, or the name of the photo. Old IDs count too.
2.  If there is one, the reader answers from its pack. The network is not used.
3.  If there is none, or the reader has no answer, the request goes on as today.

*   **The images of such an answer have local addresses.** The app gives the reader the local address of the folder with the images, and the reader puts it before the name of each image. So a page shows an image of the phone in the same way as one of Wikimedia.
*   **A page from a download has a header in its answer** with the date of the download. The page reads the date from there, so it always describes the content that is on the screen, even if the download is updated or deleted at this moment.
*   **The app keeps only one pack in memory,** the last one that was used. The pack of Kentucky needs [15 MB of memory](../research/osm-openbeta-data-coverage.md#packs). Once a pack is in memory, its answers come at once. The back button needs this: the router goes to the old position in a list only if the list is on the screen at this moment.
*   **Answers from the server are still kept for 5 minutes.** The [build plan](PLAN-OVERVIEW.md#phase-2-offline-the-core-promise) says to replace them, because they are no offline storage. Downloads are now that storage, but pages from the server still need the kept answers for the back button. Answers from a download are never kept there.
*   **The page of an area above,** such as "USA", comes from the server, because it is [only partly in the pack](phase-2a-region-packs.md#what-is-in-a-pack).

### Files on the phone

```text
downloads/
├── images/<name>            each image once, for all downloads
└── <ID of the area>/
    ├── info-<time>.json     describes the download
    └── pack-<time>.json     the text from the server, unchanged
```

*   **An `info` file makes a download exist.** It names the file of the pack, and is written after it.
*   **No file is ever replaced.** The plugin [deletes the old file](#what-we-have-already-tried) before it renames the new one, so there would be a moment without either. An update therefore writes both files under new names. The newest `info` file that can be read counts. So at each moment, one whole pack is there.
*   **`<time>`** is the time in milliseconds since 1970, and always higher than that of the files that are already in the folder, even if the clock of the phone was changed.
*   **A file gets its name only once it is complete.** It is first written with the ending `.part` and then renamed. The content of an image is checked before it gets its name, and [not again later](#risks--mitigations).
*   **What is inside is listed in the `info` file** ([format](#the-info-file)). So the app finds the download for an ID without reading each pack. For Kentucky this is about 0.2 MB.
*   **Whether a download is complete is never stored.** The app compares the list of images with the files that are there. An image that another download already has is not missing.
*   **The folder has the ID that the pack says.** The server can answer an [old ID](phase-1b-openbeta-import.md#how-ids-stay-the-same) with the pack of the current one. If the app asked with an old ID, it stores the download under the new one, and then removes the folder of the old one.
*   **Cleaning up:** after the start of the app, after a download, and after deleting, the app removes files that no current `info` file names, and folders without one. It never does this while a download runs. **If any `info` file can't be read, nothing is cleaned up,** because nobody knows which files it names.

The folder is `Directory.LibraryNoCloud` of [`@capacitor/filesystem`](https://capacitorjs.com/docs/apis/filesystem). On Android these are the internal files of the app, which no other app can read. They stay until the climber deletes them, the app, or its data. On iOS it is the folder that iCloud leaves out.

### Downloading

1.  **Load the pack.** For the [largest area that the server allows](phase-2a-region-packs.md#the-requests) it is about 1.7 MB compressed, an estimate that does not include the credits of photos. The author decided in [Phase 2a](phase-2a-region-packs.md#overview) that there is no separate request for the size.
2.  **Read it with the reader,** which says what is inside and which images it needs. A pack that can't be read is never stored.
3.  **Ask the climber,** with the number and size of the images that are not on the phone yet. If no image is missing, the app does not ask. This is the case of Kentucky, which has no photos.
4.  **Store the pack and the `info` file.** From here on, the pages use it. The pack comes before the images, because new hazards and closures are in the pack.
5.  **Load the missing images one after the other.** The size of each one must be the one in the pack, and its SHA-256 value the one in its name. Then it is stored.
6.  **Clean up.**

*   **"Download", "Update" and "Continue" all do this.** The names only tell the climber what to expect. "Continue" therefore loads the pack again, 8 KB for Vermont and 579 KB for Kentucky, and brings the newest hazards too.
*   **"Cancel" at the question, or before it, changes nothing.** An older download stays as it was. So a climber who declines the photos of an update also declines its new hazards, and the pages still show the old date.
*   **"Cancel" while images are loaded** keeps the pack and the images that are already stored. The download is then incomplete.
*   **One download runs at a time.**
*   **In the background** the download goes on for as long as Android lets the app run. If Android ends it, "Continue" loads the rest.
*   **A photo without a copy** is in the pack without an image. The page then says that there is no image for it.

### When something fails

**An image that fails for its own reason is skipped:** any status other than 200, a wrong size, or a wrong SHA-256 value. The app loads the rest, and then says how many photos are missing. One reason is that the photo was [replaced or is gone](phase-2a-region-packs.md#the-requests) since the pack was made: the next "Continue" loads a new pack without it. All other problems end the download:

| Problem | The app shows | The download |
|---|---|---|
| No answer, or no data for 30 s | "Can't reach the server" | Stays as it was. If the new pack is already stored: incomplete. |
| 422 | "This area is too large to download. Choose an area in it." | None, or the old one stays |
| 404 for the pack | "The server does not have this area any more" | None, or the old one stays |
| Any other status for the pack | "The server has a problem" | None, or the old one stays |
| The new pack has [another format](phase-2a-region-packs.md#if-the-app-and-the-server-have-different-versions) | "This version of the app is too old for this area. Update the app." | None, or the old one stays |
| The new pack is damaged | "The download arrived damaged. Try again." | None, or the old one stays |
| The second WASM package can't be loaded | "A part of the app did not load. Start the app again." | None, or the old one stays |
| A file can't be written | "Could not save the download. The storage may be full." | Stays as it was, or incomplete |
| A **stored** pack has another format than the app, or is damaged. The same if no `info` file in a folder can be read. | "This version of the app can't read this download. Update the download." | Stays, but pages don't use it |

**A stored pack has another format only after an update of the app.** The `info` file has the number of the format, so the page "Downloads" shows the problem before the climber is at the crag. That a stored pack is damaged is noticed only when a page needs it.

### What the climber sees

**On the page of an area,** below its name and warnings:

| State | Text | Buttons |
|---|---|---|
| Not downloaded | None | "Download this area" |
| Loading the pack | "Checking the size…" | "Cancel" |
| Asking, for a new download or a part of one | "4 photos, 7.1 MB. Nothing is saved yet." | "Download", "Cancel" |
| Asking, for an update or "Continue" | "3 photos, 5.0 MB. The update is not saved yet." | "Download", "Cancel" |
| Loading images | "2.5 of 7.1 MB", also as a bar | "Cancel" |
| Incomplete | "Download not complete: 2 photos are missing" | "Continue" |
| Complete | A link to the page "Downloads" | None |
| Can't be read | "This version of the app can't read this download. Update the download." | "Update", "Delete" |
| Inside a larger download | None | "Download this area", because it can be downloaded on its own too |

*   **The message of a [problem](#when-something-fails)** stands above the state that applies, until the next tap on one of these buttons.
*   **While a download runs or asks,** all buttons of other areas are off, also "Delete", and say "Another download is running".

**On each page from a download,** also of a climb and a photo, with a link to the page "Downloads":

| Age | Text |
|---|---|
| Up to 29 days | "From your download of 31 Dec 2026" |
| From day 30 on | The warning "This download is 34 days old. Hazards and closures may have changed since then." |
| The date is in the future, because the clock of the phone was wrong | The warning "The age of this download is unknown. Update it." |

**An image that is not on the phone yet** shows "This photo could not be loaded.", as any other image that fails. Once it was loaded, it appears when the page is opened again.

**The page "Downloads"** has its own link at the top of every page:

*   Each download has its name, the number of climbs, the date, the size, and its state. The newest is first. One that can't be read is last, as "Unknown area" without these numbers.
*   The buttons are "Update" or "Continue", and "Delete", which asks once more.
*   The sum at the end counts all packs and images, and each image once.
*   If there are no downloads, the page explains how to download an area. As long as the list is not read, or if it can't be read, it says that instead.
*   The names of areas come from open data, so this page has the attribution too.

**Without a network:**

*   The start page says "Can't reach the server" and lists the downloads below.
*   Any other page that is not in a download says: "Can't reach the server. This page is not in your downloads.", with "Try again" and a link to the downloads.

### The backup of Android

Android saves the files of an app in the account of its user, [up to 25 MB](https://developer.android.com/identity/data/autobackup). With [more than that](#what-we-have-already-tried), it saves **nothing** of the app, so the settings would be lost too. Two files with rules leave out `downloads/`: one for Android 12 and newer, and one for older versions. A new phone then has the settings, and the climber downloads the areas again.

### What we have already tried

On 2026-12-31, with a temporary app on an emulator with Android API 37 and WebView 145, and the development database:

| What | Result |
|---|---|
| The plugins `@capacitor/filesystem` 9.0.0 and `@capacitor/file-transfer` 3.0.2 with our Android project, built with JDK 21 | The app builds and runs |
| Writing the pack of Kentucky, 3.4 MB | 0.6 to 1.4 s |
| Reading it through the plugin; from its local address with `fetch` | 350 to 560 ms; 35 to 89 ms. Both give the same text. |
| Reading the pack of Vermont, 0.05 MB, from its local address | 6 to 9 ms |
| The reader in the WebView, for Kentucky | 84 ms |
| Each of the 4 images of Vermont: loading, checking the SHA-256 value, and writing it through the plugin | 72 to 260 ms. All values fit. |
| Showing a stored image with `crossorigin="anonymous"` | Works, in 23 to 39 ms |
| A local address without a file | 404 |
| A page that asks the server each second, after the home button | Goes on, for the 12 s of the trial |
| Backup with 22 MB in `downloads/`, without rules | 22.8 MB saved |
| Backup with 46 MB, without rules | "Size quota exceeded", nothing saved |
| Backup with 46 MB, with the rules | 0.2 MB saved |
| `CapacitorCustomPlatform` in Chromium, with the browser version of the plugin | The page counts as an app. Writing, renaming, reading and showing an image work, so the [browser tests](#how-it-is-tested) can use real downloads. |

**Renaming over a file that exists** works, but is not safe. The library of the plugin, `ionfilesystem-android` 2.0.0, first calls `delete()` on the old file and then `renameTo()`. This was read in its compiled code. That is why [no file is ever replaced](#files-on-the-phone).

**Not tried:**

*   **A real phone.** None was connected. [Step 5](#order-of-work) does it.
*   **A longer time in the background.** Android can stop an app after some minutes. Step 5 tries 2 minutes.
*   **The backup rules for Android 11 and older.** The emulator is newer. Accepted: the format is [documented](https://developer.android.com/identity/data/autobackup).
*   **A full storage.** Accepted: the tests let the writing of a file fail.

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
| A climber ignores the date of a download, and does not see a new hazard, although the phone has a network | Not detected | Accepted by the author: the date is on every page, and the warning from day 30 on |
| A climber cancels an update because of its photos, and so also declines new hazards that were already loaded | Not detected | Accepted by the author: "Cancel" changes nothing, and the text says that the update is not saved |
| An update is interrupted after a photo was replaced on Commons: the old image is deleted, and the new one is not there yet | The download is incomplete | Accepted by the author, because new hazards are more important. 1 of 400 photos in a sample [was ever replaced](phase-1f-topo-viewer.md#what-the-sources-have). "Continue" loads it. |
| Inside a download, a photo without a copy is not visible online either | The page says that there is no image | Accepted: the credit has a link to the photo on Commons |
| A deleted or replaced photo stays on the phone | Certain | It changes with the next update. As decided in [Phase 2a](phase-2a-region-packs.md#risks--mitigations). |
| The clock of the phone is ahead during a download. Until the real time has caught up, it counts as the newest one, also before later ones that overlap. | The date is in the future, once the clock is right | The [warning](#what-the-climber-sees). An update corrects the date. |
| Android stops the download while the climber uses another app | The download is incomplete, and the app says so at each place where it is listed | "Continue" |
| Two large downloads are used in turns, so each change reads a pack again, and the position in a list can be lost | Not detected | Accepted: 0.1 to 0.2 s for Kentucky |
| A pack is damaged on the phone later | The reader fails, and the page "Downloads" says so | "Update" |
| An image is damaged on the phone later | "This photo could not be loaded.", although the download counts as complete | Delete each download that has the photo, and download it again. Accepted: checking all images again at each update would cost more than this rare case. |
| The largest pack or many downloads need too much memory or time | The [Verification Plan](#verification-plan) checks the start with two downloads | [Phase 2a](phase-2a-region-packs.md#the-requests) limits a pack to 10,000 climbs, about 45 MB of memory. Only one is in memory. Each `info` file is at most about 0.5 MB. |
| The new plugin makes the app larger or slower to start | The [Verification Plan](#verification-plan) compares both | Ask the author if a limit is missed |
| The browser version of the plugin behaves differently than that of Android | The check on the phone | The browser tests check our code and not the plugin |
| A pack contains the name of an image that leads out of the folder | The tests of the reader | The reader leaves out each name that is not 64 hexadecimal digits with a known ending |

## Alternatives Considered

### Alternative A: The server first, and the download without a network

*   **Pros**: A new hazard is visible at once if there is a network.
*   **Cons**: With a weak network, each page waits. At home, nobody sees what the download has.
*   **Reason for Rejection**: Rejected by the author: each page would wait at the crag, and a gap in the download would show only there. The price is that a new hazard needs an update. The date on each page shows how old the content is.

### Alternative B: The pages ask the downloads themselves

*   **Pros**: No hidden step between a page and the network.
*   **Cons**: Each of the three pages would need a second way to load and to fail.
*   **Reason for Rejection**: The reader answers in the same JSON format as the server, so the interceptor can answer, and the pages keep one way to load.

### Alternative C: Downloads in the browser too

*   **Pros**: Easier to try with `npm start`.
*   **Cons**: A browser can delete its storage at any time, which is why the spec [rejects it](../FEATURES.md#platform-delivery). A second way to store files would need its own code and tests.
*   **Reason for Rejection**: The web page is for desktops with a network. The browser tests can still use downloads, see [above](#what-we-have-already-tried).

### Alternative D: The plugin `@capacitor/file-transfer` loads the images

*   **Pros**: The images don't go through the WebView. In the trial, it needed 55 to 99 ms for each image without the SHA-256 check, and loading through the WebView 72 to 260 ms with it.
*   **Cons**: One more plugin. The app would have to read each file again to check its SHA-256 value.
*   **Reason for Rejection**: The difference is small next to the loading time: at 10 Mbit/s, an image of 1.8 MB needs about 1.4 s.

### Alternative E: One file with the list of all downloads

*   **Pros**: One file to read at the start.
*   **Cons**: Every change writes the descriptions of all downloads again.
*   **Reason for Rejection**: A damaged file should affect only one download.

### Alternative F: An update loads the images before it stores the pack

*   **Pros**: The old download stays whole until the new one is complete.
*   **Cons**: With a weak network, new hazards wait for megabytes of photos, and are lost if the update stops.
*   **Reason for Rejection**: Rejected by the author: only a photo that was replaced can be missing for a while, and that is rare. An old hazard is the greater danger.

## Detailed Implementation Plan

### Order of work

1.  **The reader says what a pack contains, and the app has the package** (files 1 to 7). `check:rust`, `wasm`, `test:wasm`, `lint`, `test`, `build` and `test:e2e` pass.
2.  **Storing and loading** (files 8 to 18). Nothing is visible yet. `lint`, `test`, `build`, `test:e2e` and `android:apk` pass.
3.  **Pages from downloads** (files 19 to 30). `lint`, `test`, `build` and `test:e2e` pass.
4.  **The page "Downloads", and the button** (files 31 to 40). The same checks pass, with the new browser tests, also on [Chromium 119](../../README.md#check-the-app-on-an-old-browser).
5.  **Phone and documentation** (files 41 to 49): the [Verification Plan](#verification-plan).

Commit after each step, once its checks pass. All commands run from `app/`, and [`README.md`](../../README.md#commands) explains them.

**New dependency:** `@capacitor/filesystem` `~9.0.0` (MIT), the official plugin of Capacitor. It brings `@capacitor/synapse`, and `ionfilesystem-android` in the Android app. Both are under the MIT license too (`package.json` of `@capacitor/synapse` says ISC, but its license file has the text of MIT).

### Target Files to Create/Modify

#### Step 1: The content of a pack

| # | File | Action | What |
|---|---|---|---|
| 1 | `crates/beta-pack/src/reader.rs` | Modify | [`contents`](#what-the-reader-says-about-a-pack), and the check of the names of images, with unit tests |
| 2 | `crates/beta-pack/src/boundary.rs` | Modify | `PackReader.contents()` |
| 3 | `app/wasm-tests/pack.test.mjs` | Modify | The contents of `fixtures/api/pack.json` |
| 4 | `app/package.json` | Modify | `prebuild`, `prestart` and `pretest` build both packages |
| 5 | `app/angular.json` | Modify | `*.wasm` of `src/wasm/beta-pack` goes to `wasm/`. The license notice of the grade tables is already there, with the same text for both packages. |
| 6 | `app/scripts/build-wasm.mjs` | Modify | The comment about the license notice: the one in the web build now covers both packages |
| 7 | `app/e2e/wasm-loads.spec.ts` | Modify | Both `.wasm` files are in the build, and the start of the app does not load the second one |

#### Step 2: Storing and loading

| # | File | Action | What |
|---|---|---|---|
| 8 | `app/package.json`, `app/package-lock.json` | Modify | `@capacitor/filesystem` |
| 9 | `app/android/capacitor.settings.gradle`, `app/android/app/capacitor.build.gradle` | Modify | Changed by `npx cap sync android` |
| 10 | `app/android/app/src/main/res/xml/data_extraction_rules.xml`, `backup_rules.xml` | Create | [The rules for the backup](#rules-for-the-backup) |
| 11 | `app/android/app/src/main/AndroidManifest.xml` | Modify | Names both |
| 12 | `app/src/app/core/pack-reader.ts`, `pack-reader.spec.ts` | Create | [`PackReaders`](#the-services): the only file that imports the package `beta-pack` |
| 13 | `app/src/app/core/beta-core.ts` | Modify | Only the comment that no other file may import from `src/wasm` |
| 14 | `app/eslint.config.js` | Modify | Each package may be imported only in its own file. `no-restricted-imports` does not see a dynamic `import()`, so `no-restricted-syntax` forbids that too. |
| 15 | `app/src/app/core/device-files.ts`, `device-files.spec.ts` | Create | [`DeviceFiles`](#the-services): the only file that uses the plugin |
| 16 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | [`pack` and `image`](#requests), whose answers are never kept |
| 17 | `app/src/app/core/downloads.ts`, `downloads.spec.ts` | Create | [`Downloads`](#the-services) |
| 18 | `app/src/app/testing.ts` | Modify | Stand-ins for the plugin, `DeviceFiles` and the reader |

#### Step 3: Pages from downloads

| # | File | Action | What |
|---|---|---|---|
| 19 | `app/src/app/core/server.ts`, `server.spec.ts` | Modify | Each request for an area, climb or photo [says what it asks for](#requests) |
| 20 | `app/src/app/core/download-answers.ts`, `download-answers.spec.ts` | Create | [`answerFromDownload`](#requests) |
| 21 | `app/src/app/app.config.ts` | Modify | The interceptor, before `keepAnswers`. Reads the downloads at the start, without waiting for them. |
| 22 | `app/src/app/testing.ts` | Modify | `SERVER_PROVIDERS` has both interceptors, as the app |
| 23 | `app/src/app/core/api-types.ts` | Modify | `images` can be empty |
| 24 | `app/src/app/shared/photo-preview.ts`, `photo-preview.spec.ts` | Modify | Without an image: "There is no image of this photo in your download.", with the credit and the link to the viewer |
| 25 | `app/src/app/pages/view.ts`, `view.spec.ts`, `photo.ts`, `photo.html`, `photo.spec.ts` | Modify | `chooseImage` gives `undefined` for an empty list. The viewer shows the same text and the list of climbs. |
| 26 | `app/src/app/shared/download-note.ts`, `download-note.spec.ts` | Create | [The date and the warnings](#what-the-climber-sees). Its input is the header of the answer. |
| 27 | `app/src/app/pages/area.*`, `climb.*`, `photo.*` | Modify | The note: below the warnings, and in the viewer below the credit |
| 28 | `app/src/app/shared/load-state.ts`, `load-state.spec.ts`, `app/src/app/pages/start.ts` | Modify | `what` is `'start'`, `'area'`, `'climb'` or `'photo'`. In the app, without a network, all but `start` get [the text about the downloads](#what-the-climber-sees). |
| 29 | `app/src/app/shared/labels.ts`, `labels.spec.ts` | Modify | `sizeText` gives MB with one digit after the point. 1 MB is 1,000,000 bytes. Below 0.1 MB, it gives "less than 0.1 MB". |
| 30 | `app/src/app/app.routes.ts`, `app/src/app/pages/downloads.ts` | Modify, create | `/downloads`, because the note links to it. In this step, the page has only its heading. |

#### Step 4: The page and the button

| # | File | Action | What |
|---|---|---|---|
| 31 | `app/src/app/shared/download-area.ts`, `download-area.spec.ts` | Create | [The button and its states](#what-the-climber-sees). Its input is the ID of the area in the answer. |
| 32 | `app/src/app/pages/area.ts`, `area.html`, `area.spec.ts` | Modify | Shows it, only in the app |
| 33 | `app/src/app/shared/download-row.ts`, `download-row.spec.ts` | Create | A download in a list, with a link to its area. Its input is a `Download`. It uses the row classes, "Unnamed area" and `climbCount`, as `area-row.ts`. |
| 34 | `app/src/app/shared/download-progress.ts`, `download-progress.spec.ts` | Create | The question, the bar and the problem of one area. Its input is the ID of the area. The button and the page "Downloads" use it. |
| 35 | `app/src/app/pages/downloads.ts`, `downloads.html`, `downloads.scss`, `downloads.spec.ts` | Modify, create | [The page](#what-the-climber-sees). Outside the app it says that downloads need the Android app. |
| 36 | `app/src/app/app.html`, `app.ts`, `app.scss`, `app.spec.ts` | Modify | The link at the top, only in the app |
| 37 | `app/src/app/pages/start.ts`, `start.spec.ts` | Modify | The list of downloads without a network |
| 38 | `app/e2e/device.ts` | Create | [The page counts as the app](#the-browser-tests) |
| 39 | `app/e2e/server.ts` | Modify | Answers `/v1/packs/` with `fixtures/api/pack.json`, and `/v1/images/` with images made for the test. A new function makes it refuse all connections, as if the server were stopped. |
| 40 | `app/e2e/downloads.spec.ts` | Create | The [cases for the browser](#test-cases) |

#### Step 5: Phone and documentation

| # | File | Action | What |
|---|---|---|---|
| 41 | [`README.md`](../../README.md) | Modify | The status, `npm run wasm` and the commands that build both packages, and downloads in the check on Android. JDK 21: the plugin asks for this version (`jvmToolchain(21)`). |
| 42 | [`CLAUDE.md`](../../CLAUDE.md) | Modify | The status, and which commands build which package |
| 43 | [`docs/FEATURES.md`](../FEATURES.md) | Modify | [§3.2](../FEATURES.md#32-offline): O2 works, and O1 works except for map tiles. [§4](../FEATURES.md#4-architecture-overview): the files on the phone. [§5](../FEATURES.md#5-core-data-model-sketch): the six decisions of the author. |
| 44 | [`docs/designs/PLAN-OVERVIEW.md`](PLAN-OVERVIEW.md) | Modify | Step 12 with a link in place of its notes, and the [notes for later steps](#notes-for-later-steps) |
| 45 | [1d](phase-1d-area-and-climb-screens.md#loading-errors-and-going-back), [1f](phase-1f-topo-viewer.md#notes-for-later-steps) and [2a](phase-2a-region-packs.md#notes-for-later-steps) | Modify | Links to this design where they say that step 12 decides |
| 46 | [`osm-openbeta-data-coverage.md`](../research/osm-openbeta-data-coverage.md) | Modify | The measurements on the phone |
| 47 | `.claude/rules/angular.md` | Modify | Downloads work. Only `PackReaders` imports `beta-pack`, and only `DeviceFiles` uses the plugin and reads local addresses. An answer can come from a download. `images` can be empty. No file of a download is ever replaced. |
| 48 | `.claude/rules/data-licensing.md` | Modify | The app also loads copies from our server, and stores them only together with the pack that has their credit |
| 49 | `.claude/skills/build-wasm/SKILL.md`, [`.claude/agents/wasm-boundary-reviewer.md`](../../.claude/agents/wasm-boundary-reviewer.md) | Modify | The app uses both packages. `contents` is a part of the interface. |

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
    /// The climbs that `route` answers for.
    climb_count: usize,
    /// Everything that `area` and `route` answer for, also old IDs. Sorted.
    ids: Vec<Uuid>,
    /// Everything that `photo` answers for. Sorted.
    photos: Vec<&'a str>,
    /// The copies of these photos. Each file once, also if two photos have the same
    /// content. Sorted by name.
    images: Vec<ContentImage<'a>>,
}
#[derive(Serialize)]
struct ContentImage<'a> { name: &'a str, bytes: u32 }

impl Reader {
    /// `None` if it can't be written as JSON. The app treats this as a damaged pack.
    pub fn contents(&self) -> Option<String>;
}
```

*   `name` is the name that the page of the area shows.
*   **A copy counts only if its name is 64 hexadecimal digits in lower case with `.jpg`, `.png` or `.webp`,** because the app uses it as the name of a file. `Reader::new` drops all others, so the answers don't have them either. Such a photo is one without a copy.
*   `Reader` must keep `area` and the copies, which it drops today.
*   As everywhere in this crate, maps and sets are made with `collect.rs`, which keeps the package small.

#### The `info` file

```json
{
  "version": 1,
  "downloaded_at": "2026-12-31T21:35:21.729Z",
  "pack": "pack-1798752921729.json",
  "pack_bytes": 50917,
  "contents": {
    "format": 1, "license": {…}, "attribution": […], "area": "…", "name": "Vermont", "climb_count": 38,
    "ids": […], "photos": […], "images": [{ "name": "<64 digits>.jpg", "bytes": 782339 }]
  }
}
```

*   `contents` is the answer of the reader, unchanged.
*   `downloaded_at` is the time at which the pack arrived, from the clock of the phone. It decides which of two overlapping downloads is newer. The number in the name of a file only orders the files of one folder.
*   **If no `info` file of a folder can be read,** or all have another `version`, the download is listed as one that can't be read. The name of the folder is the ID of the area, so "Update" still works.
*   **`PACK_FORMAT`** in `downloads.ts` is the number that this app reads. A test compares it with `fixtures/api/pack.json`, which the test of the server writes. It fails if the format changes and this number does not.

#### The services

```ts
// pack-reader.ts
export interface Asked { readonly kind: 'area' | 'route' | 'photo'; readonly id: string }
/** What the app uses of `PackReader`. */
export interface PackReaderApi {
  area(id: string): string | undefined;
  route(id: string): string | undefined;
  photo(file: string): string | undefined;
  contents(): string | undefined;
  free(): void;
}
/** Loads the package from this address and gives `PackReader.read`. Tests provide a fake one. */
export const PACK_READER_LOADER:
  InjectionToken<(url: URL) => Promise<(pack: string, images: string) => PackReaderApi>>;

/** Owns the only pack in memory, and all calls of `free()`. */
@Service() export class PackReaders {
  /** What is inside a new pack. Keeps nothing in memory. Fails with a `PackProblem`. */
  contents(pack: string): Promise<Contents>;
  /**
   * The answer from the pack with this key. `load` gives its text, and is called only if the pack
   * is not in memory. If it is, the answer is not a promise.
   */
  answer(key: string, asked: Asked, images: string, load: () => Promise<string>):
    string | undefined | Promise<string | undefined>;
  /** The pack with this key has been deleted or replaced. */
  forget(key: string): void;
}
export class PackProblem extends Error { readonly kind: 'other format' | 'damaged' | 'not loaded' }

// device-files.ts
/** The official Capacitor plugin, or `null` outside the app. Tests provide a fake one. */
export const FILESYSTEM_PLUGIN: InjectionToken<FilesystemPlugin | null>;

@Service() export class DeviceFiles {
  /** `true` only in the Android app. If it is `false`, no other method may be called. */
  readonly isAvailable: boolean;
  /** Empty if the folder does not exist. */
  list(folder: string): Promise<readonly { name: string; isFolder: boolean }[]>;
  /** From the local address. In the trial, this was 6 to 10 times faster than the plugin. */
  readText(path: string): Promise<string>;
  /** Both write `<path>.part` and rename it. A file with this name must not exist yet. */
  writeText(path: string, text: string): Promise<void>;
  writeBlob(path: string, blob: Blob): Promise<void>;
  /** A file, or a folder with all that is in it. No error if it does not exist. */
  remove(path: string, isFolder?: boolean): Promise<void>;
  /** The local address of a folder, with `/` at the end. */
  address(folder: string): Promise<string>;
}

// downloads.ts
export interface Contents {
  readonly format: number;
  readonly license: License;
  readonly attribution: readonly Credit[];
  readonly area: string;
  readonly name: string | null;
  readonly climb_count: number;
  readonly ids: readonly string[];
  readonly photos: readonly string[];
  readonly images: readonly { readonly name: string; readonly bytes: number }[];
}
/** An `info` file. */
export interface DownloadInfo {
  readonly version: number;
  readonly downloaded_at: string;
  readonly pack: string;
  readonly pack_bytes: number;
  readonly contents: Contents;
}
export interface Download {
  /** The name of the folder. */
  readonly area: string;
  /** `undefined` if no `info` file can be read. */
  readonly info: DownloadInfo | undefined;
  readonly state: 'complete' | 'incomplete' | 'unreadable';
  readonly missing: { readonly count: number; readonly bytes: number };
}
/** `area` is the ID that the app asked for, and after the pack is stored, that of the download. */
export type Activity =
  | { readonly step: 'checking'; readonly area: string }
  /** `isUpdate` if there is an older download of this area. */
  | { readonly step: 'asking'; readonly area: string; readonly isUpdate: boolean;
      readonly count: number; readonly bytes: number }
  /** `doneBytes` of `bytes` are loaded. */
  | { readonly step: 'loading'; readonly area: string; readonly doneBytes: number; readonly bytes: number };

@Service() export class Downloads {
  readonly isAvailable: boolean;
  /** The newest first. Those that can't be read are last. */
  readonly list: Signal<readonly Download[]>;
  /** Of all packs and images on the phone. An image that several downloads share counts once. */
  readonly totalBytes: Signal<number>;
  readonly activity: Signal<Activity | null>;
  readonly problem: Signal<Problem | null>;
  /** Only after `read`, an empty list means that there are no downloads. */
  readonly listState: Signal<'reading' | 'read' | 'failed'>;
  /** An open page can still have the old ID of an area that got a new one with its download. */
  currentId(area: string): string;
  /** Reads what is on the phone, and then cleans up. Never throws. Call it once. */
  load(): Promise<void>;
  /** "Download", "Update" and "Continue". Does nothing while another download runs. */
  start(area: string): Promise<void>;
  /** The climber agrees to load the images. */
  confirm(): void;
  cancel(): void;
  /** Does nothing while a download runs. */
  remove(area: string): Promise<void>;
  /** Not a promise if the pack is in memory. `undefined` if no download has this area, climb or photo. */
  answer(asked: Asked): Found | undefined | Promise<Found | undefined>;
}
export interface Found { readonly body: unknown; readonly downloadedAt: string }
```

*   **`PACK_READER_LOADER`** uses a dynamic `import()`, so that the code of the package is not a part of the start of the app. The address is `wasm/beta_pack_bg.wasm`, from `document.baseURI`, as for `beta-core`. The pattern of the tokens is that of `BETA_CORE_LOADER` and `PREFERENCES_PLUGIN`.
*   **`writeBlob` always converts to Base64.** The plugin accepts a Blob only in the browser, so a mistake would pass the browser tests and show only on the phone. The stand-in for the plugin therefore rejects a Blob. `writeText` needs `Encoding.UTF8`. Both need `recursive: true`, which makes the folders.
*   **The key of a pack** is the path of its file, which never has another content.
*   **`answer` waits until the list is known,** because the first page can ask before that. It does not wait for the clean-up. After 3 s without a list, it gives `undefined`, so that a plugin that hangs does not block the pages. `start` and `remove` wait for all of `load`. "Cancel" ends this wait of `start`.
*   **IDs are compared in lower case.**
*   **If the newest download can't be read,** `answer` tries the next one that has the ID, and marks the first one as `unreadable` until it is updated or the app starts again.
*   **`remove`** deletes the `info` files first, then the folder, and then cleans up. If another download can't be read, the images therefore stay.
*   **Tests** give `DeviceFiles` a stand-in for the plugin, and `Downloads` a stand-in for `DeviceFiles` that stores files in memory.

#### Requests

```ts
// server.ts of the app
/** What a request asks for. A download can answer it. */
export const ASKED = new HttpContextToken<Asked | null>(() => null);

/** Fails if no data arrives for 30 s. */
pack(area: string): Observable<string>;
/** The same limit. `progress` gets the bytes of this image that have arrived so far. */
image(name: string, progress: (bytes: number) => void): Observable<Blob>;

// download-answers.ts
export const DOWNLOADED_AT = 'beta-downloaded-at';
export const answerFromDownload: HttpInterceptorFn;
```

*   `httpResource` accepts a `context`, and gives the headers of the answer as a signal, so the pages load their data as before.
*   `pack` and `image` use `reportDownloadProgress` and the operator `timeout({ each: 30_000 })`, which must come before any filter of the events. Its `TimeoutError` is no `HttpErrorResponse`, and means "Can't reach the server". The limit of 10 s for a whole answer stays for pages only: an image can need minutes with a weak network.
*   `keepAnswers` keeps only requests with the `responseType` `json`. A pack is requested as `text` and an image as `blob`, so neither is kept in memory.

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

Each file starts with a comment that says why `downloads/` is left out: above 25 MB, Android saves nothing of the app.

#### The browser tests

*   **`device.ts`** runs before the app and sets `window.CapacitorCustomPlatform = { name: 'android' }`. Capacitor then says that the page is an app, but uses the browser version of each plugin, which stores files in IndexedDB: in the database `Disc`, the store `FileStorage`, with the path as the key and the field `content`. The local address of a file is then a path of the test server, starting with `/LIBRARY_NO_CLOUD/`. `device.ts` answers these requests from IndexedDB, or with 404.
*   **It must use `page.context().route`,** because `serve()` in `app/e2e/server.ts` removes all routes that were made with `page.route`.
*   **Sizes:** the browser version gives the length of the Base64 text as the size of a file, so our code must not use the sizes from `readdir`.
*   **Images:** the copies in `pack.json` are made up. Their names are the SHA-256 values of short texts, so there are no images for them. `app/e2e/server.ts` therefore makes two small images, and puts their names and sizes into the pack that it sends.
*   **Each test starts at `/`,** because the test server has no other page.

### Test cases

**The reader** (step 1):

| Case | Expected |
|---|---|
| `fixtures/api/pack.json` | The area, its name, the number of climbs, all IDs inside with the old ones, 2 photos and 2 images |
| Each ID and each photo of `contents` | The reader has an answer |
| Two photos with the same copy; a photo without a copy | One image; none |
| A copy with the name `../x.jpg`, with 63 digits, or `<64 digits>.svg` | Not in `images`, and the photo has no image in the answers |
| A photo without a complete credit | Neither in `photos` nor its copy in `images` |
| An area without a name | `null` |

**Files and downloads** (step 2):

| Case | Expected |
|---|---|
| A new download with 2 images, confirmed | One `info` file, one pack and 2 images. The state is `complete`. No `.part`. |
| A new download without images; one whose images another download has | No question, and `complete` |
| "Cancel" while the pack is loaded; at the question; after the first image | Nothing on the phone; nothing; incomplete with 1 missing image |
| "Cancel" at the question of an update | The old download, with its old date |
| `start` for the incomplete download | The question has only the missing image, and only this one is requested |
| Start of the app with an incomplete download | It is listed as incomplete, and nothing is loaded |
| Update without new images; with one new image | No question, and a new date; the question has the size of this image only |
| Update that fails while the pack is loaded, or is written | The old download still answers |
| Update that is interrupted before its first image | The new pack answers, and the download is incomplete |
| The app ends between the new pack and the new `info` file; after the new `info` file and before the clean-up | The next start uses the old pack, and removes the new one; it uses the new pack, and removes the old one |
| Update with a clock that is behind the last download | The new files have the higher number and count |
| The first of three images always gives 500; 404; another size; another SHA-256 value | The other two are stored, and 1 is missing |
| No connection after the first image | "Can't reach the server", and no more requests |
| 422, 404 and 500 for the pack; no data for 30 s | The [messages](#when-something-fails) |
| A new pack with another format; a damaged one; the WASM package can't be loaded | The three messages. An old download stays. |
| Writing fails | "Could not save the download. The storage may be full." |
| Two downloads share an image, and one is deleted | The image stays. `totalBytes` counts it once. |
| The only `info` file is damaged; has another `version`; another `format` | `unreadable`, and no file is removed. "Update" repairs it. |
| Another download is deleted while one is `unreadable` | Its folder is gone, and all images stay |
| The newest `info` file is damaged, and an older one is there | The older one counts, and nothing is cleaned up |
| A folder without an `info` file; files that nothing names, at the start; the same while a download runs | Removed; removed; not touched |
| The server answers an old ID with a pack of another area | One download, with the new ID. The old folder is gone. |
| `start` or `remove` for a second area while one is loading | Nothing happens |
| `start` before `load` has ended | It waits |
| `PACK_FORMAT` and `fixtures/api/pack.json` | The same number |
| `writeBlob` | The plugin gets a Base64 text |

**Answers** (step 3):

| Case | Expected |
|---|---|
| An area, a climb and a photo inside; an old ID; an ID in capital letters | From the download, without a request |
| An ID of an area above; the ID of a climb as an area | A request to the server |
| Two downloads with the same climb | The answer and the date of the newest one |
| The newest one has a damaged pack | The answer of the other one |
| The pack is in memory | The answer is there at once, without a promise |
| The list of downloads does not come | After 3 s, a request to the server |
| Not in the app | Never uses the plugin |
| The note after 0 and 29 days; 30 days; with a date in the future | "From your download of …"; the warning with the number of days; "The age of this download is unknown. Update it." |
| A photo without an image, in the preview and in the viewer | "There is no image of this photo in your download.", the credit, and in the viewer the list of climbs |
| No network, on a climb; on the start page; on a climb in a browser | "Can't reach the server. This page is not in your downloads." with the link; only "Can't reach the server"; as today |

**Page and button** (step 4):

| Case | Expected |
|---|---|
| Each row of the [table of states](#what-the-climber-sees) | Its text and its buttons |
| A problem, and the next tap | The message above the state; no message |
| A download runs for another area | All buttons are off, with "Another download is running" |
| No network, on the start page | "Can't reach the server", and the list of downloads |
| The page "Downloads" outside the app | It says that downloads need the Android app |

**Browser** (step 4, `downloads.spec.ts` in `app/e2e/`):

| Case | Expected |
|---|---|
| Download the made-up area, stop the server, load the app again, and walk from "Downloads" to a climb and its photo | Every page has its content, its credit and the date. The images are visible. No request reaches the server or Wikimedia. |
| Go back in a list from a download, in a window that is so low that the list must be scrolled | The old position |
| A link to an area above, with the server stopped | "Can't reach the server. This page is not in your downloads.", and the link. "Try again" works once the server runs. |
| Stop the server after the first image, then start it and tap "Continue" | Incomplete, then complete |
| Delete, and load the app again | The list is empty, and the area comes from the server |
| The page "Downloads" with a window of 320 × 568 pixels, and with the keyboard only | No text is cut off. Every link and button is at least 44 pixels high and can be reached. After "Delete", the focus is on the heading of the page. |
| In a browser that does not count as the app | No link "Downloads", and no button on the page of an area |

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
| In airplane mode: open "USA" from the path of Vermont | "Can't reach the server. This page is not in your downloads." |
| Download Kentucky | No question. The page "Downloads" shows 3.4 MB. |
| Open "Long Wall" in airplane mode | The first page appears after at most 500 ms. The next ones appear without a loading text. Going back leads to the old position in the list. |
| Start the download of Vermont, and swipe the app away after the first image | After the next start: incomplete. "Continue" loads the rest. |
| The same, but with the home button, and back after 2 minutes | Complete, or incomplete with "Continue". Note which one. |
| Update Vermont | No question, and the date of today. The folder has one `info` file and one pack. |
| Delete both | `adb shell run-as dev.local.betabank ls -R files/downloads` shows no file |
| Set the date of the phone forward by 31 days | The warning on each page of the download |
| Backup with more than 25 MB in `downloads/`, with [`bmgr`](https://developer.android.com/identity/data/testingbackup) and the local transport, on the emulator | Success, with less than 1 MB |
| The Accessibility part of [Lighthouse](https://developer.chrome.com/docs/lighthouse/accessibility/scoring), on the page "Downloads" and on the page of an area | No failed check |
| The agents [`licensing-reviewer`](../../.claude/agents/licensing-reviewer.md) and [`wasm-boundary-reviewer`](../../.claude/agents/wasm-boundary-reviewer.md) | No open problems |

If the data is newer, the counts and sizes can differ. The author explains every difference.

**Result on 2026-12-31:** everything is as expected ([measurements](../research/osm-openbeta-data-coverage.md#downloads)), with one limit missed, and with these additions:

*   **The start of the app loads 29,510 bytes more JavaScript,** 375,938 in place of 346,428. The limit was 15 KB. It is the code for the downloads, the button on the page of an area, and parts of RxJS and of the plugin. Accepted by the author, because the limit was there to protect the start time: its median is 31 ms longer, and 50 ms are allowed.
*   **What nobody had tried before works on a real phone:** airplane mode, closing the app during a download, and the simulated platform of the browser tests with our app, also on Chromium 119.
*   **2 minutes in the background:** the download survived, but it did not go on. Android paused the app after the home button, and the download went on by itself, without a tap, as soon as the app was open again. After about 20 more minutes, with the screen off, the app started again from the beginning. The download was then incomplete, and "Continue" loaded only the missing photo.
*   **Closing the app:** the download ends with the page of the app, and no part of a file stays.
*   **The backup** has 0.12 MB with 46 MB in `downloads/`. After a restore, the chosen grade system was there again, and no download.
*   **The size of the APK** must be compared after a clean build. A repeated build leaves gaps in the file, up to 3.5 MB here.
*   **The package `beta-pack`** first had more than 10 KB more. Plain loops and vectors in `contents` in place of chains of iterators and new types of maps saved 8 KB.
*   **After an update, older `info` files of the same folder are deleted explicitly,** also those that can't be read, because the new one replaces them. Otherwise one damaged file would stop the cleaning up forever.
*   **If a download can't be deleted,** the app says "Could not delete the download. Try again." The [table](#when-something-fails) did not have this case.
*   **Three small additions to the files:** `app/src/app/shared/keep-focus.ts` keeps the focus in place when a tap removes the button. `IMAGE_TYPES` moved from `beta-db` to `beta-pack`, so that the server and the reader share one list of endings. The review agents noted their decisions in `.claude/agent-memory/`.
*   **The two agents** found nothing that blocks. One found that a crash inside the reader would have stopped all other packs from opening until the next start of the app: this is fixed. One unlikely case stays open: the code for the paths above an area is not limited for a made-up pack in which every area has two parents and none leads to the top.
*   **A code review before the pull request** found six more mistakes, which are fixed, each with a test: "Cancel" was ignored while the pack was written, and while a download waited for the clean-up. The question before deleting stayed open on the page of another area. The page "Downloads" lost the progress if the area got a new ID, and said "Nothing is downloaded yet" if it could not read the list. Reading a local file had no time limit, which is now 10 s. The start loads about 0.7 KB more JavaScript because of the fixes.

### Notes for later steps

File 44 adds these to the build plan:

| Step | Note |
|---|---|
| 13, map | The tiles of an area are one more file in the folder of its download, and the `info` file names it. The question before the download must include its size. The design is in [Phase 2c](phase-2c-map-view.md#downloads-with-a-map): the files are in a folder of their own, because all downloads in a region share them. |
| 13 and 14 | If the `info` file changes, make it again from the stored pack, without a network. Otherwise a new `version` makes every download unreadable. |
| 14, search | Overlapping downloads have the same climb twice: show it once. The design is in [Phase 2d](phase-2d-search-and-filters.md#where-the-index-comes-from): the index is made from the packs and not stored, so the `info` file did not change. |
| 15, offline audit | With a weak network, the start page waits up to 10 s for the server before it lists the downloads. Decide whether it should list them earlier. |
| 16, ticks | The database of the climber must stay in the backup of Android. All saved files of the app together must stay below 25 MB. |
| 25, accounts | The released app must load packs and images over HTTPS from the real server |
| 29, deltas | Decide whether the app gives a hint that the server has newer data, above all new hazards. Today only the date shows the age of a download. |
| Each new region | If it has recorded French, UIAA or Font grades, decide whether lists prefer the recorded one. Offline and online use the same rule in `beta-core`. |
| iOS | Check on an iPhone that the backup of iCloud leaves out `LibraryNoCloud` |

## Open Questions

None. The [notes for later steps](#notes-for-later-steps) have the decisions that wait.
