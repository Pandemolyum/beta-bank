# Beta Bank

A mobile-first, offline-capable app for outdoor climbers: areas, routes and topos (photos with route lines drawn on them), built on open data from OpenStreetMap and Wikimedia Commons. Android comes first. The same build also runs as a web app.

The project is at an early stage: the shared Rust code can read climbing records, but the app shows one placeholder page. See the [feature spec](docs/FEATURES.md) and the [build plan](docs/designs/PLAN-OVERVIEW.md).

## Set up

Install these tools first:

| Tool | Version | Needed for |
|---|---|---|
| [rustup](https://rustup.rs/) | Any recent version. It installs the Rust version in [`rust-toolchain.toml`](rust-toolchain.toml) by itself. | Everything |
| [Node](https://nodejs.org/) | 26 (CI uses the version in [`app/.nvmrc`](app/.nvmrc)) | Everything |
| [wasm-pack](https://crates.io/crates/wasm-pack) | Exactly 0.15.2: `cargo install wasm-pack --version 0.15.2 --locked` | Everything except `check:rust` |
| [cargo-llvm-cov](https://crates.io/crates/cargo-llvm-cov) | 0.9.4: `cargo install cargo-llvm-cov --version 0.9.4 --locked` | Only `coverage:rust` |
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
| `npm run coverage:rust` | Measures how many lines of the Rust parsers the tests run. Fails below 90%. |
| `npm run android:apk` | Builds a debug APK from the last production build (Linux and macOS only) |
| `npm run android:run` | Installs and starts the last production build on an emulator or phone. `-- --target <id>` selects the device; `adb devices` lists the IDs. |

`test:e2e`, `android:apk` and `android:run` don't rebuild the web app, so run `npm run build` before them.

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

- **Test data:** the records in [`fixtures/`](fixtures/README.md) come from OpenStreetMap (© OpenStreetMap contributors, [ODbL](https://opendatacommons.org/licenses/odbl/1-0/)), OpenBeta and Wikimedia Commons. They are not under the MIT license of the code.
- **Grade tables:** [`crates/beta-core/data/sandbag/`](crates/beta-core/data/sandbag/README.md) contains OpenBeta's tables under their own MIT license.
