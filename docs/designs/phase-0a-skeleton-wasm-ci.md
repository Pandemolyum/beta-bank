# Phase 0a: Repo Skeleton, WASM Build and CI

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-13
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

Beta Bank is an app for outdoor climbers. It stores climbing areas, routes and topos (photos with route lines drawn on them) for offline use, and its route data comes from OpenStreetMap (OSM). Android is the first target. The same build can also run as a web app in a desktop browser.

The project has a [spec](../FEATURES.md) and a [build plan](PLAN-OVERVIEW.md) but no code. This design creates the empty project: three Rust crates, an Angular app packaged for Android with Capacitor, and the build that lets the app call Rust code compiled to WebAssembly (WASM). It also adds automated checks on GitHub Actions.

It ends with one small value, computed in Rust, shown on an Android emulator. Seeing that value confirms that the build path from Rust source to an Android emulator works for a plain text value.

This is the first of two designs for [Phase 0](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features). It covers step 1 of the plan. The second design, Phase 0b, covers steps 2 to 4: domain types, length and grade parsing, grade conversion and the topo path codec, which reads and writes the text format for route lines on photos. Phase 0b depends on three things from this design:

*   the `beta-core` crate, and the module that exports its functions to TypeScript
*   the command that builds the WASM package
*   the test runner that calls the WASM package from Node

## The Problem

