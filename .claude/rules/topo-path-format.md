---
paths:
  - "crates/beta-core/src/topo/**"
  - "app/src/app/topo/**"
  - "**/*topo*"
---

# Topo lines and `wikimedia_commons:path`

- The interchange format is the OSM tag `wikimedia_commons:path`: points as `x,y` with coordinates normalized to 0–1 relative to the image, separated by `|`, optionally with a marker suffix per point (bolt, anchor/belay, piton, etc.).
- **Do not guess marker suffix letters.** Verify them against the OsmAPP / openclimbing source (https://github.com/zbycz/osmapp) and cite the file in a comment.
- `TopoLine.points` must round-trip to and from the tag **without loss**. Any change to encoding/decoding needs round-trip tests, including precision, empty paths and unknown suffixes (preserve, don't drop).
- Coordinates are always stored normalized (0–1), never in pixels. Convert to pixels only at render time.
- Keep `Photo.revision_id` alongside lines so a line is pinned to the image version it was drawn on (open OSM RFC: replaced images break lines; a versioned `oldid` variant is proposed).
- Geometry (smoothing, hit-testing, encode/decode) lives in `beta-core`; the Angular topo editor only handles input and rendering.
