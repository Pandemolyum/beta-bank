---
paths:
  - "app/**"
---

# Angular + Capacitor app

- The app is UI only. Domain logic (grades, validation, topo geometry, path encoding, search, sync/merge) belongs in `beta-core` and is called through the WASM package. If you're about to implement such logic in TypeScript, put it in Rust instead.
- Only the `BetaCore` service (`src/app/core/beta-core.ts`) imports the WASM package. Everything else uses the service; a lint rule enforces this in `src/`.
- Only `BetaCore` creates objects from `beta-core`. They live in Rust's memory, so it copies each result into a plain read-only object and calls `free()` at once.
- A photo's author is HTML from Commons. Never insert it into the page as HTML.
- Test with `npm test`, which builds the WASM package first. Check lint and formatting (angular-eslint + Prettier) with `npm run lint`.
- Offline-first: every screen in the MVP must work with no network. Don't add features that silently require connectivity; online-only features (weather, publishing) must degrade gracefully.
- Storage: structured data in SQLite via the Capacitor plugin; images and PMTiles on the filesystem via Capacitor Filesystem. Don't rely on IndexedDB/localStorage/Cache API for downloaded content (browsers can evict it).
- Keep the build runnable as a plain web app for desktop; guard native-only APIs with `Capacitor.isNativePlatform()`.
- Attribution must be visible wherever OSM, OpenBeta, or photo data is shown (see `data-licensing.md`).
