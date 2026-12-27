---
paths:
  - "crates/beta-core/src/topo/**"
  - "app/src/app/topo/**"
  - "app/src/app/**/photo*"
  - "app/src/app/pages/view*"
  - "**/*topo*"
---

# Topo lines and `wikimedia_commons:path`

- The interchange format is the OSM tag `wikimedia_commons:path`: points as `x,y` with coordinates normalized to 0–1 relative to the image, separated by `|`, optionally with a marker suffix per point. A `:` at the end of a point means that the segment to the next point is dotted.
- **Marker letters:** `B` bolt, `A` anchor, `P` piton, `S` sling, `U` unfinished ([OsmAPP source](https://github.com/zbycz/osmapp/blob/24ec893f9fffca1270f2eb390cb2bb65b76c7953/src/components/FeaturePanel/Climbing/utils/boltCodes.ts)). Do not guess others: verify them there and cite the file in a comment. OsmAPP is GPL-3.0, so never copy its code.
- `TopoLine.points` must round-trip to and from the tag **without loss**. Any change to encoding/decoding needs round-trip tests, including precision, dotted segments and unknown suffixes (preserve, don't drop). An empty text is unreadable.
- Coordinates are always stored normalized (0–1), never in pixels. Imported ones are kept even if they are slightly outside 0–1. Convert to pixels only at render time.
- The source and the tag together identify an imported line. It cannot say which version of the photo it was drawn on (open OSM RFC: replaced images break lines). A photo keeps its upload time as its `version`. If it is later than the last edit of the OSM object with the line, the line gets a warning (`Photo::is_newer_than`): it may be in the wrong place. Steps 19 and 20 of the build plan decide how a drawn line is identified and tied to its photo.
- Geometry (smoothing, hit-testing, encode/decode) lives in `beta-core`; the Angular topo editor only handles input and rendering. `topo::distance` gives the distance from a tap to a line in pixels. How far a finger may miss is in the app (`pages/photo.ts`), and so are the calculations for zooming (`pages/view.ts`).
- Highlighted lines are drawn last, and all markers above all lines, so that no line hides a chosen one, a bolt or an anchor.
