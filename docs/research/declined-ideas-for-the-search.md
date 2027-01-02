# Declined Ideas for the Search

*   **Last updated:** 2027-01-02
*   **Status:** Declined by the author on 2027-01-02, for step 14 of the [build plan](../designs/PLAN-OVERVIEW.md#phase-2-offline-the-core-promise). A later step can take one up again.

The review of the [search and its filters](../designs/phase-2d-search-and-filters.md) brought up these ideas. The design does not have them. Its own [alternatives](../designs/phase-2d-search-and-filters.md#alternatives-considered) are not repeated here.

| Idea | Why it was declined |
|---|---|
| A second, longer pause before the server is asked, or asking it at once with Enter | One more path to build and test. The pause of 250 ms is enough, and step 25 limits requests. |
| Asking the server at the same time as the downloads, and again if a pack turns out to be damaged | It saves about 80 ms, and only for the first search. |
| An index of its own for each pack, so that an update of one download does not make the index of all again | Making it again costs about 55 ms for each large pack on the computer, and only after a download has changed. |
| Finding names of climb and crag together, such as "chimney long wall" | It is a [non-goal](../designs/phase-2d-search-and-filters.md#non-goals), and a search limited to the crag does the same. |
| "Show more" with a limit of its own for each list | The lists have at most 100 entries and no "Show more", so nothing is left to solve. |
| The server answers from the old index while it makes a new one | A search after an import must find the new climbs, and imports are run by hand. |
| Another limit than 18 rows for wide grades in the French system | A climb with "5/6" is listed as unclear, so it is not lost. |
| Sending only those downloaded areas that matter for the limit of the search | Little gain as long as the server is not public. Step 25 [decides about it](../designs/phase-2d-search-and-filters.md#notes-for-later-steps). |
| Building the index of the server for 200,000 climbs now | Today there are 3,356 climbs. The design [names the way to grow](../designs/phase-2d-search-and-filters.md#risks--mitigations). |
| Leaving all details of the code out of the design | Detailed plans are the convention of this repository. Only details that decide nothing were removed. |
