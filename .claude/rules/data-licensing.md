---
paths:
  - "crates/beta-db/**"
  - "crates/beta-ingest/**"
  - "crates/beta-pack/**"
  - "crates/beta-server/**"
  - "crates/beta-core/data/**"
  - "crates/beta-core/src/osm.rs"
  - "crates/beta-core/src/osm_join.rs"
  - "crates/beta-core/src/openbeta.rs"
  - "crates/beta-core/src/photo.rs"
  - "crates/beta-core/src/html.rs"
  - "crates/beta-core/src/source.rs"
  - "crates/beta-core/src/source_match.rs"
  - "crates/beta-core/src/tree.rs"
  - "crates/beta-core/src/route.rs"
  - "crates/beta-core/src/area.rs"
  - "fixtures/**"
  - "app/src/app/**/photo*"
  - "app/src/app/**/download*"
  - "app/src/app/**/map*"
  - "app/src/app/core/pack-reader.ts"
  - "app/src/app/core/device-files.ts"
  - "**/*import*"
  - "**/*ingest*"
  - "**/*publish*"
  - "**/*attribution*"
---

# Data sourcing and licensing

Hard rules (see `docs/FEATURES.md` §2):

- **Provenance on every record:** `source`, `source_id`, `license`, last sync time. Never drop these when transforming or merging. Local edits are not a flag: a route or an area has them if one of its records comes from a user.
- **Merged route DB is an ODbL derivative** and stays ODbL. Attribution: "© OpenStreetMap contributors", "OpenBeta", plus the credit of each photo.
- **Photo credit:** `Attribution` if the photo has one, otherwise the author (`Artist`); the license name with a link to `LicenseUrl`; a link to the file page on Commons; and a note if we changed the image, for example by resizing it. API responses and region packs must carry all of these. The rule is in `beta-core` (`photo.rs`), which also turns the HTML of Commons into plain text. The server never sends a photo without an author or a license.
- **Requests to Commons:** only `import:commons` asks its API and loads images for our copies, one after the other, with a User-Agent that names our repository. The app sends requests to Wikimedia only for images. For a download, it loads our copies from our server.
- **Copies of photos** (`data/photos/`) are for region packs. A copy is sent only while its photo is on Commons with a complete credit and has a line of a climb, and only for the version that this credit describes. A pack has the credit of each photo. The app stores a copy only together with the pack that has its credit. If the description of a download can't be read, copies can stay on the phone without a pack, but no page can show them. Never put the images into Git, and never change them in another way than the size that Commons made.
- **OpenBeta (CC0)** may be merged into our DB, but those records stay source-tagged and are never pushed into OSM automatically (OSM Import Guidelines require community discussion first).
- **OpenBeta's French grades are calculated** from the YDS grade, and we assume the same for Font and UIAA. Never show them as a second opinion.
- **Banned as data sources:** Mountain Project (no scraping, no imports), theCrag bulk data (NC + negotiated API), UKClimbing, 27crags, Vertical-Life/8a. Importing a *user's own* logbook export from theCrag/Vertical-Life is allowed.
- **Unverified licenses:** Camptocamp, cruxle.org, RockTopo. Don't write importers until the license is confirmed and recorded in FEATURES.md (use `/check-source-license`).
- **Map tiles:** never fetch from `tile.openstreetmap.org` (bulk/offline download is forbidden). Map files come only from `import:map`, which cuts them out of a Protomaps build, and the app loads them only from our server. Every map shows "© OpenStreetMap contributors, Protomaps, ESA WorldCover" on the map itself, with the date of the data, and below it the links to the sources, the ODbL and CC BY 4.0, and the text that ESA asks for. The table `map_file` names the licenses. Map files are never in Git, except the small one in `fixtures/map/`.
- **Write-back** to OSM and Wikimedia Commons goes through the *user's own* account via OAuth 2, never a shared service account.
