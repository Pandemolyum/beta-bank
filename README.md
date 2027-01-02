# Beta Bank

A mobile-first, offline-capable app for outdoor climbers: areas, routes and topos (photos with route lines drawn on them), built on open data from OpenStreetMap and Wikimedia Commons. Android comes first. The same build also runs as a web app.

The project is at an early stage: two commands import the climbs of a region from OpenStreetMap and OpenBeta into a database, a third one the credits and copies of its photos from Wikimedia Commons, a fourth one cuts out its [map](docs/designs/phase-2c-map-view.md), a server answers questions about them, and the app shows them. There are two regions: Red River Gorge in Kentucky, and Falls of Lana in Vermont, which has photos with lines. A climber can walk from the country down to a climb, see it as a line on a photo, zoom in, and choose the grade systems and the unit of length in the settings. A [search](docs/designs/phase-2d-search-and-filters.md) finds climbs and areas by name, also with a typo, and climbs by grade and type. A map shows the crags with roads, footpaths, cliffs and the position of the climber. The data comes from the server on the development computer. The Android app can also [download](docs/designs/phase-2b-downloads.md) an area with its photos and its map, and then shows and searches it without a network. See the [feature spec](docs/FEATURES.md) and the [build plan](docs/designs/PLAN-OVERVIEW.md).

## Set up

Install these tools first:

