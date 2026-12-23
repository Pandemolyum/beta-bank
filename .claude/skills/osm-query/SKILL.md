---
name: osm-query
description: Write and run an Overpass API query to fetch OSM climbing data (crags, sectors, routes, topo paths) for a named area or bounding box, for testing ingest and exploring data coverage.
argument-hint: "<area name or bbox>"
allowed-tools: Bash(curl *overpass-api.de*) Read Write
---

Fetch OSM climbing data for `$ARGUMENTS`.

1. Build an Overpass QL query for `sport=climbing` and `climbing=crag|area|route|route_bottom|route_top|boulder` within the area (use `area[name=...]` or a bbox), including relations for multi-pitch routes. Use `[out:json][timeout:60]` and `out body; >; out skel qt;`.
2. Keep queries small: one crag/area at a time. Overpass is a shared public service; don't loop or bulk-download. For large regions use Geofabrik extracts instead.
3. Save results to the scratchpad or `fixtures/osm/` (if the user wants a test fixture), never to the repo root.
4. For a test file in `fixtures/osm/`, fetch single objects by ID, for a relation also its members, with `out meta center;`. Remove `user`, `uid` and `changeset` from every object before saving, and describe the file in `fixtures/README.md`.
5. Summarize: counts by `climbing=*` type, grade systems used (`climbing:grade:*`), how many features have `wikimedia_commons` / `wikimedia_commons:path`, and anything that doesn't fit our data model.

Never query `tile.openstreetmap.org`.
