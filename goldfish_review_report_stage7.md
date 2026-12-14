# Goldfish Annotated Review Report

**Status: resolved** (2026-12-14). All `PROPOSE FIX` items were accepted and applied. The user answered R1 and changed R32. `CONTEST` and `DECLINE` items were not changed.

**Target:** `docs/designs/phase-0b-data-types-grades-topo.md` (`1..443`, plus the lines of the plan that must change with them)
**Date:** 2026-12-14
**Input:** `critic_report.md` (K), and the Major findings of `zoom_out_report.md` (Z, C) and `comprehension_report.md` (Stage 6)

| Suggestion | Major | Nit | Meaning |
|---|---|---|---|
| ESCALATE | 0 | 0 | Needs a fact that only you have |
| PROPOSE FIX | 26 | 8 | Applied with "auto accept" |
| CONTEST | 4 | 0 | No change proposed, with evidence |
| DECLINE | 0 | 4 | Recorded, not fixed |

Related findings are grouped, so one item can cover several. All edits were tested on a copy: each text to replace occurs exactly once, and no two edits overlap. Line numbers refer to the document before any edit.

## Prioritized Findings & AI Suggestions

### R1. Two figures have no described sample - Severity: Major

*   **Findings:** D-N6, T-M3 (K13)
*   **Affected Scope:** line 359 (Changes to the current sketch)
*   **Discrepancy Description:** The design does not say which region and date the 43,432 OSM grades and the 17,373 OSM lengths come from.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** **Answered by the user:** the figures come from earlier research on OSM data. Public tag counts (taginfo, data of 2026-12-14) match both exactly. The grades are the worldwide values of `yds_class`, `hueco`, `french`, `font` and `uiaa` (7,167 + 1,257 + 11,257 + 1,318 + 22,433). The lengths are `climbing:length` and `climbing:length:max` (16,493 + 880). OSM also has 474 values of `climbing:length:min`, so the claim about ranges must be limited to single values.
*   ***Proposed Edit:***

    Line 359, replace:

    ````text
    | None of 17,373 OSM length values is a range or marked as approximate |
    ````

    with:

    ````text
    | None of the 17,373 values of `climbing:length` and `climbing:length:max` in OSM worldwide is a range or marked as approximate. The separate `:min` and `:max` tags stay in `original`. |
    ````

### R2. Topo line figures do not name their sample - Severity: Major

*   **Findings:** T-M3 (K13)
*   **Affected Scope:** line 58 (Why the planned types do not fit); line 333 (What we have already tried); line 59 (Why the planned types do not fit)
*   **Discrepancy Description:** "139 exist today" and "137 of 8,290" do not say where the data comes from.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `concepts_brief.md` lists the 8,290 values as "OSM topo lines, worldwide".
*   ***Proposed Edit:***

    Line 58, replace:

    ````text
    OSM topo lines can contain dotted segments. 139 exist today.
    ````

    with:

    ````text
    OSM topo lines can contain dotted segments. We found 139 in the topo lines of the whole world.
    ````

    Line 333, replace:

    ````text
    read all collected data:
    ````

    with:

    ````text
    read the data that we collected. The OSM grades and topo lines are all those worldwide on 2026-12-14. The grades come from the tags `climbing:grade:yds_class`, `hueco`, `french`, `font` and `uiaa`:
    ````

    Line 59, replace:

    ````text
    changes 137 of 8,290 topo values
    ````

    with:

    ````text
    changes 137 of the 8,290 topo lines in OSM
    ````

### R3. Pitches lose their OSM identity, and their mapping is not explained - Severity: Major

*   **Findings:** D-M1 (K1), C1, Stage 6 M2, T-N11 (K46)
*   **Affected Scope:** line 173 (Records and sources); line 217 (Fields); line 235 (Fields); line 604 (From OSM); line 666 (Real records)
*   **Discrepancy Description:** A separately mapped pitch is its own OSM object, but `Pitch` has no ID, version or tags. No rule says how pitch objects become `pitches`.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Found independently in three stages. An optional `info` on `Pitch` is the smallest change that keeps Goal 3 and allows corrections to be written back to OSM. The wiki does not say that the members are in climbing order, so the design must not promise that.
*   ***Proposed Edit:***

    Line 173, replace:

    ````text
    Because each record has exactly one source, every value in it does too, and no value needs a source of its own.
    ````

    with:

    ````text
    Because each record has exactly one source, every value in it does too, and no value needs a source of its own. The one exception is a pitch that OSM maps as its own object: it has its own `info`, with its ID, version and tags.
    ````

    Line 217, replace:

    ````text
    Pitch        number, grades[], length?
    ````

    with:

    ````text
    Pitch        info?: SourceInfo, number, grades[], length?
    ````

    Line 235, replace:

    ````text
    Their lengths show the danger of a total: "Fantasme" is 45 m long, in pitches of 30 m and 15 m.
    ````

    with:

    ````text
    A total length does not give the longest pitch: "Fantasme" is 45 m long, in pitches of 30 m and 15 m.
    ````

    Line 604, replace:

    ````text
    All tags also stay in `original`.
    ````

    with:

    ````text
    All tags also stay in `original`.

    **Pitches:** each member of the relation that is a way with `climbing=route` becomes one pitch, with its own `info`. Its number is its position among these members, starting at 1. The OSM wiki does not say that members are in climbing order, so the number is not proof of the order. Grades and length come from the tags of that way, by the rules above. Other members, such as paths, are not pitches.
    ````

    Line 666, replace:

    ````text
    Longest pitch of 30 m, pitches without a length,
    ````

    with:

    ````text
    Longest pitch of 30 m, the OSM way that each pitch comes from, pitches without a length,
    ````

### R4. `climbing:bolts=yes` and `=no` are not handled - Severity: Major

*   **Findings:** D-M2 (K2)
*   **Affected Scope:** line 216 (Fields); line 231 (Fields); line 598 (From OSM)
*   **Discrepancy Description:** Both words would count as unreadable. `no` is a known none, and `yes` means that bolts exist but their number is unknown.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The OSM wiki lists both words in its general table, which also applies to routes. Reading them costs one extra case.
*   ***Proposed Edit:***

    Line 216, replace:

    ````text
    Count        text, number?
    ````

    with:

    ````text
    Count        text, value (number | some | unreadable)
    ````

    Line 231, replace:

    ````text
    `noname=yes`, `0` bolts, 
    ````

    with:

    ````text
    `noname=yes`, `0` bolts or `climbing:bolts=no`, 
    ````

    Line 598, replace:

    ````text
    `bolts`, `pitch_count`. On a `route_top`,
    ````

    with:

    ````text
    `bolts`, `pitch_count`. For `climbing:bolts`, `no` is read as 0 and `yes` as "some". On a `route_top`,
    ````

