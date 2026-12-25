# Beta Bank

A mobile-first, offline-capable app for outdoor climbers: areas, routes and topos (photos with route lines drawn on them), built on open data from OpenStreetMap and Wikimedia Commons. Android comes first. The same build also runs as a web app.

The project is at an early stage: two commands import the climbs of Red River Gorge from OpenStreetMap and OpenBeta into a database, and a server answers questions about them, but the app still shows one placeholder page. See the [feature spec](docs/FEATURES.md) and the [build plan](docs/designs/PLAN-OVERVIEW.md).

## Set up

Install these tools first:

| Tool | Version | Needed for |
|---|---|---|
| [rustup](https://rustup.rs/) | Any recent version. It installs the Rust version in [`rust-toolchain.toml`](rust-toolchain.toml) by itself. | Everything |
| [Node](https://nodejs.org/) | 26 (CI uses the version in [`app/.nvmrc`](app/.nvmrc)) | Everything |
| [wasm-pack](https://crates.io/crates/wasm-pack) | Exactly 0.15.2: `cargo install wasm-pack --version 0.15.2 --locked` | Everything except `check:rust` |
| [cargo-llvm-cov](https://crates.io/crates/cargo-llvm-cov) | 0.9.4: `cargo install cargo-llvm-cov --version 0.9.4 --locked` | Only `coverage:rust` |
| [Docker](https://docs.docker.com/engine/install/) | Any recent version | The database: `db:start`, `import:osm`, `import:openbeta`, `server` and `test:db` |
| JDK | 21 or newer | Android |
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
| `npm run setup` | Installs npm packages and the Chromium test browser, and builds the WASM package |
| `npm start` | Builds the WASM package, then starts the development server on `http://localhost:4200` |
| `npm run build` | Builds the WASM package, then the production web app |
| `npm run wasm` | Builds only the WASM package |
| `npm test` | Builds the WASM package, then runs the Angular unit tests once |
| `npm run test:wasm` | Calls the WASM package from Node |
| `npm run test:e2e` | Checks the last production build in Chromium |
| `npm run lint` | Checks code and formatting in `app/` |
| `npm run check:rust` | Checks Rust formatting, runs clippy for both targets, and runs the native tests |
| `npm run coverage:rust` | Measures how many lines of the Rust parsers and of the rules for joining, matching and the area tree the tests run. Fails below 90%. |
| `npm run db:start` | Creates or starts the database in Docker, and waits until it answers |
| `npm run db:stop` | Stops the database. The data stays. |
| `npm run import:osm -- red-river-gorge` | Downloads the region from OpenStreetMap and stores it in the database. Run it again to update. |
| `npm run import:openbeta -- red-river-gorge` | The same for [OpenBeta](https://openbeta.io/). Both imports then work out which climbs and areas are the same in both sources. |
| `npm run server` | Starts the [server](#the-server) on `http://127.0.0.1:3000`. Ctrl+C ends it. |
| `npm run test:db` | Runs the tests of the imports and of the server that need the database, each in a database of its own |
| `npm run android:apk` | Builds a debug APK from the last production build (Linux and macOS only) |
| `npm run android:run` | Installs and starts the last production build on an emulator or phone. `-- --target <id>` selects the device; `adb devices` lists the IDs. |

`test:e2e`, `android:apk` and `android:run` don't rebuild the web app, so run `npm run build` before them.

## The database

PostgreSQL 18 with PostGIS runs in the container `beta-bank-db`, reachable only from this computer (`127.0.0.1:5432`) and limited to 512 MB of memory. Its data is in the Docker volume of the same name. The import applies the [migrations](crates/beta-ingest/migrations/) by itself.

- **License:** the database is under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/), not under the MIT license of the code. A copy that you pass on stays under the ODbL and needs the attribution "[© OpenStreetMap contributors](https://www.openstreetmap.org/copyright), OpenBeta". The table `openbeta_object` alone is [CC0](https://creativecommons.org/publicdomain/zero/1.0/).
- **Saved answers:** each import saves the answer of the server in `target/osm/` or `target/openbeta/`. The files in `target/osm/` contain the names of mappers, so don't pass them on. `--file <path>` imports one again.
- **Matches:** once the region has OpenBeta data, each import writes all climbs and areas that are the same in both sources to a file in `target/matches/`, with the names and grades of both. It contains OpenStreetMap data, so the ODbL applies to it too. The rules are in the [design](docs/designs/phase-1b-openbeta-import.md#which-climbs-are-the-same).
- **Area tree:** once the region has OpenBeta data, each import also stores which area contains which areas and climbs. The rules are in the [design](docs/designs/phase-1c-read-api.md#how-the-tree-is-made). A database that was filled before this update has no tree yet: run one of the two imports again. A saved answer is enough.
- **Too many objects gone:** an import stops if more than 10% of the region, and more than 20 objects, are gone from its source. The import from OpenBeta also stops if the region has fewer climbs than it says, by the same limits. Read the report. If the change is real, run the command that it prints.
- **Start again:** `docker rm --force beta-bank-db` and `docker volume rm beta-bank-db` delete the database. A new one gives every climb a new ID.

## The server

`npm run server` answers questions about the areas and climbs in the database, as JSON. It needs `db:start` and data from both imports. The app does not use it yet.

| Request | Answer |
|---|---|
| `GET /v1/areas` | The areas with nothing above them. Today this is only USA. |
| `GET /v1/areas/<id>` | One area, the paths to it from the top, and the areas and climbs directly in it |
| `GET /v1/routes/<id>` | One climb with the values of each source, and the paths to it |

Start at the top, and follow the `id` of an area down to a climb:

```sh
curl http://127.0.0.1:3000/v1/areas
```

- **License:** every answer contains its license, the ODbL, and the attribution that a client must show.
- **Text:** anyone can edit the sources, so show all text as plain text and never as HTML.
- **Address:** only this computer can reach the server. `BETA_LISTEN=<address>:<port>` changes that, but there is no TLS, no login and no limit on requests.
- **Format:** the [design](docs/designs/phase-1c-read-api.md#the-json-format) describes all fields.

## Check the app on Android

CI builds the APK but doesn't run it. Check it by hand at the end of each phase and after updating tool versions:

1. Start an emulator with API 37, or connect a phone with [USB debugging](https://developer.android.com/studio/debug/dev-options) turned on.
2. Run `npm run build`, then `npm run android:run`.
3. The page must show the `beta-core` version and the current commit. `-dirty` after the commit means that tracked files had uncommitted changes.

- **Memory:** the emulator needs about 3 GB of free memory. On a computer with 8 GB, use a phone.
- **APKs from CI:** they are signed with a different key than local builds. Run `adb uninstall dev.local.betabank` before switching between the two. This deletes the app's data.

## Update the tools

Tool and action versions are pinned and don't update by themselves. At the start of each phase, check for new versions by hand, then run CI and the Android check.

## License

The code is under the [MIT license](LICENSE). Climbing data has its own licenses, see [the spec](docs/FEATURES.md#2-open-climbing-data-sources-research). In this repo:

- **The database:** the database is under the ODbL, see [The database](#the-database).
- **Test data:** the records in [`fixtures/`](fixtures/README.md) come from OpenStreetMap (© OpenStreetMap contributors, [ODbL](https://opendatacommons.org/licenses/odbl/1-0/)), OpenBeta and Wikimedia Commons. They are not under the MIT license of the code.
- **Grade tables:** [`crates/beta-core/data/sandbag/`](crates/beta-core/data/sandbag/README.md) contains OpenBeta's tables under their own MIT license.
