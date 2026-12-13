# Phase 0a: Repo Skeleton, WASM Build and CI

*   **Author:** Pandemolyum
*   **Status:** Draft
*   **Date:** 2026-12-13

--------------------------------------------------------------------------------

## Overview

Beta Bank has a spec and a build plan but no code. This design creates the empty project: three Rust crates, an Angular app packaged for Android with Capacitor, and the build that lets the app call Rust code compiled to WebAssembly (WASM). It also adds automated checks on GitHub Actions.

It ends with one small value, computed in Rust, shown on an Android emulator. That value proves that every step between the Rust source and the phone screen works.

This is the first of two designs for [Phase 0](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features). It covers step 1 of the plan. The second design, Phase 0b, covers steps 2 to 4: domain types, length and grade parsing, grade conversion and the topo path codec. Phase 0b depends on three things from this design:

*   the `beta-core` crate, and the module that exports its functions to TypeScript
*   the command that builds the WASM package
*   the test runner that calls the WASM package from Node

## The Problem

Beta Bank keeps its domain logic in one Rust crate, `beta-core`. The server uses it as native code and the app uses it as WASM. This avoids writing grade and path rules twice, but it adds build steps between a Rust change and the app. Several of those steps can fail without an error.

We tested this on 2026-12-13 with a throwaway crate (wasm-pack 0.15.1, wasm-bindgen 0.2.130, Rust 1.100.1, edition 2024, Node 26.15.0):

| Test | Result | Consequence |
|---|---|---|
| Build without turning on the crate's `wasm` feature | The build reports success, but the package exports none of our functions. | The commands in [rust-core.md](../../.claude/rules/rust-core.md) and the [build-wasm skill](../../.claude/skills/build-wasm/SKILL.md) have this fault, because neither turns the feature on. |
| Return a 64-bit integer from Rust | It arrives in TypeScript as `bigint`, not `number`. | OSM IDs need a deliberate type at the boundary. Phase 0b must choose it. |
| Cause a Rust panic | JavaScript gets `RuntimeError: unreachable`, without the panic message. | A crash in the app would give no useful error text. |
| Call a simple function after the panic | It still works. | This was tested only for a function that keeps no state. |
| Build a crate that uses edition 2024 | It works. | The fallback in the brief (`cargo build` with `wasm-bindgen-cli`) is not needed for this reason. |

Two more problems affect anyone who clones the repo:

*   The app imports generated WASM files that are not in git. Until they are built, the app does not compile.
*   No tool versions are recorded. A build that works today can fail after an update to Rust, Node, wasm-pack or the Android tools.

Solving this first matters because every later phase uses this path. A fault found now has one trivial function around it. The same fault found in Phase 1 would be mixed in with parsing, data and screens.

## Goals

1.  **Rust value on the phone.** An Android emulator shows the `beta-core` version and the git commit it was built from. The commit makes an outdated WASM file visible. This is checked once by hand.
2.  **One setup command.** On a fresh clone with the documented tools installed, one command produces everything the app needs. Build, lint and tests then pass without further manual steps.
3.  **Same commands locally and in CI.** CI calls the same scripts a developer runs. There is no second copy of the build steps.
4.  **Checks on every pull request and every push to `main`:**
    *   Rust: formatting, clippy for the native and WASM targets, and native tests
    *   WASM: the package builds, and a Node test calls a function in it
    *   Angular: lint, tests and production build
    *   Android: a debug APK builds
