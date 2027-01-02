---
name: shipped-license-notices-gap
description: The built web app and APK carry only the notice of the sandbag tables. npm, Rust and Android notices are missing. Open since the phase-0b review.
metadata:
  type: project
---

As of 2026-12-23 (branch phase-0b), no third-party notice reaches the shipped app. OpenBeta's sandbag grade tables (MIT) are compiled into the `.wasm`, but Angular's `3rdpartylicenses.txt` covers only npm packages and is written to `dist/app/`, while Capacitor packages only `dist/app/browser/`. Reported as "fix before release".

**Why:** MIT requires the notice in all copies, not only in the source repo. Rust crates in the `.wasm` have the same gap.

**How to apply:** Check whether this was fixed before repeating it. Raise it to blocking when a web deployment or a public APK is being prepared. CI already uploads the web build and debug APK as artifacts.

**Update 2026-12-23:** the sandbag notice is now shipped as `wasm/sandbag-LICENSE.txt`, and a browser test checks it. The other notices are still missing and are tracked in `docs/designs/PLAN-OVERVIEW.md` under "Not tied to a step".

**Update 2027-01-01 (phase-2c-map-view):** new in the app: `maplibre-gl` (BSD-3-Clause, its `LICENSE.txt` also covers code of Mapbox, glfx.js and d3-color), `pmtiles` and `@protomaps/basemaps` (BSD-3-Clause). The worker and the CSS of MapLibre are copied as assets to `map/` by `angular.json`. The symbols there have their MIT notice in `map/symbols-LICENSE.txt`, and MapLibre has its notice in `map/maplibre-gl/LICENSE.txt`. See [[map-view-decisions]].

**Update 2026-12-31 (phase-2b-downloads):** `beta_pack_bg.wasm` is now in the web build too. The one sandbag notice in `wasm/` covers both files: accepted. New in the app without a notice: serde, serde_json, uuid and what they use, `@capacitor/filesystem` (MIT), `@capacitor/synapse` (`package.json` says ISC, but its `LICENSE.md` is MIT, so use the file), and on Android `ionfilesystem-android` (its POM only links to a license file; not verified), kotlinx-coroutines and the Kotlin library.