### R5. An anchor tagged as unsafe gives no warning - Severity: Major

*   **Findings:** D-M3 (K3), Z5
*   **Affected Scope:** line 218 (Fields); line 236 (Fields); line 599 (From OSM); line 670 (Real records)
*   **Discrepancy Description:** The design reads `missing_anchor` but ignores `unstable_anchor`, which the wiki describes as "in poor condition or insecure".
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** A bolted anchor with this tag would look safe. The other hazard tags can wait for a screen that shows them, because `original` keeps them. This also gives the safety reason that Z5 asks for to keep "missing".
*   ***Proposed Edit:***

    Line 218, replace:

    ````text
    missing | other text),
                 bolt_count?
    ````

    with:

    ````text
    missing | other text),
                 bolt_count?, unstable
    ````

    Line 236, replace:

    ````text
    `kind` is never used to conclude that lowering off is safe.
    ````

    with:

    ````text
    `kind` is never used to conclude that lowering off is safe. `unstable` is true if OSM has `climbing:hazard:unstable_anchor=yes`, so a bolted anchor in poor condition keeps its warning. Other hazard tags, such as `climbing:hazard:long_runout`, stay in `original` until a screen shows them.
    ````

    Line 599, replace:

    ````text
    `climbing:hazard:missing_anchor` | `anchor`.
    ````

    with:

    ````text
    `climbing:hazard:missing_anchor`, `climbing:hazard:unstable_anchor` | `anchor`.
    ````

    Line 599, replace:

    ````text
    A missing anchor comes from `climbing:hazard:missing_anchor=yes`.
    ````

    with:

    ````text
    A missing anchor comes from `climbing:hazard:missing_anchor=yes`, and `unstable` from `climbing:hazard:unstable_anchor=yes`.
    ````

    Line 670, replace:

    ````text
    So does a missing anchor: the samples have no route with that tag.
    ````

    with:

    ````text
    So does a missing anchor: the samples have no route with that tag. The test for an unstable anchor also uses a made-up record.
    ````

### R6. The start of a route is not identified - Severity: Major

*   **Findings:** D-M4 (K4), T-M12 (K21), Stage 6 M1
*   **Affected Scope:** line 220 (Fields); line 237 (Fields); line 236 (Fields); line 84 (Non-Goals); line 612 (From OpenBeta)
*   **Discrepancy Description:** `Place` does not say whether a position is the start, the top or a calculated centre. A way and its start point can both become records of the same climb, and nothing says who links them.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** A screen could show the top or the centre as the start. Finding OSM objects that belong together needs several objects at once, so it fits the import in step 5. This phase turns one object into one record.
*   ***Proposed Edit:***

    Line 220, replace:

    ````text
    Place        latitude, longitude, belongs_to (this object | its area)
    ````

    with:

    ````text
    Place        latitude, longitude, what (start | top | centre | its area)
    ````

    Line 237, replace:

    ````text
    *   **Order along the wall:** it belongs
    ````

    with:

    ````text
    *   **Place:** an OSM route mapped as a point, or its `route_bottom` point, gives the start. A `route_top` point gives the top. A way or a relation gives only the centre of the object, and a screen must not show that as the start. OpenBeta gives the position of the area.
    *   **Order along the wall:** it belongs
    ````

    Line 236, replace:

    ````text
    Many anchors are on a separate OSM point at the top of the route. That point becomes a second record of the same route, with only an anchor and a place.
    ````

    with:

    ````text
    An anchor can be on a separate OSM point at the top of the route: 238 of 403 North American route ways include one. That point becomes its own route record, with only an anchor and a place. The caller links it to the route.
    ````

    Line 84, replace:

    ````text
    The rules for finding the matches belong to step 6.
    ````

    with:

    ````text
    The rules for finding the matches belong to step 6. OSM can also describe one climb with several objects, such as a way with a `route_bottom` and a `route_top` point. Step 5 links these, using the points of the way and the members of the relation.
    ````

    Line 612, replace:

    ````text
    *   **Place:** belongs to the area, not to the climb.
    ````

    with:

    ````text
    *   **Place:** the position of the area, not of the climb.
    ````

### R7. `Photo` has no source, and covers phone photos too early - Severity: Major

