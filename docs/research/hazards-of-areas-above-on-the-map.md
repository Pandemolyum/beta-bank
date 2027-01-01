# Hazards of the Areas Above, on the Map: Open Point

*   **Last updated:** 2027-01-01
*   **Status:** Research for a later phase. Nothing here is decided.

The [review of the map view](../designs/phase-2c-map-view.md) found this gap. It was left out of Phase 2c, to keep that step small.

**The gap:** the map shows a mark for hazards only if the crag itself has one. A hazard that is recorded for an area above it, such as rockfall in a whole valley, is not visible there.

**Why it matters:** from the lists, a climber comes through the page of the area above, with its warnings. From the map, they skip that page. They see the hazard only after they open the crag, as a mark in the [path above it](../FEATURES.md#5-core-data-model-sketch).

## A possible solution

*   The server and the reader of packs already find all areas above a crag, for the field [`above`](../designs/phase-2c-map-view.md#the-rules-in-beta-pack). The same function in `beta-pack` could also say whether one of them has a hazard.
*   The entry below the map could then say "Hazard in an area above", with a link to this area.
*   It would be a new optional field. Downloads from before it would have no such mark until they are updated.

## Questions to answer first

1.  Does a hazard of a large area, such as a whole region, help on each of its crags, or do climbers stop reading the mark?
2.  Should the lists of areas show it too? A climber can also reach them with a link from outside.
3.  How many crags does it concern? Count them with real data first.