5.  **Silent failures become visible.** CI fails if the WASM package exports none of our functions, or if the production web build cannot load the `.wasm` file.
6.  **Recorded versions.** Rust, wasm-pack, Node, the JDK and the Android SDK each have their version recorded in the repo. `Cargo.lock` and `package-lock.json` are committed.
7.  **Project instructions match the code.** [CLAUDE.md](../../CLAUDE.md), [rust-core.md](../../.claude/rules/rust-core.md) and the [build-wasm](../../.claude/skills/build-wasm/SKILL.md) and [android-run](../../.claude/skills/android-run/SKILL.md) skills use the real commands.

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
*   **Older Android WebViews:** the app was tested only on WebView 145 (API 37 emulator). The minimum version in [Android project](#android-project) comes from Angular's support policy, not from a test.

## Critical User Journeys (CUJs)

### CUJ 1: Set up a fresh clone

*   **Given**: a new clone on a machine with the documented tools installed, and no generated files
*   **When**: the developer runs the setup command
*   **Then**: the WASM package exists, and the app's build, lint and tests pass

### CUJ 2: Change `beta-core` and see it in the app

*   **Given**: a working setup
*   **When**: the developer changes a `beta-core` function, rebuilds the WASM package and runs the app on an emulator
*   **Then**: the screen shows the new value and the current commit

### CUJ 3: Open a pull request that breaks the WASM package

*   **Given**: a pull request where the Rust code compiles, but the WASM package exports nothing
*   **When**: CI runs
*   **Then**: the WASM check fails and names the missing function, although the native tests pass

## Technical Plan (Architecture)

### Build flow

The WASM path, on the right, was tested on 2026-12-13 with throwaway projects, up to the value appearing in the app on an API 37 emulator. The scripts and the server crates do not exist yet.

```text
crates/beta-core/src
   |                              |
   | native build                 | wasm-pack 0.15.1, --features wasm,
   |                              | BETA_COMMIT=<git commit>
   v                              v
beta-server, beta-ingest       app/src/wasm/beta-core/   (generated, not in git)
(stubs)                           |                  |
                                  | .js and .d.ts    | .wasm
                                  | (imported)       | (copied as an asset)
                                  v                  v
                               ng build --> app/dist/app/browser/
                                  |                  |
                                  | Playwright       | cap sync
                                  v                  v
                               Chromium check     app/android --> debug APK
```

### Rust workspace

The root `Cargo.toml` defines a workspace with three crates that share edition 2024 and the MIT license.

| Crate | Contents in this phase |
|---|---|
| `beta-core` | `version()` and `build_commit()` as plain Rust functions, plus the boundary module. Built as a normal Rust library for the server and as a WASM library for the app. |
| `beta-server` | A program that prints the `beta-core` version. Axum is added in [step 7](PLAN-OVERVIEW.md#phase-1-read-only-data-path). |
| `beta-ingest` | The same stub as `beta-server`. |

`build_commit()` returns the value of the `BETA_COMMIT` environment variable at compile time, or `unknown` if it was not set. Cargo rebuilds the crate when the value changes.

### The boundary between Rust and TypeScript

One module, `boundary`, holds everything exported to TypeScript. It is compiled only when the `wasm` feature is on. The feature is off by default, so the server never includes JavaScript bindings.

In this phase the boundary exports:

| TypeScript name | Returns |
|---|---|
| `coreVersion()` | `string` |
| `buildCommit()` | `string` |

It also installs a panic hook when the module loads. The hook writes Rust's error text and location to the browser console. It adds about 5 KB to a 14 KB file. The JavaScript error itself still only says `unreachable`.

The hook is for finding bugs, not for handling bad input. Functions added in Phase 0b must return errors or "unreadable" values, and never panic on input data.

### Building the WASM package

A Node script, `app/scripts/build-wasm.mjs`, is the only place that calls wasm-pack. It does the following:

1.  Reads the current git commit. It adds `-dirty` if there are uncommitted changes, and uses `unknown` if git is not available.
2.  Runs wasm-pack with `--target web`, `--features wasm` and the output folder `app/src/wasm/beta-core`.
3.  Loads the result in Node and checks that each expected function exists. If one is missing, it stops and names it.

Step 3 covers the silent failure described in [The Problem](#the-problem). It runs on every build, so developers see the failure before CI does.

wasm-pack downloads two more tools. It picks the `wasm-bindgen` version from `Cargo.lock`. The `wasm-opt` version (130) is fixed inside wasm-pack, so pinning wasm-pack pins it too.

### Loading the package in the app

By default, the generated code looks for the `.wasm` file next to the JavaScript file. Angular's production build does not copy it there: the build succeeds and the page then gets a 404. Two changes fix this:

*   `angular.json` lists the `.wasm` file as an asset, so it is copied to `wasm/beta_core_bg.wasm` in the build output.
*   The app passes that URL to the loader, relative to the page's base address. The same URL works on the web and in Capacitor, which serves the app from `https://localhost`.

A `BetaCore` service owns the package. No other TypeScript file imports from `src/wasm`, and a lint rule enforces this. The service loads the package before the first screen appears:

*   **Success:** the placeholder page shows the version and commit.
*   **Failure:** the app still starts, and the page shows the error text. Without this, a failed load would leave a blank screen.

Component tests replace `BetaCore` with a fake, so they do not load WASM. The generated package must still exist, because the TypeScript compiler needs its type declarations.

### Commands

All commands are npm scripts in `app/package.json`, run from `app/`. Steps that need logic are Node files in `app/scripts/` that use only built-in Node modules, so `setup` works before anything is installed.

| Command | What it does |
|---|---|
| `npm run setup` | Checks tool versions, installs npm packages and the Chromium test browser, and builds the WASM package |
| `npm run wasm` | Builds and checks the WASM package |
| `npm run build` | Runs `wasm`, then the Angular production build |
| `npm start` | Runs `wasm`, then the development server |
| `npm test` | Runs `wasm`, then the Angular unit tests |
| `npm run test:wasm` | Calls the WASM package from Node's built-in test runner |
| `npm run test:e2e` | Opens the existing production build in Chromium and checks the page |
| `npm run lint` | Checks Angular code and formatting |
| `npm run check:rust` | Runs formatting, clippy for both targets, and native tests |
| `npm run android:apk` | Copies the existing production build into the Android project and builds a debug APK |

`build`, `start` and `test` always rebuild the WASM package first, so the app cannot use an outdated one. When nothing has changed this takes about half a second. Running `npx ng build` directly skips this step, so the [android-run skill](../../.claude/skills/android-run/SKILL.md) changes to `npm run build`.

**Cost of this choice:** a developer who works only on Rust needs Node to use these commands. They can still run `cargo` directly.

### Android project

Capacitor generates `app/android`, which is committed because later phases edit it. Web files copied into it stay out of git, using the ignore file that Capacitor generates.

| Setting | Value | Reason |
|---|---|---|
| Application ID | `dev.local.betabank` | Placeholder, see [Open Questions](#open-questions) |
| `minSdkVersion` | 26 | Capacitor 9 default |
| `compileSdkVersion`, `targetSdkVersion` | 37 | Capacitor 9 default; tested |
| `minWebViewVersion` | 119 | Lowest Chrome version that Angular 22.3 supports. The WASM output needs reference types, which [Chrome has supported since 96](https://caniuse.com/wasm-reference-types). |

Capacitor's default minimum WebView is 60, where the app would fail to start. With 119, an older device sees a static page asking the user to update Android System WebView. Capacitor shows it through its `errorPath` setting.

### Recorded tool versions

Each version is stored in the file that its own tool reads, where one exists.

| Tool | Version | Recorded in |
|---|---|---|
| Rust, with clippy, rustfmt and the WASM target | 1.100.1 | `rust-toolchain.toml`; rustup installs it automatically |
| wasm-pack | 0.15.1 | `config` section of `app/package.json` |
| Node | 26.15.0 | `app/.nvmrc` |
| JDK | 21 in CI, 21 or newer locally | CI workflow; `setup` checks the minimum. 21 and 25 were both tested. |
| Gradle | 9.8.2 | Gradle wrapper, generated by Capacitor |
| Android SDK | 37 | `app/android/variables.gradle` |
| Crates and npm packages, including Playwright | | `Cargo.lock`, `app/package-lock.json` |

`setup` does not install Rust, wasm-pack, Node, a JDK or the Android SDK. If one is missing or too old, it prints the version needed and, where there is one, the install command. It treats the JDK and Android SDK as optional and only warns, because web and Rust work do not need them.

### Continuous integration

One GitHub Actions workflow runs on pull requests and on pushes to `main`. It has three jobs and calls the commands above.

```text
rust:     check:rust

web:      setup -> lint -> test -> test:wasm -> build -> test:e2e
             |
             | uploads app/dist
             v
android:  npm ci -> download app/dist -> android:apk -> uploads the APK
```

*   The `android` job packages the same files that Chromium tested. It needs no Rust tools.
*   `check:rust` uses `--locked`, so CI fails if `Cargo.lock` is out of date. wasm-pack rejected this flag when tested, so the check belongs here. npm uses `npm ci` for the same purpose.
*   Actions are pinned to full commit hashes, because a version tag can be moved to different code. The workflow has read-only access to the repo.
*   For a pull request, the commit shown is GitHub's temporary merge commit, not the latest commit on the branch.

Running these checks does not stop a failed pull request from being merged. That needs a branch protection rule on `main`, which is a GitHub setting that the repo owner must turn on.

### Failure modes

| Failure | Where it shows |
|---|---|
| The `wasm` feature is off, or an export is renamed | `npm run wasm`, locally and in CI |
| The `.wasm` file is missing from the web build, or its URL is wrong | `test:e2e` in CI |
| Rust code behaves differently in WASM | `test:wasm`, once Phase 0b adds its test data |
| The WASM package is older than the Rust source | Prevented by rebuilding before each build. The commit on screen confirms it. |
| The WASM package fails only in Android's WebView | **Not detected by CI.** Only the manual emulator check covers it, because Android tests are out of scope. |
| A browser keeps an old `.wasm` file after a web deployment | **Not handled.** Asset file names do not change between builds. The Android app is not affected because its files are inside the APK. This must be solved before the first web deployment. |

## Alternatives Considered

The author chose between the options in A to F. The reasons given for A come from the [concepts brief](../../concepts_brief.md). The reasons for B to F are the trade-offs presented when the author chose, not the author's own words. G to J are technical choices made while drafting.

The other alternatives in the brief concern data, parsing and write-back. They belong to Phase 0b.

### Alternative A: Android emulator tests in CI

*   **Pros**: Would catch a WASM failure that happens only in Android's WebView. Nothing else in this design does.
*   **Cons**: Slow to run. In our test, starting the emulator took several minutes on a developer machine, and one of three runs failed because the emulator was not ready when the app was installed.
*   **Reason for Rejection**: Rejected by author: the tests are slow, and Phase 0 has no screens to test. Reconsider this when the first screen ships in [step 8](PLAN-OVERVIEW.md#phase-1-read-only-data-path).

### Alternative B: Check the build output with a script

*   **Pros**: Fast, and needs no browser or new dependency.
*   **Cons**: Finds the `.wasm` file on disk, but does not test the URL the app uses.
*   **Reason for Rejection**: Rejected by author: CI would pass if the file exists but the app asks for the wrong address.

### Alternative C: Check WASM loading with an Angular unit test

*   **Pros**: Uses the test runner that Angular already sets up.
*   **Cons**: Unit tests do not use the production build. In our test, Angular's default unit tests passed without running the app's WASM loading code.
*   **Reason for Rejection**: Rejected by author: it cannot detect a `.wasm` file missing from the production build, which is the fault this check exists for.

### Alternative D: Bash scripts for the build commands

*   **Pros**: Not tied to Node or Rust. Better suited to steps with logic than one-line npm scripts.
*   **Cons**: Do not run on Windows without WSL. Offer no built-in list of commands.
*   **Reason for Rejection**: Rejected by author in favor of npm scripts, which need no extra tool and can rebuild WASM before each Angular command. Steps with logic go in Node files instead.

### Alternative E: `just` for the build commands

*   **Pros**: Short recipes that can depend on each other, and a built-in command list.
*   **Cons**: One more tool to install and pin, on every machine and in CI.
*   **Reason for Rejection**: Rejected by author in favor of npm scripts, which come with Node. The app needs Node in any case.

### Alternative F: Choose the final Android application ID now

*   **Pros**: No later rename, and no risk of publishing with the placeholder.
*   **Cons**: Commits the project to a GitHub username or a domain before either is needed.
*   **Reason for Rejection**: Rejected by author: the ID becomes permanent only at the first Google Play upload. The risk of forgetting is recorded in [Open Questions](#open-questions).

### Alternative G: Use wasm-pack's default file loading

*   **Pros**: No asset entry in `angular.json` and no URL in the app code.
*   **Cons**: Does not work with Angular's production build.
*   **Reason for Rejection**: Tested. The build succeeds without the `.wasm` file, and the page gets a 404.

### Alternative H: Embed the WASM file in the JavaScript as text

*   **Pros**: No separate file, so no wrong URL and no outdated browser copy.
*   **Cons**: Text encoding (base64) makes the file about a third larger. The browser must also decode it before compiling.
*   **Reason for Rejection**: The file will grow when image processing and search move into `beta-core`, and the cost grows with it.

### Alternative I: Turn the `wasm` feature on by default

*   **Pros**: A plain `wasm-pack build` would export our functions, which removes the silent failure at its source.
*   **Cons**: The server and ingest crates would include JavaScript bindings unless each one turns the feature off. Forgetting to do so gives no error either.
*   **Reason for Rejection**: [rust-core.md](../../.claude/rules/rust-core.md) requires the server build to stay free of JavaScript bindings. One build script turns the feature on and then checks the exports, so the failure is no longer silent.

### Alternative J: `cargo build` with `wasm-bindgen-cli` instead of wasm-pack

*   **Pros**: Does not depend on wasm-pack, whose maintenance status is not confirmed.
*   **Cons**: We would have to match the `wasm-bindgen-cli` version to `Cargo.lock` and run `wasm-opt` ourselves. wasm-pack does both.
*   **Reason for Rejection**: wasm-pack 0.15.1 worked in our tests, including with edition 2024. This stays the fallback. Only `app/scripts/build-wasm.mjs` calls wasm-pack, so switching would change one script, the pinned version and the CI install step.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

### Order of work

1.  Rust workspace and crates (files 1 to 10). `cargo test` passes.
2.  Angular app, WASM build and `BetaCore` service (files 11 to 30). The value shows in a desktop browser.
3.  Node and browser tests (files 31 to 33).
4.  Android project (files 34 to 36). Do the manual emulator check.
5.  CI (file 37), then documentation (files 38 to 45).

Commit after each step, so that a fault can be traced to one step.

### Target Files to Create/Modify

#### Rust workspace

| # | File | Action | What and why |
|---|---|---|---|
| 1 | `Cargo.toml` | Create | Workspace with members `crates/*` and resolver 3. Shared package fields: version `0.1.0`, edition 2024, license MIT, repository URL, `publish = false`. One place for settings that all crates share. |
| 2 | `Cargo.lock` | Create (generated) | Fixes crate versions. wasm-pack also picks the `wasm-bindgen` version from it. |
| 3 | `rust-toolchain.toml` | Create | Channel `1.100.1`, components `clippy` and `rustfmt`, target `wasm32-unknown-unknown`. Gives every machine the same compiler. |
| 4 | `rustfmt.toml` | Commit as is | Exists but is not in git. The [format hook](../../.claude/hooks/format.sh) reads the edition from it, so it must match file 1. |
| 5 | `crates/beta-core/Cargo.toml` | Create | Library types `cdylib` (WASM) and `rlib` (Rust). Feature `wasm`, off by default, turns on the optional dependencies `wasm-bindgen` 0.2 and `console_error_panic_hook` 0.1. |
| 6 | `crates/beta-core/src/lib.rs` | Create | `version() -> &'static str` from the package version, and `build_commit() -> &'static str` from `BETA_COMMIT` at compile time, or `unknown`. Includes `boundary` only with the `wasm` feature. Unit test: `version()` equals the package version. |
| 7 | `crates/beta-core/src/boundary.rs` | Create | Exports `coreVersion` and `buildCommit` as strings, and installs the panic hook on load. Only calls functions from file 6, so that all logic stays testable without WASM. |
| 8 | `crates/beta-server/Cargo.toml`, `crates/beta-server/src/main.rs` | Create | Depends on `beta-core` without features. Prints the crate name and `beta-core` version. Proves that the server can use the crate. |
| 9 | `crates/beta-ingest/Cargo.toml`, `crates/beta-ingest/src/main.rs` | Create | Same as file 8. |
| 10 | `.gitignore` | Modify | Add `/app/src/wasm/`. wasm-pack writes its own ignore file there, but only after the first build. |

#### Angular app

Generate the app with Angular CLI 22.3 and these options: name and directory `app`, SCSS, no server rendering, no git repo, no AI config files. Then add `angular-eslint` 22.8. Files not listed below keep their generated content and are committed: `app/tsconfig.json`, `app/tsconfig.app.json`, `app/tsconfig.spec.json`, `app/.editorconfig`, `app/.prettierrc`, `app/.vscode/*`, `app/public/favicon.ico`, `app/src/styles.scss`, `app/src/app/app.routes.ts`.

| # | File | Action | What and why |
|---|---|---|---|
| 11 | `app/package.json` | Modify | Add the scripts listed under [Commands](#commands). `build`, `start` and `test` use npm's `pre` scripts to run `wasm` first. Add `config.wasmPackVersion` = `0.15.1`, an `engines` entry for Node 26, Capacitor 9.2 (`core`, `android`, `cli`) and `@playwright/test` 1.66. |
| 12 | `app/package-lock.json` | Create (generated) | Fixes npm package versions. |
| 13 | `app/.nvmrc` | Create | `26.15.0`. Read by nvm and by CI. |
| 14 | `app/angular.json` | Modify | Add an asset entry that copies `src/wasm/beta-core/*.wasm` to `wasm/`. Without it the production build leaves the file out. |
| 15 | `app/eslint.config.js` | Modify | Ignore `src/wasm/**`, because generated files fail lint. Forbid imports from `**/wasm/**`, except in file 22. |
| 16 | `app/.gitignore` | Modify | Add `/src/wasm/`, `/test-results/` and `/playwright-report/`. Prettier also reads this file, so it skips the generated WASM files. |
| 17 | `app/.prettierignore` | Create | `/android/`. Otherwise Prettier checks Android build output. |
| 18 | `app/README.md` | Delete | Generated Angular text. File 38 replaces it. |
| 19 | `app/scripts/setup.mjs` | Create | Runs the steps in [Setup script](#setup-script). Uses only built-in Node modules. |
| 20 | `app/scripts/build-wasm.mjs` | Create | Runs the steps in [Building the WASM package](#building-the-wasm-package). Always a release build, so that there is one kind of output. The expected exports are a list at the top of the file. |
| 21 | `app/scripts/serve-dist.mjs` | Create | Serves `dist/app/browser` for the browser test, on a port given as an argument. Must answer 404 for missing files. A server that returns `index.html` instead would hide a missing `.wasm` file. |
| 22 | `app/src/app/core/beta-core.ts` | Create | `BetaCore` service, see [The service](#the-betacore-service). The only file that imports the WASM package. |
| 23 | `app/src/app/core/beta-core.spec.ts` | Create | Passes in a fake loader. Tests the ready state, the failed state, and that `load()` never throws. |
| 24 | `app/src/app/app.config.ts` | Modify | Add an app initializer that waits for `BetaCore.load()`, so that screens never see a package that is still loading. |
| 25 | `app/src/app/app.ts` | Modify | Read the state from `BetaCore`. |
| 26 | `app/src/app/app.html` | Replace | Heading "Beta Bank". Ready: version and commit, marked with `data-testid` values `core-version` and `core-commit`. Failed: the error text, marked `core-error`. |
| 27 | `app/src/app/app.scss` | Modify | Basic spacing only. |
| 28 | `app/src/app/app.spec.ts` | Replace | Renders the page with a fake `BetaCore`, once ready and once failed. |
| 29 | `app/src/index.html`, `app/src/main.ts` | Modify | Title "Beta Bank", and Prettier formatting. The generated versions fail the formatting check. |
| 30 | `app/public/webview-outdated.html` | Create | Static page without scripts: "Beta Bank could not start. Update Android System WebView from the Play Store, then open the app again." Capacitor shows it for other page load errors too, so the text does not claim that the WebView is the only cause. |

#### Tests outside Angular

| # | File | Action | What and why |
|---|---|---|---|
| 31 | `app/wasm-tests/smoke.test.mjs` | Create | Uses Node's built-in test runner. Loads the package from disk, then checks that `coreVersion()` equals the version in `Cargo.toml` and that `buildCommit()` is not empty. Phase 0b adds its test data here. |
| 32 | `app/playwright.config.ts` | Create | Chromium only, test folder `e2e`, starts file 21. No retries, so that an unreliable test is noticed. |
| 33 | `app/e2e/wasm-loads.spec.ts` | Create | Test 1: the page shows the `Cargo.toml` version and the current commit. Test 2: with the `.wasm` request blocked, the page shows `core-error` instead of a blank screen. |

#### Android

| # | File | Action | What and why |
|---|---|---|---|
| 34 | `app/capacitor.config.ts` | Create | ID `dev.local.betabank`, name "Beta Bank", web folder `dist/app/browser`, `minWebViewVersion` 119, `errorPath` `webview-outdated.html`. A comment says the ID is a placeholder and links to the design. |
| 35 | `app/android/**` | Create (generated) | Output of `cap add android`, committed with no manual changes. Its own ignore files leave out build output and copied web files. |
| 36 | `app/android/gradlew` | Check | Must be committed as executable, or CI cannot run it. |

#### CI

| # | File | Action | What and why |
|---|---|---|---|
| 37 | `.github/workflows/ci.yml` | Create | The three jobs described in [CI jobs](#ci-jobs). |

#### Documentation and project instructions

| # | File | Action | What and why |
|---|---|---|---|
| 38 | `README.md` | Create | What the project is, the tools to install with versions, `npm run setup`, the command table and the manual emulator check. |
| 39 | `CLAUDE.md` | Modify | Status is no longer "pre-code". Remove *(planned)* from folders that now exist. Add the real commands, including how to run one Rust test, one Angular test and one WASM test. |
| 40 | `.claude/rules/rust-core.md` | Modify | Replace the verification commands with `npm run check:rust`, `npm run wasm` and `npm run test:wasm`. Add the rule that boundary functions do not panic on input data. |
| 41 | `.claude/rules/angular.md` | Modify | Add the rule that only `BetaCore` imports the WASM package. |
| 42 | `.claude/skills/build-wasm/SKILL.md` | Modify | Use `npm run wasm`. Remove the `--release` option, because every build is now a release build. Remove the note about the missing workspace. |
| 43 | `.claude/skills/android-run/SKILL.md` | Modify | Use `npm run build` instead of `npx ng build`, which skips the WASM step. |
| 44 | `.claude/agents/wasm-boundary-reviewer.md` | Modify | Add `--features wasm` to its `cargo check` command. Without it, the check skips `boundary.rs`, the file this agent is meant to review. Its command allowlist already permits this. |
| 45 | `docs/designs/PLAN-OVERVIEW.md` | Modify | Link step 1 to this design. |

### Component details

#### The `BetaCore` service

```text
state: signal of
    { status: 'loading' }
  | { status: 'ready', version: string, commit: string }
  | { status: 'failed', message: string }

load(): Promise<void>
    url = 'wasm/beta_core_bg.wasm', relative to document.baseURI
    try:    load the package from url, read version and commit, set 'ready'
    catch:  log the error, set 'failed' with its message
    never throws
```

The function that loads the package is an injectable value, so that tests can replace it.

#### Setup script

1.  Check Node against `engines`, and `cargo` and `wasm-pack` against their recorded versions. If one is missing or different, print the needed version and the install command, then stop. rustup installs the Rust version itself.
2.  Check for a JDK (21 or newer) and `ANDROID_HOME`. Only warn if they are missing. Use the JDK in `JAVA_HOME` if it is set, because Gradle does the same.
3.  Run `npm ci`.
4.  Install the Chromium test browser (headless version only). In CI, also install the system libraries it needs.
5.  Run `npm run wasm`.

#### Rust checks

`check:rust` runs these in order and stops at the first failure. Every cargo command except `fmt` uses `--locked`, and clippy warnings count as errors.

1.  Formatting check for all crates
2.  clippy for the whole workspace, all targets, native
3.  clippy for `beta-core` with the `wasm` feature, for the WASM target. This is the only lint that reads `boundary.rs`.
4.  Native tests for the whole workspace

#### CI jobs

Common settings: triggers are pull requests and pushes to `main`. Permission is `contents: read`. A newer push to the same pull request cancels the older run. Each job has a 20 minute limit. The runner is `ubuntu-24.04`, not `latest`, so that it does not change without a commit.

| Job | Steps |
|---|---|
| `rust` | Check out, set up Node, restore the Rust cache, `npm run check:rust` |
| `web` | Check out, set up Node, restore the Rust cache, install wasm-pack with `cargo install --locked` at the version in `package.json`, `npm run setup`, `lint`, `test`, `test:wasm`, `build`, `test:e2e`, upload `app/dist`. If a step fails, upload the Playwright report. |
| `android` (after `web`) | Check out, set up Node and JDK 21 (Temurin), `npm ci`, download `app/dist`, `npm run android:apk`, upload the APK and keep it for 14 days |

Actions, each pinned to the commit of its latest release in this major version, with the version in a comment: `actions/checkout` v7, `actions/setup-node` v7, `actions/setup-java` v6, `actions/upload-artifact` v7, `actions/download-artifact` v8, `Swatinem/rust-cache` v2.

We have not checked whether the runner has Android SDK 37. If it does not, Gradle downloads it, provided the SDK licenses are accepted on the runner. If that fails, add an `sdkmanager` step to the `android` job.

### Verification Plan

| Check | How | Expected result |
|---|---|---|
| CUJ 1, fresh clone | Clone into a new folder. Run `npm run setup`, `lint`, `test`, `test:wasm`, `build`, `test:e2e` and `check:rust`. | All pass, with no other steps |
| CUJ 2, change Rust | Change the version in `Cargo.toml`, then run `npm run build` and `npm run test:e2e` | The page shows the new version |
| CUJ 3, empty package | Remove `--features wasm` from the build script on a test branch | `npm run wasm` fails and names `coreVersion` |
| Missing asset | Remove the asset entry from `angular.json` on a test branch | `test:e2e` fails. All earlier checks pass. |
| Server has no JS bindings | `cargo tree -p beta-server` | `wasm-bindgen` is not listed |
| Outdated WebView | Set `minWebViewVersion` to 999 on a test branch and run on the emulator | The update page shows. This worked in a throwaway project. |
| Manual emulator check | Install the APK that CI built on `Medium_Phone_API_37.0` | The page shows the version and the commit that CI built |
| CI | Open a pull request, then merge it | All three jobs pass on both events |

The three tests that break something on purpose are done once, by hand, and are not merged. They prove that the checks can fail.

There is no coverage target, because this phase has almost no logic. Phase 0b sets one for the parsers.

--------------------------------------------------------------------------------

<!-- Provenance: Indicates initial structural drafting via EGM. -->

*Drafted with EGM*