*   **Findings:** D-M5 (K5), Z12
*   **Affected Scope:** line 177 (Records and sources); line 221 (Fields); line 238 (Fields); line 503 (Records)
*   **Discrepancy Description:** `Photo` has no source or sync time, although the project rules require both on every record. Phone photos start in step 19, and their license is an open question.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Reusing `SourceInfo` gives a photo its license, sync time and original metadata with no new type. Photos without a line are not lost, because their tag stays in `original`.
*   ***Proposed Edit:***

    Line 177, replace:

    ````text
                 openbeta(climb | area, uuid)
    ````

    with:

    ````text
                 openbeta(climb | area, uuid)
                 commons(file name)
    ````

    Line 221, replace:

    ````text
    Photo        file (commons name | path on the phone), author, license, width, height,
                 uploaded_at?
    ````

    with:

    ````text
    Photo        info: SourceInfo, author, width, height, uploaded_at?
    ````

    Line 238, replace:

    ````text
    *   **Photo author:** Commons delivers
    ````

    with:

    ````text
    *   **Photos:** this phase covers only photos from Commons. Photos taken with the phone come with step 19, and their license is still [open question 4](../FEATURES.md#6-open-questions). If a route or an area names a photo without a line, the tag stays in `original` until a screen needs it.
    *   **Photo author:** Commons delivers
    ````

    Line 503, replace:

    ````text
    `openbeta/climb/<uuid>` or `user/<id>`
    ````

    with:

    ````text
    `openbeta/climb/<uuid>`, `commons/<file name>` or `user/<id>`
    ````

### R8. Lines are not tied to the photo version they were drawn on - Severity: Major

*   **Findings:** D-M6 (K6), Z11
*   **Affected Scope:** line 281 (Topo lines); line 290 (Topo lines); line 362 (Changes to the current sketch); line 376 (Risks & Mitigations); line 523 (Documentation and project instructions); line 517 (Documentation and project instructions)
*   **Discrepancy Description:** `uploaded_at` describes the photo at import. If the photo is replaced, the line can land on the wrong rock without a warning.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `topo-path-format.md` requires that a line is tied to the image version it was drawn on. An imported line cannot have this, because the tag does not say it, so the design must admit that.
*   ***Proposed Edit:***

    Line 281, replace:

    ````text
    (for example wikimedia_commons:2:path), photo?, text, points[] or unreadable
    ````

    with:

    ````text
    (for example wikimedia_commons:2:path), photo?, photo_version?, text,
               points[] or unreadable
    ````

    Line 290, replace:

    ````text
    *   **Out of range:** 2 lines
    ````

    with:

    ````text
    *   **Photo version:** `photo_version` is the upload time of the photo that the line was drawn on. A line drawn in the app has one. An imported line does not, because the tag does not say which version the mapper used.
    *   **Out of range:** 2 lines
    ````

    Line 362, replace:

    ````text
    | `Photo.revision_id` | Becomes `uploaded_at` |
    ````

    with:

    ````text
    | `Photo.revision_id` | Becomes `Photo.uploaded_at`, and `photo_version` on each line |
    ````

    Line 376, replace:

    ````text
    | The format for topo lines changes |
    ````

    with:

    ````text
    | A Commons photo is replaced, and its lines no longer fit | For lines drawn in the app, `photo_version` differs from `uploaded_at` | Not detected for imported lines. The OSM community is still [discussing this](../FEATURES.md#21-usable-open-sources). |
    | The format for topo lines changes |
    ````

    Line 523, replace:

    ````text
    Says that a line is identified by its source and tag.
    ````

    with:

    ````text
    Says that a line is identified by its source and tag. Replaces `Photo.revision_id` with `Photo.uploaded_at` and `photo_version`.
    ````

    Line 517, replace:

    ````text
    Replaces the sketch in §5 with the types from this design.
    ````

    with:

    ````text
    Replaces the sketch in §5 with the types from this design, including the last paragraph about `Photo.revision_id`.
    ````

### R9. "Whole route" is claimed without checking it - Severity: Major

*   **Findings:** D-M10 (K7), D-N2 (K24), Z5, Stage 6 N1
*   **Affected Scope:** line 271 (Reading lengths); line 276 (Reading lengths)
*   **Discrepancy Description:** Separately mapped pitches do not show what the route's own length means. "Longest pitch" is an option that no rule produces.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The sum of the pitches is the only evidence for a whole-route length. Ignoring the wiki's default of one pitch is safer, because 95% of North American routes state no number, so the design should say that it is deliberate.
*   ***Proposed Edit:***

    Line 271, replace:

    ````text
    covers (whole route | longest pitch | not stated)
    ````

    with:

    ````text
    covers (whole route | not stated)
    ````

    Line 276, replace:

    ````text
    or if each pitch is mapped separately. Otherwise it is "not stated".
    ````

    with:

    ````text
    or if all separately mapped pitches have a readable length and these add up to the route's length, to the nearest metre. Otherwise it is "not stated". The OSM wiki says that a route without `climbing:pitches` has one pitch. We ignore this on purpose, because few routes state the number, and a wrong "whole route" is dangerous.
    ````

### R10. Recovery after a panic is not decided - Severity: Major

*   **Findings:** D-M7, S-M4 (K8)
*   **Affected Scope:** line 375 (Risks & Mitigations)
*   **Discrepancy Description:** Phase 0a left this decision to the first design that keeps state in `beta-core`, which is this one.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** No screen uses the classes yet, so nothing needs to be built now. Every class can be created again from its text, which makes the recovery simple.
*   ***Proposed Edit:***

    Line 375, replace:

    ````text
    | Grade reading is too slow for filters
    ````

    with:

    ````text
    | After a panic, the objects in Rust's memory are unusable | TypeScript receives a `RuntimeError` | Nothing uses the classes in this phase. Before step 8 does, `BetaCore` must discard all objects, load the package again and create the objects again from their last text. |
    | Grade reading is too slow for filters
    ````

### R11. Every caller must handle `free()`, and cleanup is promised - Severity: Major

*   **Findings:** C3, T-M13 (K22)
*   **Affected Scope:** line 304 (The boundary to TypeScript); line 374 (Risks & Mitigations); line 522 (Documentation and project instructions)
*   **Discrepancy Description:** The rule covers all Angular code, and the design says that the garbage collector frees forgotten objects. JavaScript does not guarantee that.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Phase 0a already allows only the `BetaCore` service to import the package, so memory handling can stay there. Components then work with plain values.
*   ***Proposed Edit:***

    Line 304, replace:

    ````text
    The garbage collector frees a forgotten object later, at a time that it chooses.
    ````

    with:

    ````text
    The garbage collector may free a forgotten object later, but this is not guaranteed. Only the `BetaCore` service will handle this: it copies grades and lengths into plain read-only objects and frees the originals. A topo line that is being edited is the exception, and its editor frees it.
    ````

    Line 374, replace:

    ````text
    The garbage collector frees the object later. The rule is added to the project instructions.
    ````

    with:

    ````text
    The garbage collector may free the object later, without a guarantee. The project instructions allow only the `BetaCore` service and the topo editor to hold such objects.
    ````

    Line 522, replace:

    ````text
    Adds: call `free()` on objects from `beta-core` when they are no longer needed, and never insert
    ````

    with:

    ````text
    Adds: only the `BetaCore` service creates objects from `beta-core`. It copies grades and lengths into plain read-only objects and calls `free()`. A topo line that is being edited is the exception, and its editor calls `free()`. Also adds: never insert
    ````

### R12. The result of `convertTo` is not described - Severity: Major

*   **Findings:** Stage 6 M5, D-N5 (K27), T-N14 (K48)
*   **Affected Scope:** line 298 (The boundary to TypeScript); line 302 (The boundary to TypeScript); line 303 (The boundary to TypeScript); line 521 (Documentation and project instructions); line 308 (The boundary to TypeScript)
*   **Discrepancy Description:** A reader cannot tell what TypeScript receives, whether it needs `free()`, or which system names are valid. The rule against passing objects to Rust is broader than needed.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** An array of two texts is the simplest result and needs no `free()`. An object becomes unusable only if Rust takes ownership of it, so the rule can be limited to that.
*   ***Proposed Edit:***

    Line 298, replace:

    ````text
    `convertTo(system)`, which returns the lowest and highest grade |
    ````

    with:

    ````text
    `convertTo(system)`, which returns an array of two texts: the lowest and the highest grade |
    ````

    Line 302, replace:

    ````text
    *   **Unreadable text or an unknown system** returns `undefined`.
    ````

    with:

    ````text
    *   **Systems** are `yds`, `hueco` (the V scale), `french`, `font` and `uiaa`.
    *   **Unreadable text or any other system** returns `undefined`. So does a conversion between route and boulder grades.
    ````

    Line 303, replace:

    ````text
    *   **No object is ever passed back to Rust.** In our test, an object passed to a function could not be used afterwards. Methods avoid this, and a moved point can be read and encoded at once.
    ````

    with:

    ````text
    *   **No object is passed to Rust by value.** Rust would then own it, and in our test it could not be used afterwards. The exported methods only borrow their object, so it can still be read and encoded after a point was moved.
    ````

    Line 521, replace:

    ````text
    and a class object is never passed back to Rust.
    ````

    with:

    ````text
    and a class object is never passed to Rust by value.
    ````

    Line 308, replace:

    ````text
    About 42 KB of this is Rust's code for decimal numbers, which is added once.
    ````

    with:

    ````text
    About 42 KB of this is Rust's code for decimal numbers. More exports that use decimal numbers do not add it again.
    ````

### R13. The OpenBeta adapter assumes the API, and its mapping is incomplete - Severity: Major

*   **Findings:** Z1, Stage 6 M3
*   **Affected Scope:** line 610 (From OpenBeta)
*   **Discrepancy Description:** Step 6 decides between the API and the export, but the adapter already uses the API's field names. Several fields have no stated source.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** I propose to keep the adapter in this phase and state the assumption. The rules for `-1`, V grades in the YDS field and the order along the wall hold for both sources; only the field names could change. The field names below come from the public API's own description, read on 2026-12-14. **The alternative** is to move files 21 and 22 (OpenBeta part) to step 6. Overrule this item if you prefer that.
*   ***Proposed Edit:***

    Line 610, replace:

    ````text
    *   **Not recorded:** empty text, `-1`,
    ````

    with:

    ````text
    True and false arrive as the texts `true` and `false`.

    | API field | Field |
    |---|---|
    | `name`; for an area, `areaName` | `main` |
    | `grades` | `grades`, by the rule below |
    | `type` | `styles` |
    | `fa` | `first_ascent` |
    | `safety`, for example `PG13` or `X` | `safety` |
    | `content.description` | `description` |
    | `metadata.leftRightIndex` | The order along the wall |
    | `length`, `boltsCount`, `pitches` | Not read in this phase. They stay in `original`. |

    These names are an assumption. Step 6 still has to choose between the API and the export, see [Open Questions](#open-questions). If it chooses the export, this table changes, and the rules below stay.

    *   **Not recorded:** empty text, `-1`,
    ````

### R14. User records overlap with the planned `Edit` type - Severity: Major

*   **Findings:** Z3
*   **Affected Scope:** line 191 (Records and sources)
*   **Discrepancy Description:** The design does not say how a user record relates to `Edit`, which the spec adds in step 27.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** A user record can stay small if the design says what it cannot do. It only adds values. Status, removal and publishing need more than a value, and the non-goals already leave edits to a later phase.
*   ***Proposed Edit:***

    Line 191, replace:

    ````text
    and is one record with only the fields that the user gave.
    ````

    with:

    ````text
    and is one record with only the fields that the user gave. It can only add values. Saying that another source is wrong, the state of a review, and what happens to the record after publishing belong to the `Edit` type in step 27.
    ````

### R15. The role of `original` is not stated - Severity: Major

*   **Findings:** Z2, T-N10 (K45)
*   **Affected Scope:** line 189 (Records and sources)
*   **Discrepancy Description:** A value exists as original text and as a typed field. The design does not say which one counts, although the spec does.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The spec says that original data is the authority. The rest of Z2, about postponing the records, is contested in R30.
*   ***Proposed Edit:***

    Line 189, replace:

    ````text
    *   **Original data:** `original` keeps the OSM tags or the OpenBeta fields as they arrived. If a parser improves later, the values can be read again from it.
    ````

    with:

    ````text
    *   **Original data:** `original` keeps the OSM tags unchanged and the OpenBeta fields as text. It is the authority, as the [spec](../FEATURES.md#5-core-data-model-sketch) requires: the other fields are read from it, and can be read again if a parser improves.
    ````

### R16. Rejections name the author instead of a reason - Severity: Major

*   **Findings:** D-M8, T-M8, D-M9, S-M1, S-M2, T-M9 (K9, K10)
*   **Affected Scope:** line 380 (Alternatives Considered); line 386 (Alternative A: Our own grade conversion table); line 392 (Alternative B: Combine several published grade tables); line 398 (Alternative C: Plain JavaScript objects across the boundary (`tsify`)); line 404 (Alternative D: Calculate the trust state in this phase); line 410 (Alternative E: A source on every single value)
*   **Discrepancy Description:** Alternatives A to E say "Rejected by author". B gives no reason, and A's main reason contradicts line 261.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Each rejection now starts with the trade-off that the document already lists. **Please check B:** its reasons come from its own Cons, and you made that decision.
*   ***Proposed Edit:***

    Line 380, replace:

    ````text
    The author chose between the options in A to E. The others are technical choices made during drafting and review.
    ````

    with:

    ````text
    Each alternative ends with the trade-off that decided it.
    ````

    Line 386, replace:

    ````text
    Rejected by author: OpenBeta's table is used as it is. It exists, its MIT license fits this project, and its conversions match the source of most of our North American data.
    ````

    with:

    ````text
    OpenBeta's table is used as it is. It exists, its MIT license fits this project, it comes from the same project as most of our North American data, and nobody has to judge each row.
    ````

    Line 392, replace:

    ````text
    Rejected by author, in favor of OpenBeta's table.
    ````

    with:

    ````text
    The ranges would be wider, and the license question for Wikipedia's table would have to be answered first. OpenBeta's table has neither problem.
    ````

    Line 398, replace:

    ````text
    Rejected by author: classes are smaller and need no new library.
    ````

    with:

    ````text
    Classes gave a smaller package in our test and need no new library.
    ````

    Line 404, replace:

    ````text
    Rejected by author: it moves to the phase that collects confirmations.
    ````

    with:

    ````text
    Nothing can use it before users can confirm values, so it moves to the phase that collects confirmations.
    ````

    Line 410, replace:

    ````text
    Rejected by author, who approved the model with one record per source. That model gives every value a source with plain types.
    ````

    with:

    ````text
    One record per source gives every value a source with plain types, and importing a source again replaces one record.
    ````

### R17. Risks do not cover security or scale - Severity: Major

*   **Findings:** S-M3 (K11)
*   **Affected Scope:** line 372 (Risks & Mitigations); line 376 (Risks & Mitigations)
*   **Discrepancy Description:** Two security risks are handled elsewhere in the document but are missing from the risk table, and scale is not mentioned.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The mitigations exist already. Only the rows and one sentence on scale are missing.
*   ***Proposed Edit:***

    Line 372, replace:

    ````text
    | Climbers disagree with OpenBeta's table |
    ````

    with:

    ````text
    | The HTML in a photo's author field contains harmful code | Not detected | The text is stored unchanged. The project instructions will forbid inserting it into the page as HTML. |
    | Harmful or malformed text makes a parser crash | Random texts in the tests | Clippy rejects the usual causes of a crash, and text that cannot be read is kept as unreadable. |
    | Climbers disagree with OpenBeta's table |
    ````

    Line 376, replace:

    ````text
    A line that cannot be read keeps its text. |
    ````

    with:

    ````text
    A line that cannot be read keeps its text. |

    Scale is not measured yet. Each record keeps its original text next to the values read from it. This phase stores nothing, so step 5 must measure the memory and storage that this needs.
    ````

### R18. Two totals for matched routes - Severity: Major

*   **Findings:** T-M2, D-N6 (K12)
*   **Affected Scope:** line 51 (Why the planned types do not fit); line 53 (Why the planned types do not fit)
*   **Discrepancy Description:** 958 and 981 matched routes appear without an explanation.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `concepts_brief.md` explains it: 958 by name and distance, plus 23 by similar spelling, not checked by hand.
*   ***Proposed Edit:***

    Line 51, replace:

    ````text
    We matched 958 routes at Red River Gorge, Kentucky, by name and distance. In 205 of them,
    ````

    with:

    ````text
    At Red River Gorge, Kentucky, we matched 981 routes, without checking them by hand: 958 by name and distance, and 23 by similar spelling. In 205 of the 958,
    ````

    Line 53, replace:

    ````text
    write the name differently for 105 of 981 matched routes at Red River Gorge,
    ````

    with:

    ````text
    write the name differently for at least 105 of these 981 routes,
    ````

    Line 53, replace:

    ````text
    for example "Sams Boy Toy" and "Sam's Boy Toy".
    ````

    with:

    ````text
    for example "Sams Boy Toy" and "Sam's Boy Toy". Routes with very different names were not matched.
    ````

### R19. Goal 6 gives a reason that does not fit the design - Severity: Major

*   **Findings:** T-M4 (K14)
*   **Affected Scope:** line 74 (Goals)
*   **Discrepancy Description:** The range comes from one table, so it does not show where published tables disagree.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The real reason is that one grade can cover several grades of another system.
*   ***Proposed Edit:***

    Line 74, replace:

    ````text
    Published tables disagree, so a single result would claim too much.
    ````

    with:

    ````text
    One grade can match several grades in another system, so a single result would hide some of them.
    ````

### R20. French and Font grades are said to be calculated, without full evidence - Severity: Major

*   **Findings:** T-M7 (K15)
*   **Affected Scope:** line 261 (Reading grades)
*   **Discrepancy Description:** The evidence is only in the plan and covers only French. The design also leaves out the condition for ignoring these grades.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The figure comes from the plan. **Please check the sentence about Font:** I found no measurement for it, so it is marked as assumed.
*   ***Proposed Edit:***

    Line 261, replace:

    ````text
    OpenBeta also gives a French or Font grade for most climbs, but calculates it from the YDS or V grade. These are ignored, because they would look like a second opinion. Some even differ from OpenBeta's own table:
    ````

    with:

    ````text
    OpenBeta also gives a French or Font grade for most climbs. The French grade is calculated: for 129,767 of 129,785 North American climbs with both, it depends only on the YDS grade. We assume the same for Font grades, which we did not measure. If a climb has a YDS or V grade, its French and Font grades are ignored, because they would look like a second opinion. Some differ from OpenBeta's own table:
    ````

### R21. The overview describes features that do not exist - Severity: Major

*   **Findings:** T-M1 (K16), T-N1 (K37)
*   **Affected Scope:** line 12 (Overview); line 14 (Overview)
*   **Discrepancy Description:** The overview uses the present tense, but the app has one placeholder page.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `CLAUDE.md` says that there are no features yet.
*   ***Proposed Edit:***

    Line 12, replace:

    ````text
    Beta Bank is an app for outdoor climbers. It shows climbing areas, routes and topos (photos with route lines drawn on them), and works without a network. Its route data comes from two open databases: OpenStreetMap (OSM) and OpenBeta.
    ````

    with:

    ````text
    Beta Bank will be an app for outdoor climbers. It will show climbing areas, routes and topos (photos with route lines drawn on them), and work without a network. Today it has one placeholder page. Its route data will come from two open databases, OpenStreetMap (OSM) and OpenBeta, and its photos from Wikimedia Commons.
    ````

    Line 14, replace:

    ````text
    runs as native code on the server and as WebAssembly (WASM) in the app. So far it only returns its own version.
    ````

    with:

    ````text
    compiles to native code for the server and to WebAssembly (WASM) for the app. So far it only returns its version and the build commit.
    ````

### R22. Goals 9 and 10 claim more than the tests show - Severity: Major

*   **Findings:** T-M5 (K17), T-N7 (K42)
*   **Affected Scope:** line 77 (Goals); line 78 (Goals); line 314 (How it is tested)
*   **Discrepancy Description:** Records are tested only in the native build, and random texts cannot prove that no input crashes a parser.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Both stay as requirements, limited to what is checked.
*   ***Proposed Edit:***

    Line 77, replace:

    ````text
    The same test cases give the same results in both.
    ````

    with:

    ````text
    The shared test cases for grades, lengths and topo lines give the same results in both. Records are tested only in the native build.
    ````

    Line 78, replace:

    ````text
    **No input can crash the parsers.** Any text gives
    ````

    with:

    ````text
    **The parsers must not crash on any input.** Any text gives
    ````

    Line 314, replace:

    ````text
    so a difference between the two builds fails a test.
    ````

    with:

    ````text
    so a build that gives a different result for a listed text fails a test.
    ````

### R23. "Parser modules" is not defined - Severity: Major

*   **Findings:** T-M6 (K18), Stage 6 M4, Z8
*   **Affected Scope:** line 79 (Goals); line 169 (Overview of the parts); line 317 (How it is tested); line 497 (Coverage); line 683 (Verification Plan)
*   **Discrepancy Description:** The modules `osm`, `openbeta` and `photo` also read source data, but are left out of the coverage target without saying so. The check that coverage works may not fail as expected.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `boundary.rs` is compiled only for WASM, so a native coverage run leaves it out. Removing the tests for grades, probably the largest of the three files, is a safer trial than removing those for lengths.
*   ***Proposed Edit:***

    Line 79, replace:

    ````text
    Tests run at least 90% of the lines in the parser modules, and CI checks this.
    ````

    with:

    ````text
    Tests run at least 90% of the lines in `grade`, `length` and `topo` together, and CI checks this. Other modules that read source objects, such as `osm`, are tested with real records instead.
    ````

    Line 169, replace:

    ````text
    The parsers know nothing about records or sources.
    ````

    with:

    ````text
    The parsers `grade`, `length` and `topo` know nothing about records or sources.
    ````

    Line 317, replace:

    ````text
    less than 90% of the lines in the parser modules.
    ````

    with:

    ````text
    less than 90% of the lines in `grade`, `length` and `topo` together.
    ````

    Line 497, replace:

    ````text
    File 15 is needed from step 1 on.
    ````

    with:

    ````text
    The limit applies to the three parser files together. `boundary.rs` is not in the list, because it is compiled only for WASM.

    File 15 is needed from step 1 on.
    ````

    Line 683, replace:

    ````text
    On a test branch, remove the tests for lengths
    ````

    with:

    ````text
    On a test branch, remove the tests for grades, including the random texts
    ````

### R24. A required check sounds optional - Severity: Major

*   **Findings:** T-M10 (K19), T-N6 (K41)
*   **Affected Scope:** line 345 (What we have already tried); line 371 (Risks & Mitigations); line 65 (Why solve this before any screen exists); line 195 (Fields); line 370 (Risks & Mitigations)
*   **Discrepancy Description:** Line 345 says that the author "should" check the expected results, but the plan requires it before the parsers are merged.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The check is the only protection against grades that are read wrongly without an error.
*   ***Proposed Edit:***

    Line 345, replace:

    ````text
    The list of expected results has that role, and the author should check it.
    ````

    with:

    ````text
    The list of expected results checks that.
    ````

    Line 371, replace:

    ````text
    The author checks the list. The original text is always kept, so values can be read again.
    ````

    with:

    ````text
    The author checks the list before the parsers are merged. The original text is always kept, so values can be read again.
    ````

    Line 65, replace:

    ````text
    To limit it, every type in this design must hold real records,
    ````

    with:

    ````text
    To limit it, every type and field in this design must hold real records,
    ````

    Line 195, replace:

    ````text
    Each field must hold real records today or have a named later step that needs it.
    ````

    with nothing (delete).

    Line 370, replace:

    ````text
    Types hold real records in tests. Nothing is stored yet,
    ````

    with:

    ````text
    Types hold real records in tests, except for cases that the samples do not contain. Nothing is stored yet,
    ````

### R25. No prototype result for lengths - Severity: Major

*   **Findings:** T-M11 (K20)
*   **Affected Scope:** line 333 (What we have already tried); line 341 (What we have already tried); line 347 (What we have already tried)
*   **Discrepancy Description:** Length is the value that matters most for safety, but the table of results leaves it out.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `concepts_brief.md` has the results: 3,170 of 3,222 North American and 814 of 819 Czech-region lengths were read. It also says that routes were loaded as one record per source.
*   ***Proposed Edit:***

    Line 333, replace:

    ````text
    A prototype with the grade and topo rules above
    ````

    with:

    ````text
    A prototype with the parser rules above
    ````

    Line 341, replace:

    ````text
    | OSM topo lines | 8,290 | 83, which are not lines |
    ````

    with:

    ````text
    | OSM lengths in North America and the Czech region | 4,041 | 57, of which 52 are `0` |
    | OSM topo lines | 8,290 | 83, which are not lines |
    ````

    Line 347, replace:

    ````text
    **Not tried yet:** anchors,
    ````

    with:

    ````text
    A second prototype loaded routes as one record per source, and no route was rejected.

    **Not tried yet:** anchors,
    ````

### R26. The length warning will appear on almost every route - Severity: Major

*   **Findings:** C4
*   **Affected Scope:** line 373 (Risks & Mitigations)
*   **Discrepancy Description:** Nearly all lengths are uncertain, so a constant warning may be ignored. Some suspicious lengths can be detected.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The spec already decides that every unconfirmed length shows a warning, so that part stays. The risk table can name extra warnings as work for step 8, without building them now.
*   ***Proposed Edit:***

    Line 373, replace:

    ````text
    | A wrong length leads to an accident | Not detected | Each length states what is known about its unit and what it covers.
    ````

    with:

    ````text
    | A wrong length leads to an accident | Not detected in this phase | Each length states what is known about its unit and what it covers. Step 8 can add warnings for suspicious values, such as a long route without pitch information. It must never remove the basic warning.
    ````

### R27. A photo that may not be shown is also not recorded - Severity: Major

*   **Findings:** C2
*   **Affected Scope:** Lines 69, 221; file 19
*   **Discrepancy Description:** The app could not tell "no photo" from "photo with incomplete attribution".
*   ***AI Suggestion:*** CONTEST
*   ***Justification:*** Line 281 gives each topo line a `photo?` field, and the tag stays in `original`. The app therefore knows that a photo exists, even if the `Photo` is rejected. Rejecting it is the strongest protection against showing it. Goal 1 records this decision. In the author's test, 200 of 200 photos had both an author and a license.

### R28. `movePoint` is exported before an editor exists - Severity: Major

*   **Findings:** Z4
*   **Affected Scope:** Lines 75, 119-123, 300
*   **Discrepancy Description:** Only tests call it in this phase.
*   ***AI Suggestion:*** CONTEST
*   ***Justification:*** Goal 7 ("Editing one point does not change the others") and CUJ 3 require the method, and Goal 9 requires the same result in both builds. Rounding a moved point is the kind of decimal arithmetic where a WASM test is useful. The cost is one method.

### R29. The methods that collect values have no caller yet - Severity: Major

*   **Findings:** Z4
*   **Affected Scope:** Lines 71, 107-111, 187; line 575
*   **Discrepancy Description:** `names()`, `grades()` and similar methods add little before step 8.
*   ***AI Suggestion:*** CONTEST
*   ***Justification:*** CUJ 1 is exactly this call: ask a route for its names and grades and get each with its source. Goal 3 requires it. Without the methods, every caller would write the same loop.

### R30. Records should wait for step 5 - Severity: Major

*   **Findings:** Z2
*   **Affected Scope:** Lines 61-65, 434-440, 454
*   **Discrepancy Description:** Nothing is stored before step 5, so the types could be designed together with the import.
*   ***AI Suggestion:*** CONTEST
*   ***Justification:*** Alternative J (lines 434-440) considers this and gives the reasons against it. Line 454 already allows the parsers to be merged before the records start.

### R31. The topo format has a limit of 255 characters - Severity: Nit

*   **Findings:** D-N1 (K23)
*   **Affected Scope:** line 290 (Topo lines)
*   **Discrepancy Description:** `encode()` can return text that OSM does not accept.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The saved wiki page confirms the limit.
*   ***Proposed Edit:***

    Line 290, replace:

    ````text
    They are read and written unchanged.
    ````

    with:

    ````text
    They are read and written unchanged.
    *   **Length limit:** an OSM value can have at most 255 characters, which is about 20 points. `encode()` does not check this. Step 24, the export, must.
    ````

### R32. Grades in the other case are rejected without need - Severity: Nit

*   **Findings:** D-N3 (K25)
*   **Affected Scope:** line 258 (Reading grades); line 540 (Grade rules); line 548 (Grade rules); line 639 (Expected results)
*   **Discrepancy Description:** The system is already known, so `7B` and `7b` cannot be confused.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** **Decided by the user:** accept both cases, because people often do not write the case that a system uses. Worldwide, at most 11 French and Font values in OSM change from unreadable to readable. A Font grade that a mapper put in the French tag is now read as a French grade.
*   ***Proposed Edit:***

    Line 258, replace:

    ````text
    YDS and V grades can be in upper or lower case. French grades must be in lower case and Font grades in upper case, because `7B` and `7b` mean different things.
    ````

    with:

    ````text
    All grades can be in upper or lower case, because people often do not use the usual one. The source says which system a grade belongs to, so `7B` in a French field is read as French 7b. The prototype below still rejected such values, at most 11 in OSM worldwide.
    ````

    Line 540, replace:

    ````text
    2.  Unreadable if: YDS does not start with `5.`, French contains an upper-case letter, or Font contains a lower-case letter. From here on, case does not matter.
    ````

    with:

    ````text
    2.  Unreadable if YDS does not start with `5.`. Upper and lower case are the same in every system.
    ````

    Line 548, replace:

    ````text
    Font grades are returned in upper case.
    ````

    with:

    ````text
    Font grades are returned in upper case and French grades in lower case, whatever the case of the text that was read.
    ````

    Line 639, replace:

    ````text
    | French | `7B`, `?`, `progetto/WIP`, `4b/4a` | Unreadable |
    ````

    with:

    ````text
    | French | `7B` | The same as `7b` |
    | Font | `6a` | The same as `6A` |
    | French | `?`, `progetto/WIP`, `4b/4a` | Unreadable |
    ````

### R33. A boulder with one problem can have a grade - Severity: Nit

*   **Findings:** D-N7 (K28)
*   **Affected Scope:** line 238 (Fields)
*   **Discrepancy Description:** `AreaRecord` has no grades, so such a grade is only in `original`.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Stating the limit is enough until someone counts these cases.
*   ***Proposed Edit:***

    Line 238, replace:

    ````text
    and a screen must never insert it into the page as HTML.
    ````

    with:

    ````text
    and a screen must never insert it into the page as HTML.
    *   **Known limit:** OSM allows a grade on a boulder that has a single problem. `AreaRecord` has no grades, so this grade stays in `original`.
    ````

### R34. "Has no lengths" and "writes `-1`" look contradictory - Severity: Nit

*   **Findings:** D-N8, T-N4 (K29), Stage 6 N8
*   **Affected Scope:** line 43 (What climbers need to know)
*   **Discrepancy Description:** Both describe the same fact.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** `concepts_brief.md` says that `-1` is in every row of the export.
*   ***Proposed Edit:***

    Line 43, replace:

    ````text
    It has no lengths or bolt counts in its [export of 232,037 climbs](https://github.com/OpenBeta/parquet-exporter/releases/tag/v2026-12-13).
    ````

    with:

    ````text
    Its [export of 232,037 climbs](https://github.com/OpenBeta/parquet-exporter/releases/tag/v2026-12-13) has no bolt counts, and every length in it is `-1`, which means unknown.
    ````

### R35. "Risks & Mitigations" is a level 3 heading - Severity: Nit

*   **Findings:** S-N1 (K31)
*   **Affected Scope:** line 366 (Changes to the current sketch)
*   **Discrepancy Description:** Phase 0a uses level 2.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The link to the heading does not change.
*   ***Proposed Edit:***

    Line 366, replace:

    ````text
    ### Risks & Mitigations
    ````

    with:

    ````text
    ## Risks & Mitigations
    ````

### R36. `Grade` has no type block, and the table is hard to follow - Severity: Nit

*   **Findings:** S-N2 (K32), T-N12, S-N4 (K34), Stage 6 N3
*   **Affected Scope:** line 240 (Fields); line 242 (Reading grades); line 251 (Reading grades); line 252 (Reading grades); line 266 (Reading grades); line 193 (Records and sources)
*   **Discrepancy Description:** `Grade` is the only main type without a definition in the design. Some example rows give one result for several inputs.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The fields come from "Grade rules" in the plan.
*   ***Proposed Edit:***

    Line 240, replace:

    ````text
    ### Reading grades
    ````

    with:

    ````text
    ### Reading grades

    ```text
    Grade    system, text, rows (first, last) or unreadable, uncertain
    ```
    ````

    Line 242, replace:

    ````text
    A grade that is harder is further down.
    ````

    with:

    ````text
    Each column is a grade system, and grades in the same row are equally hard. Harder grades are in later rows, and one grade can cover several rows.
    ````

    Line 251, replace:

    ````text
    | `5.9+`, `3-` (UIAA) | The table has only the plain grade: take the lower or upper half of its rows | Upper half of 5.9 |
    ````

    with:

    ````text
    | `5.9+`, `3-` (UIAA) | The table has only the plain grade: take the lower or upper half of its rows | Upper half of 5.9, lower half of UIAA 3 |
    ````

    Line 252, replace:

    ````text
    | From the first grade to the second | V2 to V3 |
    ````

    with:

    ````text
    | From the first grade to the second | V2 to V3, UIAA 6+ to 7-, 5.10b to c, 5.10d to 5.11a |
    ````

    Line 266, replace:

    ````text
    **Consequence of this table:** it decides what users see, including where it differs from other tables. It gives
    ````

    with:

    ````text
    **Differences from other tables:** users see the result of this table. For example, it gives
    ````

    Line 193, replace:

    ````text
    ### Fields
    ````

    with:

    ````text
    ### Fields

    `?` marks an optional field, and `[]` a list.
    ````

### R37. The table of changes is incomplete - Severity: Nit

*   **Findings:** S-N3 (K33), D-M5
*   **Affected Scope:** line 361 (Changes to the current sketch)
*   **Discrepancy Description:** Several changes from the sketch have no row.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The rows follow from a comparison with `FEATURES.md` §5.
*   ***Proposed Edit:***

    Line 361, replace:

    ````text
    | `Photo.area_id` | Removed |
    ````

    with:

    ````text
    | `name` | Becomes `Names`, with a main name and others | Sources write names differently |
    | `Area.parent_id`, `Route.area_id` | Become a list of parents | An area or a route can be in two areas |
    | `Route.grades` by system | Becomes a list | Each grade contains its system |
    | `Pitch.description` | Removed | We found no data for it |
    | `TopoLine.id`, `photo_id`, `route_id` | Replaced by the source, the tag and the photo's name | These identify a line already |
    | `Photo.id`, `commons_file`, `license` | Become part of `SourceInfo` | A photo has a source like any other record |
    | `Photo.local_uri` | Postponed to step 19 | No photo is taken with the phone before |
    | `Photo.area_id` | Removed |
    ````

### R38. Wording that is vague or goes too far - Severity: Nit

*   **Findings:** T-N2, T-N3, T-N5, T-N8, T-N9, T-N13, T-N15, T-N16, T-N17 (K38-K40, K43, K44, K47, K49-K51)
*   **Affected Scope:** line 28 (What climbers need to know); line 41 (What climbers need to know); line 63 (Why solve this before any screen exists); line 95 (Open Questions); line 101 (Open Questions); line 125 (CUJ 3: Change one point of a topo line); line 127 (CUJ 4: Receive data that makes no sense); line 274 (Reading lengths); line 315 (How it is tested); line 319 (How it is tested); line 363 (Changes to the current sketch); line 385 (Alternative A: Our own grade conversion table); line 420 (Alternative G: Keep records outside the route and link them by key); line 438 (Alternative J: Design the types in step 5, together with the import)
*   **Discrepancy Description:** Nine small wording findings from the style review.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Each edit narrows a claim or removes an opinion. None changes the design.
*   ***Proposed Edit:***

    Line 28, replace:

    ````text
    A wrong length is dangerous, because a climber can be lowered off the end of a rope that is too short.
    ````

    with:

    ````text
    A recorded length that is too short is dangerous: a climber may bring a rope that is too short and be lowered off its end.
    ````

    Line 41, replace:

    ````text
    | Type of anchor | About 100 tags, spread over several keys | |
    ````

    with:

    ````text
    | Type of anchor | Not counted | About 100 tags, spread over several keys |
    ````

    Line 63, replace:

    ````text
    Every later phase stores or shows these types:
    ````

    with:

    ````text
    Later phases store or show these types:
    ````

    Line 95, replace:

    ````text
    Each one lists the step that needs the answer.
    ````

    with:

    ````text
    Each one lists the step that needs the answer, if it is known.
    ````

    Line 101, replace:

    ````text
    *   **Confirming lengths and anchors:** when
    ````

    with:

    ````text
    *   **Confirming lengths and anchors (step not decided):** when
    ````

    Line 125, replace:

    ````text
    ### CUJ 4: Receive data that makes no sense
    ````

    with:

    ````text
    ### CUJ 4: Load a record with unreadable values
    ````

    Line 127, replace:

    ````text
    an OSM route whose grade is `progetto/WIP` and whose topo tag contains a file name
    ````

    with:

    ````text
    a made-up OSM route with two faults from real data: the grade `progetto/WIP`, and a file name in the topo tag
    ````

    Line 274, replace:

    ````text
    *   A number alone is in metres,
    ````

    with:

    ````text
    *   A number alone is read as metres,
    ````

    Line 315, replace:

    ````text
    so a parser that gives up more often fails the test.
    ````

    with:

    ````text
    so a change that makes more values unreadable fails the test.
    ````

    Line 319, replace:

    ````text
    `unwrap`, `expect`, direct indexing
    ````

    with:

    ````text
    `unwrap`, `expect`, `panic!`, direct indexing
    ````

    Line 363, replace:

    ````text
    (step 34) | No data exists |
    ````

    with:

    ````text
    (step 34) | We found no data for this in our samples |
    ````

    Line 385, replace:

    ````text
    *   **Cons**: The most work. Someone
    ````

    with:

    ````text
    *   **Cons**: We would have to write and check every row. Someone
    ````

    Line 420, replace:

    ````text
    Matches how a database will probably store them.
    ````

    with:

    ````text
    Matches a database with separate tables, which step 5 may use.
    ````

    Line 438, replace:

    ````text
     This is the strongest argument against this phase.
    ````

    with nothing (delete).

### R39. Differences from sandbag are not listed - Severity: Nit

*   **Findings:** D-N4 (K26), Z10
*   **Affected Scope:** Lines 250, 262, 345
*   **Discrepancy Description:** The design does not compare its reading rules with sandbag's own tests.
*   ***AI Suggestion:*** DECLINE
*   ***Justification:*** Useful, but it needs someone to run the comparison. It fits the author's check of the expected results.

### R40. Steps and some external sources are not linked - Severity: Nit

*   **Findings:** S-N5 (K35)
*   **Affected Scope:** Throughout
*   **Discrepancy Description:** Step numbers, `tsify` and openclimbing.org have no link.
*   ***AI Suggestion:*** DECLINE
*   ***Justification:*** The overview already links the build plan. A link on every step would add noise.

### R41. No user journey covers grade conversion - Severity: Nit

*   **Findings:** S-N6 (K36)
*   **Affected Scope:** Lines 103-135
*   **Discrepancy Description:** Goal 6 has no journey.
*   ***AI Suggestion:*** DECLINE
*   ***Justification:*** The expected results already list conversions.

### R42. Nits from Stages 5 and 6 - Severity: Nit

*   **Findings:** Z6, Z7, Z9, C5, C6, Stage 6 N2, N4-N6, N9-N12
*   **Affected Scope:** See those reports
*   **Discrepancy Description:** They do not affect the feature section, or concern details of the plan.
*   ***AI Suggestion:*** DECLINE
*   ***Justification:*** Stage 9 reviews the plan and can raise them again. They stay in `zoom_out_report.md` and `comprehension_report.md`.