| Tool | Version | Needed for |
|---|---|---|
| [rustup](https://rustup.rs/) | Any recent version. It installs the Rust version in [`rust-toolchain.toml`](rust-toolchain.toml) by itself. | Everything |
| [Node](https://nodejs.org/) | 26 (CI uses the version in [`app/.nvmrc`](app/.nvmrc)) | Everything |
| [wasm-pack](https://crates.io/crates/wasm-pack) | Exactly 0.15.2: `cargo install wasm-pack --version 0.15.2 --locked` | Everything except `check:rust` |
| [cargo-llvm-cov](https://crates.io/crates/cargo-llvm-cov) | 0.9.4: `cargo install cargo-llvm-cov --version 0.9.4 --locked` | Only `coverage:rust` |
| [Docker](https://docs.docker.com/engine/install/) | Any recent version | The database: `db:start`, `import:osm`, `import:openbeta`, `import:commons`, `import:map`, `db:backup`, `db:restore`, `server` and `test:db` |
| JDK | 21. The plugin for files asks for exactly this version. | Android |
| [Android SDK](https://developer.android.com/studio) | Platform 37. Set `ANDROID_HOME` to its folder. | Android |

Then, from `app/`:

```sh
npm run setup
```

On Linux, the test browser may also need system libraries: `npx playwright install-deps chromium`.

## Commands

Run these from `app/`.

| Command | What it does |
|---|---|
| `npm run setup` | Installs npm packages and the Chromium test browser, and builds the WASM packages |
| `npm start` | Builds the WASM packages, then starts the development server on `http://localhost:4200` |
| `npm run build` | Builds the WASM packages, then the production web app |
| `npm run wasm` | Builds only the two WASM packages: `beta-core`, and `beta-pack`, which reads packs and which the app loads only for a download. `-- <name>` builds one of them. |
| `npm test` | Builds the WASM packages, then runs the Angular unit tests once |
| `npm run test:wasm` | Calls the WASM packages from Node. Run `npm run wasm` first after a change of the Rust code. |
| `npm run test:e2e` | Checks the last production build in Chromium |
| `npm run lint` | Checks code and formatting in `app/` |
| `npm run check:rust` | Checks Rust formatting, runs clippy for both targets, and runs the native tests |
| `npm run coverage:rust` | Measures how many lines of the Rust parsers and of the rules for joining, matching and the area tree the tests run. Fails below 90%. |
| `npm run db:start` | Creates or starts the database in Docker, and waits until it answers |
| `npm run db:stop` | Stops the database. The data stays. |
| `npm run db:backup` | Saves the whole database as a file in `backups/` |
| `npm run db:restore -- <file>` | Restores such a file. The database from before stays under another name. Stop the server first. |
| `npm run import:osm -- <region>` | Downloads the region from OpenStreetMap and stores it in the database. Run it again to update. The regions are `red-river-gorge` and `falls-of-lana`. |
| `npm run import:openbeta -- <region>` | The same for [OpenBeta](https://openbeta.io/). Both imports then work out which climbs and areas are the same in both sources. |
| `npm run import:commons -- <region>` | Asks [Wikimedia Commons](https://commons.wikimedia.org/) for the credits and the image addresses of the photos that have a line, and saves a [copy](#the-database) of each new or replaced photo. Run it after each `import:osm`. Red River Gorge has no such photo. |
| `npm run import:map -- <region>` | Cuts the [map](#the-database) of the region out of the newest build of [Protomaps](https://docs.protomaps.com/basemaps/downloads), which is made from OpenStreetMap each day. Needs Docker and a network, and loads about 10 MB. Run it again for a newer map. |
| `npm run server` | Starts the [server](#the-server) on `http://127.0.0.1:3000`. Ctrl+C ends it. |
| `npm run check:packs` | Compares every answer from [packs](#packs), and a sample of searches, with the answer of the server, for all data in the database, and reports crags that are on no map. Needs `npm run server`, and `npm run wasm` after a change of the Rust code. `-- <id>` checks only one area. Run it after importing a new region. |
| `npm run test:db` | Runs the tests of the imports and of the server that need the database, each in a database of its own |
| `npm run android:apk` | Builds a debug APK from the last production build |
| `npm run android:run` | Installs and starts the last production build on an emulator or phone. `-- --target <id>` selects the device; `adb devices` lists the IDs. |

`test:e2e`, `android:apk` and `android:run` don't rebuild the web app, so run `npm run build` before them.

## The database

PostgreSQL 18 with PostGIS runs in the container `beta-bank-db`, reachable only from this computer (`127.0.0.1:5432`) and limited to 512 MB of memory. Its data is in the Docker volume of the same name. The import applies the [migrations](crates/beta-ingest/migrations/) by itself.

- **License:** the database is under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/), not under the MIT license of the code. A copy that you pass on stays under the ODbL and needs the attribution "[© OpenStreetMap contributors](https://www.openstreetmap.org/copyright), OpenBeta". The table `openbeta_object` alone is [CC0](https://creativecommons.org/publicdomain/zero/1.0/). The table `commons_photo` has the author and the license of each photo. The images are in files, see below.
- **Regions:** each import changes only its own [region](docs/designs/phase-1f-topo-viewer.md#two-regions). USA is above both.
- **Saved answers:** each import saves the answer of the server in `target/osm/`, `target/openbeta/` or `target/commons/`. The files in `target/osm/` contain the names of mappers, so don't pass them on. `--file <path>` imports one again.
- **Matches:** once the region has OpenBeta data, each import writes all climbs and areas that are the same in both sources to a file in `target/matches/`, with the names and grades of both. It contains OpenStreetMap data, so the ODbL applies to it too. The rules are in the [design](docs/designs/phase-1b-openbeta-import.md#which-climbs-are-the-same).
- **Area tree:** once the region has OpenBeta data, each import also stores which area contains which areas and climbs. The rules are in the [design](docs/designs/phase-1c-read-api.md#how-the-tree-is-made). A database that was filled before this update has no tree yet: run one of the two imports again. A saved answer is enough.
- **Too many objects gone:** an import stops if more than 10% of the region, and more than 20 objects, are gone from its source. The import from OpenBeta also stops if the region has fewer climbs than it says, by the same limits. Read the report. If the change is real, run the command that it prints.
- **Backups:** `npm run db:backup` before each import, and before you delete the volume of the database. A new import gives the same climbs, but new IDs, and only a backup keeps the old ones. The files are in `backups/`, which Git ignores. Nothing makes them by itself. They contain the database, so the same license applies to them. If `db:restore` says that something is connected to the database, stop the server and every other program that uses it, such as a database tool. It prints the command that deletes the old database. After a restore, run `import:commons` for each region: since the backup, a photo can have been deleted or replaced on Commons. Then run `import:map` for each region: the backup can name a map file that is not in the folder.
- **Copies of the photos:** `import:commons` saves the images in `data/photos/`, at most 1920 pixels wide, for [packs](#packs). Git ignores the folder, and `BETA_PHOTOS=<folder>` sets another one. Each photo has its own author and license, in the table `commons_photo`. A backup does not contain the images: after `db:restore` on another computer, `import:commons` loads those that are missing. `--file` loads no image, because Commons would send that of today.
- **Map files:** `import:map` saves the map of a region in `data/maps/`, as one [PMTiles](https://docs.protomaps.com/pmtiles/) file with at most 25 MB. Git ignores the folder, and `BETA_MAPS=<folder>` sets another one. A file never changes, and old ones stay, about 10 MB for each import. They contain data from OpenStreetMap (© OpenStreetMap contributors, [ODbL](https://opendatacommons.org/licenses/odbl/1-0/)) and ESA WorldCover ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), and every map must show "© OpenStreetMap contributors, Protomaps, ESA WorldCover". The page with the map must also have the [text that ESA asks for](https://esa-worldcover.org/en/data-access): "© ESA WorldCover project 2020 / Contains modified Copernicus Sentinel data (2020) processed by ESA WorldCover consortium".
- **Start again:** `docker rm --force beta-bank-db` and `docker volume rm beta-bank-db` delete the database. A new one gives every climb a new ID, so make a backup first.

## The server

`npm run server` answers questions about the areas and climbs in the database, as JSON. It needs `db:start` and data from both imports. The app gets all its data from it, at the fixed address `http://127.0.0.1:3000`:

- **In the browser:** `npm run server` in one terminal, and `npm start` in another one.
- **On a phone with a USB cable:** this address leads to the computer after one more command, which must be repeated after the phone was disconnected:

  ```sh
  adb reverse tcp:3000 tcp:3000
  ```

  Tested on 2026-12-25 with a Pixel 9 Pro, Android API 37 and WebView 159.

The app keeps each answer for 5 minutes. After a new import, reload the page or start the app again to see the new data at once. The pages of a downloaded area always come from the download: tap "Update" on the page "Downloads" to see new data there.

| Request | Answer |
|---|---|
| `GET /v1/areas` | The areas with nothing above them, today only USA, and the area that the app opens first. With both regions this is USA too. |
| `GET /v1/areas/<id>` | One area, the paths to it from the top, the areas and climbs directly in it, and their photos |
| `GET /v1/routes/<id>` | One climb with the values of each source, the paths to it, its photos, and what a climber must know, such as grades that disagree |
| `GET /v1/photos/<name>` | One photo with its credit, the addresses of its images, and the lines of all climbs on it |
| `GET /v1/packs/<id>` | The [pack](#packs) of an area |
| `GET /v1/images/<name>` | One copy of a photo. The name is in the pack. |
| `GET /v1/map` | All crags with their positions, and the current map file of each region |
| `GET /v1/maps/<name>` | A map file, or the part that the header `Range` asks for |
| `GET /v1/search?q=<text>` | The [climbs and areas](#search) with this name |

Start at the top, and follow the `id` of an area down to a climb:

```sh
curl http://127.0.0.1:3000/v1/areas
```

- **License:** every JSON answer contains its license, the ODbL, and the attribution that a client must show. Each photo has its own author and license, and a client must show them next to it. A map file also contains data under CC BY 4.0, and does not say so itself: see [Map files](#the-database).
- **Images:** the app loads them directly from Wikimedia, which then sees the IP address of the phone. In a downloaded area, they are the copies from this server.
- **Text:** anyone can edit the sources, so show all text as plain text and never as HTML.
- **Other web pages:** every web page may read the answers, because the data is public (`Access-Control-Allow-Origin: *`).
- **Address:** only this computer can reach the server. `BETA_LISTEN=<address>:<port>` changes that, but there is no TLS, no login and no limit on requests.
- **Format:** the designs of [Phase 1c](docs/designs/phase-1c-read-api.md#the-json-format), [Phase 1d](docs/designs/phase-1d-area-and-climb-screens.md#changes-to-the-json-format) and [Phase 1f](docs/designs/phase-1f-topo-viewer.md#the-json-format) describe all fields. [`fixtures/api/`](fixtures/README.md#api) has whole answers.

### Search

`/v1/search` finds climbs and areas by name, and climbs by grade, type and photo lines. For example, all sport climbs from 5.10a to 5.11a whose name contains "wall":

```sh
curl "http://127.0.0.1:3000/v1/search?q=wall&types=sport&routes=yds:5.10a:5.11a"
```

- **Values:** the [design](docs/designs/phase-2d-search-and-filters.md#the-request) describes all of them. A value that can't be read gives HTTP 400.
- **Limit:** each list has at most 100 entries, and the count of all.
- **Memory:** the first search reads all climbs and keeps an index of them, which needs about 12 MB today. The first search after each import makes it again, in about half a second, and other requests wait for that long.

### Packs

A pack has the source data of an area and of everything in it, for use without a network: the objects from OpenStreetMap and OpenBeta, the area tree, and the credits of the photos. The [design](docs/designs/phase-2a-region-packs.md#the-format-of-a-pack) describes the format. The crate `beta-pack` reads it, natively and as WASM, and gives the same answers as the server.

- **Size:** Kentucky has 3.4 MB, or 0.6 MB compressed. The images are separate downloads, and the pack has the size of each one.
- **Limit:** an area with more than 10,000 climbs gives HTTP 422.
- **License:** a pack is under the ODbL, as the database. Each photo has its own license, and so has each [map file](#the-database).

## Check the app on Android

CI builds the APK but doesn't run it. Check it by hand at the end of each phase and after updating tool versions:

1. Start an emulator with API 37, or connect a phone with [USB debugging](https://developer.android.com/studio/debug/dev-options) turned on.
2. Run `npm run build`, then `npm run android:run`.
3. Start the server and connect it to the phone, as in [The server](#the-server).
4. The app must open "USA" with Kentucky and Vermont, if both regions are imported. The bottom of the page must show the `beta-core` version and the current commit. `-dirty` after the commit means that tracked files had uncommitted changes.
5. Walk down to Red River Gorge and "Long Wall", scroll, and open a climb. Go back with the gesture or button of the system: the list must be at its old position.
6. Go back to the first page, and then once more: the app must go into the background.
7. Walk to "The Box" in Vermont: through "2. Central Vermont", "Lake Dunmore/Falls of Lana", "Box, The" and "The North Overhangs". It must have two photos, each with its credit and one yellow line. Open the second one, zoom in with two fingers, and tap the lower part of the yellow line: "The Box" and "The Box (Left)" must be offered. Open one, and go back twice with the gesture of the system: first to the photo with the same choice, and then to the climb.
8. Open "Settings" and choose French and feet. Go back: the grades must have `≈`. Swipe the app away and start it again: the choice must still be there. Choose "As recorded" again at the end.
9. Stop the server and start the app again: it must say "Can't reach the server". After the server has started, "Try again" must work.
10. Tap "Search" and type "creap show", with this typo: three climbs "Creep Show" must be under "Similar names". Open one and go back with the gesture of the system: the same results must be there. Delete the text, open "Filters", and choose routes from 5.10a to 5.11a: with both regions, the list must have about 900 climbs.
11. Open Vermont, tap "Download this area", and agree to the map and 4 photos with 10.2 MB. Turn on airplane mode, swipe the app away, and start it again: the page must list Vermont. Walk to "The Box" as in step 7: both photos must have their lines and credits, and the page the date of the download. "USA" must say "This page is not in your downloads."
12. Still in airplane mode, and without the USB cable, which also leads to the server, search for "box": "The Box" must be under "In your downloads", and the other block must say "Can't reach the server."
13. Still in airplane mode, open "Falls of Lana" and tap "Map": all its crags must be on the screen, with roads around them. Zoom in with two fingers until footpaths are visible, and tap a crag: it must be in the list below the map, with the date of the download. Open it and go back: the map must have the same view. Tap the button with the dot, and allow the precise location: outside, a blue dot must appear where you are, after a minute at most.
14. Turn airplane mode off. On the page "Downloads", tap "Update": it must not ask anything. Then delete the download. `adb shell run-as dev.local.betabank ls -R files/downloads` must show no file of it.

- **Memory:** the emulator needs about 3 GB of free memory. On a computer with 8 GB, use a phone.
- **APKs from CI:** they are signed with a different key than local builds. Run `adb uninstall dev.local.betabank` before switching between the two. This deletes the app's data.

## Check the app on an old browser

The app must work on Chromium 119, the oldest version of the Android WebView that it supports. `test:e2e` uses a current Chromium, and so does CI. Run the same tests by hand on the old one after changes to the styles, after an update of Angular, and before a release:

1. Download Chromium 119 and check its SHA-256:

   | System | Download | SHA-256 |
   |---|---|---|
   | Linux | [chromium-linux.zip](https://cdn.playwright.dev/builds/chromium/1084/chromium-linux.zip) (163 MB) | `0a61e647350e8745c830ef726cf6a99b1655abec9476bd83b8a03b6dcd41eaaa` |
   | Windows | [chromium-win64.zip](https://cdn.playwright.dev/builds/chromium/1084/chromium-win64.zip) (127 MB) | `9d46411a51ffa07440527e9b6c860b1fe8a80dec07f56d3a5a31c0d8128dfabc` |

2. Unpack it.
3. Run the tests from `app/`, with your own folder. On Linux:

   ```sh
   npm run build
   E2E_CHROMIUM=<folder>/chrome-linux/chrome npm run test:e2e
   ```

   On Windows, in PowerShell:

   ```powershell
   npm run build
   $env:E2E_CHROMIUM = '<folder>\chrome-win\chrome.exe'
   npm run test:e2e
   Remove-Item Env:E2E_CHROMIUM
   ```

This old version has known security holes, so use it only for these tests.

## Update the tools

Tool and action versions are pinned and don't update by themselves. At the start of each phase, check for new versions by hand, then run CI and the Android check.

## License

The code is under the [MIT license](LICENSE). Climbing data has its own licenses, see [the spec](docs/FEATURES.md#2-open-climbing-data-sources-research). In this repo:

- **The database:** the database is under the ODbL, see [The database](#the-database).
- **Test data:** the records in [`fixtures/`](fixtures/README.md) come from OpenStreetMap (© OpenStreetMap contributors, [ODbL](https://opendatacommons.org/licenses/odbl/1-0/)), OpenBeta and Wikimedia Commons. The map there is a cut of a Protomaps build, with data from OpenStreetMap and ESA WorldCover ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). They are not under the MIT license of the code.
- **Symbols of the map:** [`app/public/map/`](app/public/map/symbols-LICENSE.txt) contains the symbols of Protomaps, which are made from [tangrams/icons](https://github.com/tangrams/icons), © 2017 Mapzen, under their own MIT license.
- **Grade tables:** [`crates/beta-core/data/sandbag/`](crates/beta-core/data/sandbag/README.md) contains OpenBeta's tables under their own MIT license.
