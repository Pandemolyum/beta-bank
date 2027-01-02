---
paths:
  - "app/**"
---

# Angular + Capacitor app

- The app is UI only. Domain logic (grades, validation, topo geometry, path encoding, search, sync/merge) belongs in `beta-core` and is called through the WASM package. If you're about to implement such logic in TypeScript, put it in Rust instead.
- Only the `BetaCore` service (`src/app/core/beta-core.ts`) imports the WASM package `beta-core`, and only `PackReaders` (`src/app/core/pack-reader.ts`) imports `beta-pack`, the reader of downloaded areas. Everything else uses the services; a lint rule enforces this in `src/`, also for `import()`.
- `beta-pack` is loaded only for a download, never at the start. Import only `PackReader` and `PackSearch` from it: it also contains the exports of `beta-core`. Its answers are the JSON texts of the server. `PackReaders` keeps one pack and the index of the search in memory, and owns all calls of `free()`. It makes the index from one pack after the other, so at most two packs are open.
- **An answer can come from a download:** the interceptor `answerFromDownload` (`src/app/core/download-answers.ts`) comes before the server, for each request that says what it asks for (`ASKED`). Every page that can come from one shows its date (`DownloadNote`). `images` of a photo can be empty then.
- **The page "Search"** (`src/app/pages/search.ts`) owns its question. The address follows it with `scroll: 'manual'`, so the page does not jump to the top, and is read only when the page opens or the address changes from outside. The results of the downloads and of the server are two blocks and never merged. The server gets the IDs of the downloaded areas to leave out, but not if the downloads don't know the area of the limit.
- **Files of downloads:** only `DeviceFiles` (`src/app/core/device-files.ts`) uses the filesystem plugin and reads local addresses, and only `Downloads` (`src/app/core/downloads.ts`) uses `DeviceFiles`. All downloads in a region share the newest map file, and an old one stays until the new one is complete. No file of a download is ever replaced, because on Android the plugin deletes the old one first: write a new name, and delete the old file after that. On Android the plugin accepts no Blob, only Base64; the browser tests don't show such a mistake.
- Grades and lengths are converted for display only through the `Conversion` service (`src/app/core/conversion.ts`), and `GradeText` shows every grade. The server still applies all other rules of `beta-core`.
- The choices of the climber are in the `Settings` service (`src/app/core/settings.ts`), which stores them with the Capacitor plugin Preferences.
- Only `BetaCore` creates objects from `beta-core`. They live in Rust's memory, so it copies each result into a plain read-only object and calls `free()` at once.
- A photo's author is HTML on Commons. Only `beta-core` reads it, and the API sends plain text. Never insert it into the page as HTML.
- Every photo has its credit (`PhotoCredit`) wherever it is shown, and its lines stay a separate layer over the image (`PhotoLines`).
- **The map** (`src/app/map/`): only `map-view.ts` imports `maplibre-gl`, only `map-tiles.ts` imports `pmtiles`, and only `map-style.ts` imports `@protomaps/basemaps`. The same lint rule enforces this. MapLibre is loaded only for the page "Map", never at the start. Tiles come only from our map files, first from the phone and then from the server, which the page asks through `Server`. A map file on the phone is read as a whole, because a local address can't give a part of it.
- **The position of the climber is never stored and never sent,** also not in an address or in the state of the history. `map-view.ts` tells the page only that it is known. No view is remembered while the map follows the climber.
- Test with `npm test`, which builds the WASM packages first. Check lint and formatting (angular-eslint + Prettier) with `npm run lint`.
- Requests go only through the `Server` service (`src/app/core/server.ts`). Its types are in `api-types.ts`, and the tests use the answers in `fixtures/api/`. The only exception are the images of photos: the app loads them directly from Wikimedia, from the addresses in the answers, with `crossorigin="anonymous"` and `referrerpolicy="no-referrer"`. In a downloaded area, these are local addresses. It never builds such an address itself, and no test loads a real photo.
- Fixed texts of the API are `string`, because the server can be newer than the app. Give every `@switch` or `switch` over one a default case that shows the text itself, and every fixed text a label in `src/app/shared/labels.ts`.
- Offline-first: every screen in the MVP must work with no network. The pages of areas, climbs and photos work in a downloaded area. Don't add features that silently require connectivity; online-only features (weather, publishing) must degrade gracefully.
- Storage: packs (each as one file), images and PMTiles on the filesystem via Capacitor Filesystem; what a climber writes, such as ticks, in SQLite via the Capacitor plugin. Don't rely on IndexedDB/localStorage/Cache API for downloaded content (browsers can evict it).
- Keep the build runnable as a plain web app for desktop; guard native-only APIs with `Capacitor.isNativePlatform()`.
- Attribution must be visible wherever OSM, OpenBeta, or photo data is shown (see `data-licensing.md`).
