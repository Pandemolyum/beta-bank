---
paths:
  - "app/**"
---

# Angular + Capacitor app

- The app is UI only. Domain logic (grades, validation, topo geometry, path encoding, search, sync/merge) belongs in `beta-core` and is called through the WASM package. If you're about to implement such logic in TypeScript, put it in Rust instead.
- Only the `BetaCore` service (`src/app/core/beta-core.ts`) imports the WASM package `beta-core`. Everything else uses the service; a lint rule enforces this in `src/`.
- The second WASM package, `beta-pack`, reads downloaded areas (from step 12 of the build plan on). Load it only for a downloaded area, never at the start, and import only `PackReader` from it: it also contains the exports of `beta-core`. Its answers are the JSON texts of the server.
- Grades and lengths are converted for display only through the `Conversion` service (`src/app/core/conversion.ts`), and `GradeText` shows every grade. The server still applies all other rules of `beta-core`.
- The choices of the climber are in the `Settings` service (`src/app/core/settings.ts`), which stores them with the Capacitor plugin Preferences.
- Only `BetaCore` creates objects from `beta-core`. They live in Rust's memory, so it copies each result into a plain read-only object and calls `free()` at once.
- A photo's author is HTML on Commons. Only `beta-core` reads it, and the API sends plain text. Never insert it into the page as HTML.
- Every photo has its credit (`PhotoCredit`) wherever it is shown, and its lines stay a separate layer over the image (`PhotoLines`).
- Test with `npm test`, which builds the WASM package `beta-core` first. Check lint and formatting (angular-eslint + Prettier) with `npm run lint`.
- Requests go only through the `Server` service (`src/app/core/server.ts`). Its types are in `api-types.ts`, and the tests use the answers in `fixtures/api/`. The only exception are the images of photos: the app loads them directly from Wikimedia, from the addresses in the answers, with `crossorigin="anonymous"` and `referrerpolicy="no-referrer"`. It never builds such an address itself, and no test loads a real photo.
- Fixed texts of the API are `string`, because the server can be newer than the app. Give every `@switch` or `switch` over one a default case that shows the text itself, and every fixed text a label in `src/app/shared/labels.ts`.
- Offline-first: every screen in the MVP must work with no network. Until step 12 of the build plan, the area and climb screens need the server. Don't add features that silently require connectivity; online-only features (weather, publishing) must degrade gracefully.
- Storage: packs (each as one file), images and PMTiles on the filesystem via Capacitor Filesystem; what a climber writes, such as ticks, in SQLite via the Capacitor plugin. Don't rely on IndexedDB/localStorage/Cache API for downloaded content (browsers can evict it).
- Keep the build runnable as a plain web app for desktop; guard native-only APIs with `Capacitor.isNativePlatform()`.
- Attribution must be visible wherever OSM, OpenBeta, or photo data is shown (see `data-licensing.md`).