Beta Bank keeps its domain logic in one Rust crate, `beta-core`. The server uses it as native code and the app uses it as WASM. This avoids writing grade and path rules twice, but it adds build steps between a Rust change and the app. Two of those steps can fail without an error: the package can lack our functions, and the production build can leave out the `.wasm` file (see [Loading the package in the app](#loading-the-package-in-the-app)).

We tested the steps from Rust to WASM on 2026-12-13 with a throwaway crate (wasm-pack 0.15.1, wasm-bindgen 0.2.130, Rust 1.100.1, edition 2024, Node 26.15.0):

| Test | Result | Consequence |
|---|---|---|
| Put the exports behind an optional `wasm` feature and build without it | The build reports success, but the package exports none of our functions. | A forgotten flag gives no error. The commands in [rust-core.md](../../.claude/rules/rust-core.md) and the [build-wasm skill](../../.claude/skills/build-wasm/SKILL.md) would have this fault, because neither turns a feature on. |
| Select the exports by build target instead of a feature | The package exports our functions. A native crate that uses the library has no `wasm-bindgen` dependency. | No flag is needed, so this design uses it. |
| Return a 64-bit integer from Rust | It arrives in TypeScript as `bigint`, not `number`. | Phase 0b must choose how OSM IDs cross the boundary. |
| Cause a Rust panic | JavaScript gets `RuntimeError: unreachable`, without the panic message. | A crash in the app would give no useful error text. |
| Call a simple function after the panic | It still works. | The app can keep calling functions that keep no state. Functions that keep state are untested. |
| Build a crate that uses edition 2024 | It works. | Edition 2024 does not require the fallback in [Alternative J](#alternative-j-cargo-build-with-wasm-bindgen-cli-instead-of-wasm-pack). |

Two more problems affect anyone who clones the repo:

*   The app imports generated WASM files that are not in git. Until they are built, the app does not compile.
*   No tool versions are recorded. A build that works today can fail after an update to Rust, Node, wasm-pack or the Android tools.

Every app feature that uses `beta-core` depends on this path. A fault found now involves one trivial function. In Phase 1 the same fault would be mixed in with parsing, data and screens.

## Goals

1.  **Rust value on an Android emulator.** The emulator shows the `beta-core` version and the git commit it was built from. The commit helps to spot an outdated WASM file, within the limits listed in [Risks & Mitigations](#risks--mitigations). This is checked by hand.
2.  **One setup command.** On a fresh clone with the documented tools installed, one command produces everything the app needs. Build, lint and tests then pass without further manual steps.
3.  **Same commands locally and in CI.** CI calls the same scripts a developer runs. There is no second copy of the build steps.
4.  **Checks on every pull request and every push to `main`:**
    *   Rust: formatting, clippy for the native and WASM targets, and native tests
    *   WASM: the package builds, and a Node test calls a function in it
    *   Angular: lint, tests and production build
    *   Android: a debug APK builds
5.  **Silent failures become visible.** CI fails if the WASM package lacks a function that the app needs, or if the production web build cannot load the `.wasm` file.
6.  **Recorded versions.** Rust, wasm-pack, Node, the JDK and the Android SDK each have their version recorded in the repo. `Cargo.lock` and `package-lock.json` are committed.
7.  **Project instructions match the code.** [CLAUDE.md](../../CLAUDE.md), [rust-core.md](../../.claude/rules/rust-core.md) and the [build-wasm](../../.claude/skills/build-wasm/SKILL.md) and [android-run](../../.claude/skills/android-run/SKILL.md) skills use the real commands.
8.  **Clear message on an outdated WebView.** On a device below the minimum WebView version, the app shows a page that explains how to update it.

## Non-Goals

*   Domain types, parsing, grade conversion and the topo path codec. These are in Phase 0b.
*   Automatic generation of TypeScript types from Rust types. Only plain text crosses the boundary here, so Phase 0b sets this up with the first structured type.
*   User-facing screens. The app has one placeholder page.
*   Android tests in CI, on an emulator or a device.
*   Working server or ingest code. `beta-server` and `beta-ingest` are stubs that compile and use `beta-core`.
*   A database, deployment, release signing or a Play Store listing.
*   iOS.

## Open Questions

*   **Final Android application ID:** the project starts with the placeholder `dev.local.betabank`. The real ID must be chosen before the first Google Play upload, because it is permanent after that. It should also be chosen before anyone keeps real data in a test install: an app with a new ID installs as a separate app and cannot read the old app's data.
*   **Branch protection:** CI does not stop a failed pull request from being merged until the repo owner adds a rule on `main` that requires the `rust`, `web` and `android` jobs. Do this once the workflow has run for the first time.
*   **Old `.wasm` files in browsers:** the file name does not change between builds, so a browser can keep an old file after a web deployment. Solve this before the first web deployment.
*   **Older Android WebViews:** answered on 2026-12-25. The minimum set in [Android project](#android-project) is 119, from [Angular's support policy](https://angular.dev/reference/versions#browser-support). All browser tests pass on Chromium 119, with the first screens of [Phase 1d](phase-1d-area-and-climb-screens.md#the-old-browser). It has the same engine as a WebView of this version, but the Android parts are not tested. [`README.md`](../../README.md#check-the-app-on-an-old-browser) says how to repeat the check.

## Critical User Journeys (CUJs)

### CUJ 1: Set up a fresh clone

*   **Given**: a new clone on a machine with the documented tools installed, and no generated files
*   **When**: the developer runs the setup command
*   **Then**: the WASM package exists, and the app's build, lint and tests pass

### CUJ 2: Change `beta-core` and see it in the app

*   **Given**: a working setup
*   **When**: the developer changes a `beta-core` function, runs `npm run build` and then runs the app on an emulator with `npm run android:run`
*   **Then**: the screen shows the new value and the current commit, with `-dirty` if the change is not committed

### CUJ 3: Open a pull request that breaks the WASM package

*   **Given**: a pull request where the Rust code compiles, but a function that the app needs is no longer exported
*   **When**: CI runs
*   **Then**: the app does not compile and the error names the missing function, although the native tests pass

## Technical Plan (Architecture)

### Build flow

The WASM path, on the right, was tested on 2026-12-13 with throwaway projects, up to the value appearing in the app on an API 37 emulator. The scripts and the server crates do not exist yet.

```text
crates/beta-core/src
   |
   +------------------------------+
   |                              |
   | native build                 | wasm-pack 0.15.1,
   |                              | BETA_COMMIT=<git commit>
   v                              v
beta-server, beta-ingest       app/src/wasm/beta-core/   (generated, not in git)
(stubs)                           |                  |
                                  | .js and .d.ts    | .wasm
                                  | (imported)       | (copied as an asset)
                                  v                  v
                               ng build -------> app/dist/app/browser/
                                                     |
                                  +------------------+
                                  |                  |
                                  | Playwright       | cap sync
                                  v                  v
                               Chromium check     app/android --> debug APK
```

### Rust workspace

The root `Cargo.toml` defines a workspace with three crates that share edition 2024 and the MIT license.

| Crate | Contents in this phase |
|---|---|
| `beta-core` | `version()` as a plain Rust function, plus the boundary module. Built as a normal Rust library for the server and as a WASM library for the app. |
| `beta-server` | A program that prints the `beta-core` version. Axum is added in [step 7](PLAN-OVERVIEW.md#phase-1-read-only-data-path). |
| `beta-ingest` | The same stub as `beta-server`. |

The commit is information about the app build, so only the boundary module has it. `buildCommit()` returns the value of the `BETA_COMMIT` environment variable at compile time, or `unknown` if it was not set. Cargo rebuilds the crate when the value changes.

### The boundary between Rust and TypeScript

One module, `boundary`, holds everything exported to TypeScript. It is compiled only for the `wasm32-unknown-unknown` target, and the crates it needs (`wasm-bindgen` and the panic hook) are dependencies for that target only. The server is a native build, so it has no JavaScript bindings. A WASM build always includes the module, so there is no flag to forget.

In this phase the boundary exports:

| TypeScript name | Returns |
|---|---|
| `coreVersion()` | `string` |
| `buildCommit()` | `string` |

It also installs a panic hook when the module loads. The hook writes Rust's error text and location to the browser console. In our test it increased the release `.wasm` file from about 14 KB to 19 KB, uncompressed. The JavaScript error itself still only says `unreachable`.

The hook is for finding bugs, not for handling bad input. Functions added in Phase 0b must never panic on input data. They return an error, or a value that marks the input as unreadable, such as a grade that cannot be parsed.

### Building the WASM package

A Node script, `app/scripts/build-wasm.mjs`, is the only place that calls wasm-pack. It does the following:

1.  Checks that wasm-pack is installed in exactly the recorded version. If not, it prints `cargo install wasm-pack --version <version> --locked` and exits with an error.
2.  Reads the current git commit, shortened to 12 characters. It adds `-dirty` if tracked files have uncommitted changes, and uses `unknown` if git is not available.
3.  Runs wasm-pack with `--target web` and the output folder `app/src/wasm/beta-core`. If wasm-pack fails, the script exits with an error, so `npm run build` never continues with an old package.
4.  Prints the size of the `.wasm` file, so that growth is visible.

The script does not check the exports. If one is removed or renamed, the app does not compile, because `BetaCore` imports a function that the generated type declarations no longer contain. `test:wasm` fails too.

wasm-pack downloads two more tools. It picks the `wasm-bindgen` version from `Cargo.lock`. The `wasm-opt` version (130) is fixed inside wasm-pack, so pinning wasm-pack pins it too.

### Loading the package in the app

By default, the generated code looks for the `.wasm` file next to the JavaScript file. Angular's production build does not copy it there: the build succeeds and the page then gets a 404. Two changes fix this:

*   `angular.json` lists the `.wasm` file as an asset, so it is copied to `wasm/beta_core_bg.wasm` in the build output.
*   The app passes that URL to the loader, relative to the page's base address. The same URL works on the web and in Capacitor, which serves the app from `https://localhost`.

A `BetaCore` service owns the package. No other TypeScript file imports from `src/wasm`, and a lint rule enforces this. An app initializer waits until the service has loaded the package or failed, so no screen, route guard or resolver runs before that. During the wait, the page shows a short "Loading" message. It is plain HTML inside `<app-root>` in `index.html`, and Angular replaces it when the app starts. The result is one of two states:

*   **Success:** the placeholder page shows the version and commit.
*   **Failure:** the app still starts, and the page shows the error text. Without this, a failed load would leave a blank screen.

Component tests replace `BetaCore` with a fake, so they do not load WASM. The generated package must still exist, because the TypeScript compiler needs its type declarations.

### Commands

All commands are npm scripts in `app/package.json`, run from `app/`. They are there and not in the repo root, so that the project has only one `package.json`, one lockfile and one `node_modules` folder. Steps that need logic are Node files in `app/scripts/`.

| Command | What it does |
|---|---|
| `npm run setup` | Installs npm packages and the Chromium test browser, and builds the WASM package |
| `npm run wasm` | Builds the WASM package |
| `npm run build` | Runs `wasm`, then the Angular production build |
| `npm start` | Runs `wasm`, then the development server |
| `npm test` | Runs `wasm`, then the Angular unit tests once. For watch mode, run `npm run wasm` and then `npx ng test`. |
| `npm run test:wasm` | Calls the WASM package from Node's built-in test runner |
| `npm run test:e2e` | Opens the existing production build in Chromium and checks the page |
| `npm run lint` | Checks code and formatting in the whole `app/` folder |
| `npm run check:rust` | Runs formatting, clippy for both targets, and native tests |
| `npm run android:apk` | Runs `cap sync`, which copies the existing production build into the Android project, and then builds a debug APK. |
| `npm run android:run` | Runs `npx cap run android`: copies the existing production build into the Android project, then builds, installs and starts the app on an emulator or device. `-- --target <id>` selects the device. |

`build`, `start` and `test` rebuild the WASM package first, so these commands never use an outdated one. `test:e2e`, `android:apk` and `android:run` use the last production build, so run `npm run build` before them. Running `npx ng build` directly skips the WASM step, so the [android-run skill](../../.claude/skills/android-run/SKILL.md) changes to `npm run build`.

When nothing had changed, the rebuild took about half a second in our test, with a trivial crate on a developer machine. It may take longer as the crate grows.

**Cost of this choice:** a developer who works only on Rust needs Node to use these commands. They can still run `cargo` directly.

### Android project

Capacitor generates `app/android`, which is committed because later phases edit it. Web files copied into it stay out of git, using the ignore file that Capacitor generates.

| Setting | Value | Reason |
|---|---|---|
| Application ID | `dev.local.betabank` | Placeholder, see [Open Questions](#open-questions) |
| `minSdkVersion` | 26 | Capacitor 9 default |
| `compileSdkVersion`, `targetSdkVersion` | 37 | Capacitor 9 default; tested with a throwaway project |
| `minWebViewVersion` | 119 | Lowest Chrome version that Angular 22.3 supports, based on [Angular's support policy](https://angular.dev/reference/versions#browser-support). The WASM output needs reference types, which [Chrome has supported since 96](https://caniuse.com/wasm-reference-types). |

[Capacitor's default](https://capacitorjs.com/docs/config) minimum WebView is 60. That is below the version Angular supports and below the version the WASM file needs. We have not tested what the app does there. With 119, an older device sees a static page asking the user to update Android System WebView. Capacitor shows it through its `errorPath` setting.

### Recorded tool versions

Each version is stored in the file that its own tool reads, where one exists.

| Tool | Version | Recorded in |
|---|---|---|
| Rust, with clippy, rustfmt and the WASM target | 1.100.1 | `rust-toolchain.toml`; rustup installs it automatically |
| wasm-pack | 0.15.1 | `config` section of `app/package.json` |
| Node | 26.15.0 | `app/.nvmrc` |
| JDK | 21 in CI, 21 or newer locally | CI workflow, and `README.md` for the minimum. 21 and 25 were both tested. |
| Gradle | 9.8.2 | Gradle wrapper, generated by Capacitor |
| Android SDK | 37 | `app/android/variables.gradle` |
| Crates and npm packages, including Playwright | See the lockfiles | `Cargo.lock`, `app/package-lock.json` |

`setup` does not install rustup, wasm-pack, Node, a JDK or the Android SDK. The README lists them. Each version is checked where the tool is used:

*   **Rust:** rustup installs the recorded version by itself.
*   **wasm-pack:** `build-wasm.mjs` requires the exact version before each build, because it also fixes the `wasm-opt` version.
*   **Node:** `npm ci` stops if the major version is wrong, because `app/.npmrc` turns on `engine-strict`. CI uses the exact version.
*   **JDK (21 or newer) and Android SDK:** Gradle reports a problem when it builds the APK. Web and Rust work do not need them.

### Continuous integration

One GitHub Actions workflow runs on pull requests and on pushes to `main`. It has three jobs and calls the commands above.

```text
rust:     check:rust

web:      setup -> lint -> test -> test:wasm -> build -> test:e2e -> upload app/dist
                                                                         |
                          +----------------------------------------------+
                          v
android:  npm ci -> download app/dist -> android:apk -> upload the APK
```

*   The `android` job packages the same files that Chromium tested. It needs no Rust tools.
*   `check:rust` uses `--locked`, so CI fails if `Cargo.lock` is out of date. wasm-pack cannot do this check. It rejects the flag as its own option. When the flag is passed on to cargo (`-- --locked`), wasm-pack updates an outdated `Cargo.lock` first and the build passes. We tested both. npm uses `npm ci` for the same purpose.
*   Actions are pinned to full commit hashes, because a version tag can be moved to different code. The workflow has read-only access to the repo.
*   For a pull request, the commit shown is GitHub's temporary merge commit, not the latest commit on the branch.

Running these checks does not stop a failed pull request from being merged. That needs a branch protection rule on `main`, see [Open Questions](#open-questions).

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| An export is missing or renamed | The app compile and `test:wasm`, locally and in CI | The compile error names the function. |
| The `.wasm` file is missing from the web build, or its URL is wrong | `test:e2e` in CI | CI fails. |
| Rust code behaves differently in WASM | **Not detected in this phase** | `test:wasm` will detect it once Phase 0b adds test data. |
| The WASM package is older than the Rust source | The commit on screen shows a mismatch between commits, but not between uncommitted edits | Partly prevented: some commands rebuild it and others use the last build, see [Commands](#commands). |
| The WASM package fails only in Android's WebView | **Not detected by CI.** Manual emulator check | Repeat the check at the end of Phase 0 and after each version update. |
| The WASM package loads slowly or never finishes | The page keeps showing the loading message | Accepted. The build prints the file size, so growth is visible. |
| After a panic, state kept in `beta-core` is unusable | Not detected | This phase keeps no state. The first design that does must decide how to recover, for example by loading the package again. |
| Pinned versions become outdated or insecure. CI actions pinned to a hash get no fixes by themselves. | Not detected | The README sets the rule: check for updates by hand at the start of each phase, then run CI and the emulator check. |
| A build-time download is harmful: an npm install script, or a program that wasm-pack downloads | Not detected | Partly mitigated. Lockfiles and pinned versions fix what is downloaded, and the CI workflow has read-only access to the repo. We have not checked whether wasm-pack verifies its downloads. |
| A debug APK from CI does not install over one built elsewhere, because debug signing keys are normally made per machine | Android refuses the installation (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`, seen on 2026-12-14). | Uninstall the old app first, which deletes its data. Accepted while no test install holds real data. |
| A browser keeps an old `.wasm` file after a web deployment | Not detected | **Not handled.** See [Open Questions](#open-questions). The Android app should not be affected, because its files are inside the APK. |

Scalability limits do not apply yet: this phase has no users, no data and no running server.

## Alternatives Considered

The author chose between the options in A to F. The others are technical choices made during drafting and review.

### Alternative A: Android emulator tests in CI

*   **Pros**: Would catch a WASM failure that happens only in Android's WebView. No other automated check in this design does.
*   **Cons**: Slow to run. In our test, starting the emulator took several minutes on a developer machine, and one of three runs failed because the emulator was not ready when the app was installed.
*   **Reason for Rejection**: The tests are slow, and Phase 0 has no screens to test. Reconsider this when the first screen ships in [step 8](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

### Alternative B: Check the build output with a script

*   **Pros**: Fast, and needs no browser or new dependency.
*   **Cons**: Finds the `.wasm` file on disk, but does not test the URL the app uses.
*   **Reason for Rejection**: CI would pass if the file exists but the app asks for the wrong address.

### Alternative C: Check WASM loading with an Angular unit test

*   **Pros**: Uses the test runner that Angular already sets up.
*   **Cons**: Unit tests do not use the production build. In our test, Angular's default unit tests passed without running the app's WASM loading code.
*   **Reason for Rejection**: It cannot detect a `.wasm` file missing from the production build, which is the fault this check exists for.

### Alternative D: Bash scripts for the build commands

*   **Pros**: Not tied to Node or Rust. Can hold logic with several steps, which one-line npm scripts cannot.
*   **Cons**: Do not run on Windows without WSL. Offer no built-in list of commands.
*   **Reason for Rejection**: npm scripts need no tool beyond Node and can rebuild WASM before each Angular command. Steps with logic go in Node files instead.

### Alternative E: `just` for the build commands

*   **Pros**: Short recipes that can depend on each other, and a built-in command list.
*   **Cons**: One more tool to install and pin, on every machine and in CI.
*   **Reason for Rejection**: npm scripts come with Node, which the app needs in any case.

### Alternative F: Choose the final Android application ID now

*   **Pros**: No later rename, and no risk of publishing with the placeholder.
*   **Cons**: Commits the project to a GitHub username or a domain before either is needed.
*   **Reason for Rejection**: The ID becomes permanent only at the first Google Play upload. It should also be settled before anyone keeps real data in a test install. [Open Questions](#open-questions) records both.

### Alternative G: Use wasm-pack's default file loading

*   **Pros**: No asset entry in `angular.json` and no URL in the app code.
*   **Cons**: Does not work with Angular's production build.
*   **Reason for Rejection**: Tested. The build succeeds without the `.wasm` file, and the page gets a 404.

### Alternative H: Embed the WASM file in the JavaScript as text

*   **Pros**: No separate file, so no wrong URL and no outdated browser copy.
*   **Cons**: Text encoding (base64) makes the file about a third larger. The browser must also decode it before compiling.
*   **Reason for Rejection**: The file will grow when image processing and search move into `beta-core`, and the cost grows with it.

### Alternative I: Put the exports behind an optional `wasm` feature

*   **Pros**: Matches the example in [rust-core.md](../../.claude/rules/rust-core.md). A WASM build without JavaScript bindings stays possible.
*   **Cons**: If the feature is off by default, a plain `wasm-pack build` exports nothing and reports success. If it is on by default, the server and ingest crates include JavaScript bindings unless each one turns it off, and forgetting to do so gives no error either.
*   **Reason for Rejection**: The build target already says which build needs the exports. Selecting by target avoids both faults without a flag. We have no use for a WASM build without JavaScript.

### Alternative J: `cargo build` with `wasm-bindgen-cli` instead of wasm-pack

*   **Pros**: Does not depend on wasm-pack. It is maintained today ([0.15.1](https://crates.io/crates/wasm-pack) was released on 2026-10-30), but it is one more project that the build relies on.
*   **Cons**: We would have to match the `wasm-bindgen-cli` version to `Cargo.lock` and run `wasm-opt` ourselves. wasm-pack does both.
*   **Reason for Rejection**: wasm-pack 0.15.1 worked in our tests, including with edition 2024. This stays the fallback. Only `app/scripts/build-wasm.mjs` calls wasm-pack, so switching would change that script, the pinned version and the CI install step.

### Alternative K: Put the exports in a separate crate

*   **Pros**: No flag, and no target condition in `beta-core`. The server does not depend on the second crate, so it has no JavaScript bindings.
*   **Cons**: One more crate. Attributes that generate bindings or TypeScript types normally go on the type's own definition, so Phase 0b would need wrapper types in the second crate.
*   **Reason for Rejection**: Selecting by target gives the same protection, and Phase 0b can still put these attributes on the domain types.

### Alternative L: Commit the generated WASM package

*   **Pros**: A fresh clone compiles at once, and a developer who works only on the app does not need Rust or wasm-pack.
*   **Cons**: Each Rust change adds a binary file to the git history, and two branches that change Rust conflict in it.
*   **Reason for Rejection**: The committed package can be older than the Rust source, which is the fault that rebuilding before each command avoids.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

### Order of work

1.  Rust workspace and crates (files 1 to 10). `cargo test` passes.
2.  Angular app, WASM build and `BetaCore` service (files 11 to 29). The value shows in a desktop browser.
3.  Node and browser tests (files 30 to 32). `test:wasm` and `test:e2e` pass.
4.  Android project (files 33 to 35). Check CUJ 2 on an emulator or a phone.
5.  CI (file 36). The repo owner pushes the branch and opens the pull request, because the project settings do not let Claude push. Then install the APK from CI on an emulator or a phone and check the page.
6.  Documentation and project instructions (files 37 to 46).

Commit after each step, so that a fault can be traced to one step.

### Target Files to Create/Modify

#### Rust workspace

| # | File | Action | What and why |
|---|---|---|---|
| 1 | `Cargo.toml` | Create | Workspace with members `crates/*` and resolver 3. Shared package fields: version `0.1.0`, edition 2024, license MIT, repository `https://github.com/Pandemolyum/beta-bank`, `publish = false`. One place for settings that all crates share. |
| 2 | `Cargo.lock` | Create (generated) | Pins crate versions. wasm-pack also picks the `wasm-bindgen` version from it. |
| 3 | `rust-toolchain.toml` | Create | Channel `1.100.1`, components `clippy` and `rustfmt`, target `wasm32-unknown-unknown`. rustup then uses the same compiler version on every machine. |
| 4 | `rustfmt.toml` | None | Already in git. The [format hook](../../.claude/hooks/format.sh) reads the edition from it, so it must match file 1. |
| 5 | `crates/beta-core/Cargo.toml` | Create | Library types `cdylib` (WASM) and `rlib` (Rust). `wasm-bindgen` 0.2 and `console_error_panic_hook` 0.1 are dependencies for the `wasm32-unknown-unknown` target only. No Cargo features. |
| 6 | `crates/beta-core/src/lib.rs` | Create | `version() -> &'static str` from the package version. Includes `boundary` only for the `wasm32-unknown-unknown` target. Unit test: `version()` equals the package version. |
| 7 | `crates/beta-core/src/boundary.rs` | Create | Exports `coreVersion` and `buildCommit` as strings, and installs the panic hook on load. `coreVersion` calls `version()` in `lib.rs`. `buildCommit` returns `BETA_COMMIT` from compile time, or `unknown`. Domain logic stays out of this file, so that the logic can be tested without WASM. |
| 8 | `crates/beta-server/Cargo.toml`, `crates/beta-server/src/main.rs` | Create | Depends on `beta-core`. Prints the crate name and `beta-core` version. Shows that a native program can compile against `beta-core` and call it. |
| 9 | `crates/beta-ingest/Cargo.toml`, `crates/beta-ingest/src/main.rs` | Create | Same as file 8. |
| 10 | `.gitignore` | Modify | Add `/app/src/wasm/`, so that the rule does not depend on the ignore file that wasm-pack generates. |

#### Angular app

Generate the app from the repo root:

```sh
npx @angular/cli@22.3 new app --directory app --style scss --ssr false --skip-git \
  --ai-config none --package-manager npm --defaults
cd app
npx ng add angular-eslint@22.8 --skip-confirmation
```

After the changes below, run `npx prettier --write .` once, because several generated files fail the formatting check. Apart from that, files not listed below keep their generated content and are committed: `app/tsconfig.json`, `app/tsconfig.app.json`, `app/tsconfig.spec.json`, `app/.editorconfig`, `app/.prettierrc`, `app/.vscode/*`, `app/public/favicon.ico`, `app/src/styles.scss`, `app/src/app/app.routes.ts`.

| # | File | Action | What and why |
|---|---|---|---|
| 11 | `app/package.json` | Modify | Replace the scripts with those in [npm scripts](#npm-scripts). Add `config.wasmPackVersion` = `0.15.1` and `engines.node` = `26.x`. Add the dependencies `@capacitor/core` and `@capacitor/android` (`~9.2.0`), and the development dependencies `@capacitor/cli` (`~9.2.0`), `@playwright/test` (`~1.66.0`) and `sirv-cli` (`~3.0.1`). |
| 12 | `app/package-lock.json` | Create (generated) | Pins npm package versions. |
| 13 | `app/.nvmrc` | Create | `26.15.0`. Read by nvm and by CI. |
| 14 | `app/angular.json` | Modify | Add an asset entry that copies `src/wasm/beta-core/*.wasm` to `wasm/`. Without it the production build leaves the file out. |
| 15 | `app/eslint.config.js` | Modify | Ignore `src/wasm/**`, `android/**`, `dist/**`, `.angular/**`, `playwright-report/**` and `test-results/**`, because `eslint .` reads every folder and generated files fail lint. For `src/**/*.ts` except `beta-core.ts`, forbid imports from `**/wasm/**` with `no-restricted-imports`. The WASM tests are outside `src/`, so they may import the package. |
| 16 | `app/.gitignore` | Modify | Add `/src/wasm/`, `/test-results/` and `/playwright-report/`. Prettier also reads this file, so it skips the generated WASM files. |
| 17 | `app/.prettierignore` | Create | `/android/`. Otherwise Prettier checks Android build output. |
| 18 | `app/README.md` | Delete | Generated Angular text. The root `README.md` replaces it. |
| 19 | `app/.npmrc` | Create | `engine-strict=true`, so that `npm ci` stops if the Node major version does not match `engines`. |
| 20 | `app/scripts/build-wasm.mjs` | Create | Runs the steps in [Building the WASM package](#building-the-wasm-package). Passes the output folder as an absolute path, because wasm-pack resolves a relative one from the crate folder. Always a release build, so that local and CI builds use the same profile. Uses only built-in Node modules. |
| 21 | `app/src/app/core/beta-core.ts` | Create | `BetaCore` service, see [The service](#the-betacore-service). The only file that imports the WASM package. |
| 22 | `app/src/app/core/beta-core.spec.ts` | Create | Provides a fake `BETA_CORE_LOADER`. Tests the ready state, the failed state, and that `load()` never throws. |
| 23 | `app/src/app/app.config.ts` | Modify | Add an app initializer that waits for `BetaCore.load()`, so that no screen, route guard or resolver runs before the package has loaded or failed. |
| 24 | `app/src/app/app.ts` | Modify | Read the state from `BetaCore`. |
| 25 | `app/src/app/app.html` | Replace | Heading "Beta Bank". Ready: version and commit, marked with `data-testid` values `core-version` and `core-commit`. Failed: the error text, marked `core-error`. |
| 26 | `app/src/app/app.scss` | Modify | Basic spacing only. |
| 27 | `app/src/app/app.spec.ts` | Replace | Renders the page with a fake `BetaCore`, once ready and once failed. |
| 28 | `app/src/index.html`, `app/src/main.ts` | Modify | Title "Beta Bank", and a short "Loading" message inside `<app-root>`. `main.ts` changes only in formatting. |
| 29 | `app/public/webview-outdated.html` | Create | Static page without scripts: "Beta Bank could not start. An outdated Android System WebView can cause this. Update it from the Play Store, then open the app again." Capacitor shows it for other page load errors too, so the text says "can cause". |

#### Tests outside Angular

| # | File | Action | What and why |
|---|---|---|---|
| 30 | `app/wasm-tests/smoke.test.mjs` | Create | Uses Node's built-in test runner. Reads the `.wasm` file with `fs` and passes the bytes to `init({ module_or_path: bytes })`, because the generated loader cannot fetch a file in Node. Checks that `coreVersion()` equals the version in the root `Cargo.toml`, read with `/^version = "(.+)"$/m`. Checks that `buildCommit()` is not empty and, when `CI` is set, not `unknown`. Phase 0b adds its test data here. |
| 31 | `app/playwright.config.ts` | Create | Chromium only, test folder `e2e`, `baseURL` `http://127.0.0.1:4300`. `webServer` runs `sirv dist/app/browser --host 127.0.0.1 --port 4300` with `reuseExistingServer: false`, so that an old server is never tested. `sirv` answers 404 for missing files. Do not add `--single`, which returns `index.html` instead and makes a missing `.wasm` file harder to recognize. Reporters: `list`, and `html` with `open: 'never'`. No retries, so that an unreliable test is noticed. |
| 32 | `app/e2e/wasm-loads.spec.ts` | Create | Test 1: the page shows the version from the root `Cargo.toml` (read as in `smoke.test.mjs`) and no `core-error`. The commit is not empty and, when `CI` is set, not `unknown`. It does not compare the commit with git, because the build may be older than the latest commit. Test 2: with the `.wasm` request blocked, the page shows `core-error` instead of a blank screen. |

#### Android

| # | File | Action | What and why |
|---|---|---|---|
| 33 | `app/capacitor.config.ts` | Create | ID `dev.local.betabank`, name "Beta Bank", web folder `dist/app/browser`, `android.minWebViewVersion` 119, `server.errorPath` `webview-outdated.html`. A comment says the ID is a placeholder and links to the design. |
| 34 | `app/android/**` | Create (generated) | Output of `npx cap add android`, committed with no manual changes. `capacitor.config.ts` must exist first. A production build is not needed. Its own ignore files leave out build output and copied web files. |
| 35 | `app/android/gradlew` | Check | Must be committed as executable, or CI cannot run it. |

#### CI

| # | File | Action | What and why |
|---|---|---|---|
| 36 | `.github/workflows/ci.yml` | Create | The three jobs described in [CI jobs](#ci-jobs). |

#### Documentation and project instructions

| # | File | Action | What and why |
|---|---|---|---|
| 37 | `README.md` | Create | What the project is, the tools to install with versions, the system libraries that Chromium needs (`npx playwright install-deps chromium`, after `npm run setup`), `npm run setup`, the command table and the manual emulator check. Also the update rule: check for new versions of the pinned tools at the start of each phase, then run CI and the emulator check. |
| 38 | `CLAUDE.md` | Modify | Remove the "pre-code" status. Remove *(planned)* and its legend, but mark `beta-server` as "stub until step 7" and `beta-ingest` as "stub until steps 5 and 6". Add `README.md`, `.github/workflows/` and `rust-toolchain.toml` to the folder tree. Add the real commands, including one test of each kind: `cargo test -p beta-core <name>`, `npx ng test --watch=false --filter '<name>'` and `node --test --test-name-pattern '<name>' wasm-tests`. |
| 39 | `.claude/rules/rust-core.md` | Modify | Replace the verification commands with `npm run check:rust`, `npm run wasm` and `npm run test:wasm`. Replace the `wasm` feature rule with selection by build target. Add the rule that boundary functions do not panic on input data. |
| 40 | `.claude/rules/angular.md` | Modify | Add the rule that only `BetaCore` imports the WASM package. Replace "Use the Angular CLI defaults for testing (`ng test`)" with `npm test`, which builds the WASM package first, and name `npm run lint` for lint and format. |
| 41 | `.claude/skills/build-wasm/SKILL.md` | Modify | Use `npm run wasm`, run from `app/`. Remove the `--release` option and its `argument-hint`, because every build is now a release build. Remove `Bash(wasm-pack *)` from `allowed-tools`, and the note about the missing workspace. In step 4, use `npx ng build`, because `npm run build` would build the WASM package again. |
| 42 | `.claude/skills/android-run/SKILL.md` | Modify | Reduce the steps to `npm run build`, choosing a device, and `npm run android:run -- --target <id>`. These replace the separate `/build-wasm`, `ng build`, `cap sync` and `cap run` steps. Remove `Bash(npx ng *)` and `Bash(npx cap *)` from `allowed-tools`. Keep the way the device is chosen and the rule to report build errors verbatim. |
| 43 | `.claude/agents/wasm-boundary-reviewer.md` | Modify | Replace "without a feature gate" with selection by build target. Its `cargo check` command already uses the WASM target, so it covers `boundary.rs`. |
| 44 | `docs/designs/PLAN-OVERVIEW.md` | Modify | Link step 1 to this design, and say there that `beta-server` and `beta-ingest` start as stubs. Add three notes, so that later phases see them: test an older WebView before step 8, solve old `.wasm` files in browsers before the first web deployment, and choose the final application ID before anyone keeps real data in a test install. Update "Last updated". |
| 45 | `docs/FEATURES.md` | Modify | Change "Planned repo layout" to "Repo layout", and say that the server and ingest crates are stubs. Update "Last updated". |
| 46 | `.claude/hooks/format.sh` | Modify | Also format `.js` and `.mjs` files under `app/`, because `npm run lint` checks them. |

### Component details

#### The `BetaCore` service

`beta-core.ts` exports these:

```ts
export interface BetaCoreApi {
  coreVersion(): string;
  buildCommit(): string;
}

export type BetaCoreState =
  | { status: 'ready'; version: string; commit: string }
  | { status: 'failed'; message: string };

// The default loader calls init({ module_or_path: url }) and returns the two functions.
// Tests provide a fake one.
export const BETA_CORE_LOADER: InjectionToken<(url: URL) => Promise<BetaCoreApi>>;

export class BetaCore {
  readonly state: Signal<BetaCoreState>;
  load(): Promise<void>;
}
```

*   **Start value:** `failed` with the message "not loaded yet". No screen sees it, because the app initializer waits for `load()`.
*   **`load()`, inside `try`:** builds the URL `wasm/beta_core_bg.wasm` relative to `document.baseURI`, calls the loader, reads both values and sets `ready`.
*   **`load()`, inside `catch`:** logs the error and sets `failed`. The message is `error.message` for an `Error`, and `String(error)` for anything else. `load()` never throws.

#### npm scripts

npm runs a `pre` script before the script it is named after, and stops if it fails.

| Script | Command |
|---|---|
| `setup` | `npm ci && playwright install --only-shell chromium && npm run wasm` |
| `wasm` | `node scripts/build-wasm.mjs` |
| `prebuild`, `prestart`, `pretest` | `npm run wasm` |
| `build` | `ng build` |
| `start` | `ng serve` |
| `test` | `ng test --watch=false` |
| `test:wasm` | `node --test wasm-tests` |
| `test:e2e` | `playwright test` |
| `lint` | `eslint . && prettier --check .` |
| `check:rust` | The four cargo commands below, joined with `&&` |
| `android:apk` | `cap sync android && node scripts/gradle.mjs assembleDebug`. The script picks the right Gradle file for the system. |
| `android:run` | `cap run android` |

`check:rust` runs:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p beta-core --target wasm32-unknown-unknown --locked -- -D warnings
cargo test --workspace --locked
```

The second clippy command is the only lint that reads `boundary.rs`.

#### CI jobs

Common settings: triggers are pull requests and pushes to `main`. Permission is `contents: read`. All commands run in `app/`. Node comes from `node-version-file: app/.nvmrc`. The concurrency group is `ci-${{ github.ref }}`, and `cancel-in-progress` is true only for pull requests, so a newer push cancels the older run there, but never on `main`. Each job has a 20 minute limit. The runner is `ubuntu-24.04`, not `ubuntu-latest`, so that the Ubuntu release changes only through a commit. GitHub can still update the installed software.

| Job | Steps |
|---|---|
| `rust` | Check out, set up Node, restore the Rust cache, `npm run check:rust` |
| `web` | Check out, set up Node, restore the Rust cache, install wasm-pack (command below), `npm run setup`, `npx playwright install-deps chromium`, `lint`, `test`, `test:wasm`, `build`, `test:e2e`, upload `app/dist`. If `test:e2e` fails, upload `app/playwright-report/`. |
| `android` (after `web`) | Check out, set up Node and JDK 21 (Temurin), `npm ci`, download the artifact to `app/dist`, `npm run android:apk`, upload `app/android/app/build/outputs/apk/debug/app-debug.apk` and keep it for 14 days |

The `web` job installs wasm-pack with:

```sh
cargo install wasm-pack --locked --version "$(node -p "require('./package.json').config.wasmPackVersion")"
```

Actions are pinned to these commits, with the version in a comment:

| Action | Version | Commit |
|---|---|---|
| `actions/checkout` | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `actions/setup-node` | v7.2.0 | `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` |
| `actions/setup-java` | v6.3.0 | `d1374f8ac74474200d16ef8ecee22c7ae7a51880` |
| `actions/upload-artifact` | v7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `actions/download-artifact` | v8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| `Swatinem/rust-cache` | v2.9.3 | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |

The runner needs no Android SDK step: [its image](https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2404-Readme.md) contains platform 37.0 and build tools 36.0.0 (checked for image version 20261129.29.1).

### Verification Plan

| Check | How | Expected result |
|---|---|---|
| CUJ 1, fresh clone | Clone into a new folder. Run `npm run setup`, `lint`, `test`, `test:wasm`, `build`, `test:e2e` and `check:rust`. | All pass with no other steps, on a machine with the tools that the README lists |
| CUJ 2, change Rust | Change the text that `version()` returns, without committing. Run `npm run build`, then `npm run android:run` with an emulator running or a phone connected. | The screen shows the new text, and the current commit with `-dirty` |
| CUJ 3, missing export | Remove `coreVersion` from `boundary.rs` on a test branch | `npm run build` fails and names `coreVersion`. `npm run test:wasm` fails too. |
| Wrong wasm-pack version | Change `config.wasmPackVersion` on a test branch, then run `npm run build` | It exits with an error and prints the install command |
| Failed WASM build | Add a syntax error to `lib.rs` on a test branch, then run `npm run build` | It exits with an error before `ng build` starts |
| Missing asset | Remove the asset entry from `angular.json` on a test branch | `test:e2e` fails. `lint`, `test`, `test:wasm` and `build` pass. |
| Server has no JS bindings | `cargo tree -p beta-server` | `wasm-bindgen` is not listed |
| Outdated WebView | Set `minWebViewVersion` to 999 on a test branch and run on an emulator or a phone | The update page shows. |
| Manual emulator check | Use an emulator with API 37, such as `Medium_Phone_API_37.0` from Android Studio, or a phone with USB debugging. Remove the app from CUJ 2 with `adb uninstall dev.local.betabank`. Download the APK from the CI run and install it with `adb install`. | The page shows the version and the commit that CI built. For a pull request, that is GitHub's temporary merge commit, not the latest commit on the branch. |
| CI | Open a pull request, then merge it | All three jobs pass on both events |

The rows that use a test branch are done once, by hand, and are not merged. They show that the build, `test:wasm` and `test:e2e` fail for the faults they are meant to catch, and that the update page appears. Lint, formatting and clippy are not tested this way.

**Emulator or phone:** on 2026-12-14 the emulator did not fit in the memory of a developer machine with 8 GB, even without Gradle running. CUJ 2 and the outdated WebView check were done on a Pixel 9 Pro (API 37, WebView 158) instead, and both passed.

There is no coverage target, because this phase has almost no logic. Phase 0b sets one for the parsers.

--------------------------------------------------------------------------------

<!-- Provenance: Indicates initial structural drafting via EGM. -->

*Drafted with EGM*
