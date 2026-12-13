# Concept Brief: Beta Bank Phase 0, Foundations

- **Author:** Pandemolyum
- **Date:** 2026-12-13

## Overview

Phase 0 sets up the repo and the shared logic that later phases build on. It has no user-facing features. It covers:

1. A Cargo workspace (`beta-core`, `beta-server`, `beta-ingest`) and an Angular + Capacitor Android app that uses `beta-core` through WASM.
2. GitHub Actions that build and test all of it on every pull request and push to main.
3. Domain types that keep the original OSM and OpenBeta data and the values parsed from them.
4. Grade parsing for six systems, and conversion for five of them (British grades are shown as text).
5. A codec for the OSM tag `wikimedia_commons:path`.

Source documents: [FEATURES.md](docs/FEATURES.md) and [PLAN-OVERVIEW.md, Phase 0](docs/designs/PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features).

Seven reviewers read the concept. All seven support the main direction: keep the original text, derive the parsed values, never reject a record. They object to three parts:

- The write-back conflict rule can overwrite another mapper's change without warning.
- The storage layout does not match how OSM elements map to our types.
- One low/high grade range does not fit all the planned grade data.

All three now have an agreed or default answer under [Key Decisions](#key-decisions--staging-for-next-steps). The Analysis section below records the review as it was written, before those decisions.

**How to read external claims.** No reviewer had web access. **[U]** marks a claim about an external library, tool, service or data source that no reviewer could check. The taginfo counts, the OSM wiki definition of `climbing:length` and the OSM full-element rule come from the concept and were not rechecked.

## Analysis

### Objections, by severity

Where reviewers rated an objection differently, the highest rating is used and the split is stated.

| # | Objection | Severity | Raised by |
|---|---|---|---|
| 1 | Write-back can overwrite another mapper's change | Blocker (5 of 7; 2 said Major) | all seven |
| 2 | "Original tags on every record" does not match OSM elements | Blocker (design); others Major | design, structural, implementation-readiness, comprehension, inventive-catalyst, codebase-details |
| 3 | One low/high range does not fit British grades, spans or boulder grades | Blocker for British (design); others Major | all except codebase-details |
| 4 | Parsed values go stale | Major | all seven |
| 5 | No rule for record IDs | Major | design, structural, implementation-readiness |
| 6 | CI never runs the WASM build | Major | all seven |
| 7 | "Unknown" in filters is undefined | Major (1 said Nit) | all seven |
| 8 | No rule for routes graded in several systems | Major | design, structural, comprehension, implementation-readiness, inventive-catalyst |
| 9 | "Round-trips without loss" is undefined, and long paths are not handled | Major (1 said Nit) | all seven |
| 10 | Parsing has no accepted-forms list or target | Major | all seven, in part |
| 11 | The grade table has no rules for sources, licence or conflicts | Major | all seven |
| 12 | The write-back and edit rules are incomplete | Major | all seven, in part |
| 13 | A fresh clone will not build, and tool versions are not pinned | Major | all seven, in part |

#### 1. Write-back can overwrite another mapper's change

The rule fetches the current OSM element, changes the edited tags and sends it with its version number. It compares old values only after an HTTP 409. The version was just fetched, so it is current, and a 409 only happens if someone saves between our fetch and our send. A change made while the edit waited for review is never detected.

Example:

1. We hold version 5 of a route with length `20`. The user changes it to `25`.
2. During review, another mapper sets it to `30` (version 6).
3. We fetch version 6, write `25` and send version 6. OSM accepts it. The `30` is lost and nobody is asked.

Review before publishing is the author's decision and is not in question. It does make the gap longer, so this check matters more.

Proposed rule: after every fetch, including the first, compare each edited tag as original text.

| Current OSM value | Action |
|---|---|
| Equals the old value | Send the edit |
| Equals the new value | Mark as already published |
| Anything else | Stop and ask the user |

A 409 then means "fetch and compare again", with a retry limit. Other 409 causes, such as a closed changeset **[U]**, need their own handling. "Tag absent" must be a valid old or new value. A deleted element needs its own outcome.

Phase 0 needs no publishing code for this. It needs the element type, ID, version and original tags.

#### 2. "Original tags on every record" does not match OSM elements

One OSM element can produce a Route, its Pitches, a Photo reference and a TopoLine. One Route can also draw on several elements, such as `route_bottom` and `route_top`. Copying tags and version onto each record creates copies that can disagree.

Other gaps:

- OSM nodes, ways and relations have separate ID ranges. `source_id = 123` does not identify one element.
- A route can have more than one photo. A TopoLine must record which tag key it came from, or it cannot be written back. OsmAPP is believed to use numbered keys **[U]**.
- Photos come from Wikimedia Commons, not OSM. The OSM tag does not give the author or licence. The model needs a "details not fetched yet" state.
- Pitch and TopoLine have no provenance fields in [FEATURES.md §5](docs/FEATURES.md#5-core-data-model-sketch).
- [data-licensing.md](.claude/rules/data-licensing.md) requires a "has local edits" flag. Edits are stored separately, so a stored flag can contradict them.

Proposed change: store one source entry per OSM element (type, ID, version, tags, sync time). Records point to it. Use separate source cases for OSM, OpenBeta, Commons and user-created data. Compute "has local edits" from the stored edits.

#### 3. One low/high range does not fit all the planned grade data

- **British.** A trad grade such as `E1 5b` has two parts on separate scales. They are not a low and a high end.
- **Spans.** `dal_3a_al_6c` is Italian for "from 3a to 6c", and probably means the climbing covers that span. Under the overlap rule it matches "4a or easier", so a beginner is shown something with 6c climbing.
- **Boulder grades.** Font `6A` and French `6a` look alike but differ in difficulty. The system must come from the tag key, and route and boulder grades must not convert into each other.
- **Missing evidence.** There are no taginfo figures for British, Font or Hueco.
- **Possible missing system.** [FEATURES.md §6](docs/FEATURES.md#6-open-questions) names Czech sandstone as a possible launch region. It may use the Saxon scale **[U]**, which is not in the list.

Proposed change: keep the author's overlap rule for imprecise and converted grades. Treat spans as "unknown" in Phase 0. Display British grades as text without converting them until their shape is decided. Keep the original text for any unlisted system.

#### 4. Parsed values go stale

"Can be rebuilt" does not say when. The server and the phone can run different versions of `beta-core`. If the server learns to read `5.10d/11a` and a phone holds an older download, the same filter gives different results.

Reviewers agree that original tags are the only authority and that parsed values must not be settable on their own. They offer two ways to do it:

- **Compute on demand.** Nothing is stored, so nothing goes stale. Phase 0 has no database, so this is enough for now.
- **Store with a parser version.** Rebuild when the version differs. This fits later phases if search needs indexed columns.

#### 5. No rule for record IDs

Ticks and notes will point to routes in Phase 3. A mapper can replace a route node with a relation, and the old OSM ID disappears. If `Route.id` is the OSM ID, the user's ticks then point to nothing.

Two approaches were proposed: a Beta Bank ID separate from the OSM reference, or an ID derived from the OSM reference with a kept mapping. Design and structural prefer the first. In either case `beta-core` cannot generate random IDs itself; [rust-core.md](.claude/rules/rust-core.md) says the caller supplies randomness.

#### 6. CI never runs the WASM build

[rust-core.md](.claude/rules/rust-core.md) requires identical behaviour in both builds. The planned CI runs native tests and only compiles the WASM. The one runtime check is manual, so later failures go unnoticed.

Failures that native tests miss:

- An OSM ID stored as `usize` is 64-bit natively and 32-bit in WASM. Node IDs are believed to exceed 32 bits **[U]**.
- 64-bit integers and maps may reach TypeScript in a different form than the declared type **[U]**.
- The build may succeed while the `.wasm` file is missing at runtime **[U]**.
- A panic in WASM may leave the module unusable **[U]**.

Proposed change: run the parser and codec test data against WASM in Node. Add one check that loads the real package: an Angular test, or a desktop-browser test of the production build. Neither uses Android, so both fit the author's decision. Also run clippy for the WASM target, which covers the binding code.

#### 7. "Unknown" in filters is undefined

The concept does not say whether routes with unknown grades are shown or hidden when a filter is on. Hiding them without notice loses real routes, which is why strict validation was rejected. Showing them as matches is misleading.

Proposed change: a filter returns match, no match or unknown. Most reviewers suggest leaving unknowns out of the main list and showing a count, such as "12 routes with unknown grade", that the user can open. "No tag" should stay separate from "tag present but not readable".

#### 8. No rule for routes graded in several systems

A route can have `french=6a+` and `uiaa=7-`. The concept does not say which is displayed or filtered.

Proposed change:

- Keep one parsed grade per system.
- If the user's system is tagged, use that value. Otherwise convert from one source chosen by a fixed order.
- Filter on the same grade that is displayed.
- Always convert from the original. Converting a converted value widens the range each time.
- Mark converted grades, because `5.10b/c` can also be a value recorded in OSM.

#### 9. "Round-trips without loss" is undefined, and long paths are not handled

If `0.50` is read as a number and written back, it becomes `0.5`. The point is the same but the tag text differs, so an untouched line looks edited. Behaviour for malformed points, stray separators and empty strings is also not stated.

OSM limits tag values to 255 characters **[U]**. At about 12 characters per point, that is roughly 20 points. A finger-drawn line can exceed it.

Proposed change:

- An unedited path returns exactly the original text.
- An edited path keeps the text of the points that were not moved.
- A malformed path is kept as text and not drawn.
- The encoder returns a "too long" error and never cuts the value.

Zoom-out would accept equal points without equal text, because the original tag is kept anyway.

#### 10. Parsing has no accepted-forms list or target

A parser that returns "unknown" for everything meets the current scope. A wrong parse is worse than a failed one, because it looks correct: reading `80 ft` as 80 m gives a wrong length with no sign of error.

- List the accepted forms. Match the whole string or return "unknown".
- Decide the meaning of `5.10`, `5.10-`, `5.9+` and `6a;6b`.
- Decide how `20-25m`, `12,5` and `80ft` are handled. Length has no low/high pair today.
- `20m` must count as exact, not approximate.
- Add a rule for `climbing:bolts=yes`: "bolted, number unknown", never 0 or 1.
- Return a reason with each failure, so that a missing tag, a mapper's `?` and a parser gap can be told apart.
- Set a target share of real uses that must parse, after looking at the data.
- Test with random input that no parser panics.

#### 11. The grade table has no rules for sources, licence or conflicts

Reviewers accept an own table. Published tables disagree, so citing sources does not decide a cell.

- Name a primary source, or write a rule for disagreements.
- Check each source's licence. A citation is not permission to copy. Do not use the [banned sources](docs/FEATURES.md#22-closed-or-restricted-do-not-use-as-data-sources).
- Test that a harder grade never converts to an easier one.
- Compare existing tables first: the OSM wiki grading page, OsmAPP and OpenBeta's `sandbag` library. Their contents and licences are **[U]**.
- Check that the cited sources support 6a+ = 5.10b/c. No reviewer could confirm it.

#### 12. The write-back and edit rules are incomplete

None of this needs Phase 0 code. It should be recorded with the write-back rules.

- "Send back all other tags" is not enough. The full element includes coordinates, way nodes or relation members.
- Opening and saving a form without changes must not create an edit. An exact 25 m shows as 82 ft, and 82 ft converts back to 24.99 m.
- A grade edit needs a rule for which tag it changes. Writing a converted YDS grade into the French tag would break the "never write normalized values" rule.
- Set the rounding for lengths entered in feet.
- "Ask the user" happens after review, when the user may be offline. The Edit status list needs an "approved" and a "needs your decision" state.
- The photo tag and its path tag belong together. If the photo changed, the line may land on the wrong image.

#### 13. A fresh clone will not build, and tool versions are not pinned

- The app imports generated WASM files. Until they exist, build, lint and tests fail. One script should produce them, locally and in CI.
- The build commands in [rust-core.md](.claude/rules/rust-core.md) and the [build-wasm skill](.claude/skills/build-wasm/SKILL.md) differ: only the skill sets the output folder.
- [rust-core.md](.claude/rules/rust-core.md) puts the bindings behind a `wasm` feature, but neither command enables it. Unless it is on by default, the package may export nothing.
- `.gitignore` covers `pkg/` but not `app/src/wasm/beta-core`.
- Pin Rust, wasm-pack, Node, the JDK and the Android SDK. Commit the lockfiles.
- The [osm-query skill](.claude/skills/osm-query/SKILL.md) uses `out body`, which is believed to leave out version numbers **[U]**. Test data that needs versions would use `out meta` **[U]**.
- wasm-pack's maintenance status and its support for edition 2024 are **[U]**. Check both first. The fallback is `cargo build` with `wasm-bindgen-cli`.

#### Minor points

- The rounding step for approximate feet is not stated. "~80ft" fits both 5 and 10. `ca. 8m` gives 25 or 30.
- It is not stated whether `?` survives conversion.
- [FEATURES.md §7](docs/FEATURES.md#7-sources) links `zbycz/openclimbing`; [topo-path-format.md](.claude/rules/topo-path-format.md) links `zbycz/osmapp`. Confirm which one is current and cite a fixed commit.
- The repo is MIT. Saved OSM values need an ODbL attribution note. OsmAPP is believed to be GPL **[U]**: read it for the suffix letters, do not copy its code.
- Data-driven enums need an "unknown" case so that old apps can read newer data.
- Show original OSM text as plain text, never as HTML.
- The manual check should show a real conversion and the build's commit, so a stale WASM file is visible.

### Contradictions found

| Contradiction | Resolution |
|---|---|
| Sending a fresh version number hides changes made before the fetch | Compare the old value after every fetch |
| Never losing a route, but giving trusted filter results | Three filter outcomes, with a visible count of unknowns |
| Fast access to parsed values, but one source of truth | Compute from the original tags; any stored copy is a versioned cache |
| Points that can be edited as numbers, but text that must not change | Keep each point's original text next to its number |
| One grade type, but systems with different shapes | Separate route and boulder families; British handled on its own |
| Same provenance on every record, but different kinds of source | One source case per kind |
| No emulator in CI, but proof that WASM works | Run the same test data in Node or a desktop browser |
| "Has local edits" on every record, but edits stored separately | Compute the flag |

### Suggested patterns

- **Compare before writing.** The old value is a condition for the write.
- **One source entry per OSM element.** Records refer to it.
- **Pure functions over original text.** They return absent, parsed, or not readable with a reason.
- **One internal scale per grade family.** Each grade covers an interval. Conversion lists the grades that overlap, and filters compare intervals directly. Display and filter then follow the same rule.
- **One test file for both builds.** Each real value has a hand-written expected result, including expected "unknown".
- **Riskiest part first.** Get one trivial value from Rust to the Android screen before the domain work.

### Secondary trade-offs

- Comparing on every fetch produces more conflict questions for users.
- A separate source entry means one more lookup per record and a larger type in TypeScript.
- Computing parsed values costs some CPU. Storing them later needs a rebuild step.
- A three-way filter result adds a state to every filter screen.
- Treating spans as unknown leaves a few readable values unused.
- Placing grades on one scale is a judgement, so some users will disagree with it.
- WASM tests add CI time and a second test runner. Pinned versions need regular updates.

### Points where reviewers disagree

| Topic | Positions |
|---|---|
| TypeScript type generation | Five support it now, limited to the types that cross the boundary and with a test of the real values. Zoom-out and inventive-catalyst would wait until Phase 1, because only one value crosses in Phase 0 and wasm-bindgen already writes type declarations **[U]**. |
| Number of grade systems | Zoom-out would build French, YDS and UIAA first and the rest before [step 9](docs/designs/PLAN-OVERVIEW.md#phase-1-read-only-data-path). Others keep all six but limit British to display. |
| Pitch type | Zoom-out would defer it until real multi-pitch data is mapped. Others keep it and ask for a provenance rule. |
| Server and ingest crates | All who commented want minimal stubs. Zoom-out would also accept deferring them. |

### Ideal Final Result

Phase 0 stores only what the source said and where it came from. Lengths, grades, ranges, filter results and the "has local edits" flag are computed by pure functions in `beta-core`. One file of real values tests those functions in the native and WASM builds on every pull request. Publishing can be added later without a data migration, because the original values, element type, ID and version are already there.

### Reviewer status

| Reviewer | Status |
|---|---|
| `egm-design` | completed |
| `egm-codebase-details` | completed |
| `egm-zoom-out` | completed |
| `egm-comprehension` | completed |
| `egm-implementation-readiness` | completed |
| `egm-structural` | completed |
| `egm-inventive-catalyst` | completed |

## Goals vs. Non-Goals

Items marked *(proposed)* are reviewer recommendations the author has not been asked about.

### In-Scope Goals

- Cargo workspace (edition 2024) with three crates, and an Angular + Capacitor Android app that uses `beta-core` through WASM.
- GitHub Actions on every pull request and push to main: Rust format, clippy and native tests; WASM build; Angular lint, tests and production build; Android debug APK.
- One manual check: an Android emulator shows a value computed by `beta-core`.
- Types for Area, Route, Pitch, Photo and TopoLine, with provenance, original tags and OSM version.
- Length and grade parsing that never rejects a record.
- Grade conversion to ranges, and a filter that returns match, no match or unclear.
- A `wikimedia_commons:path` codec that round-trips without loss and keeps unknown suffixes.
- OSM element type in every OSM reference, and our own record IDs.
- The same test data run against the WASM build.
- *(proposed)* A parsed form for bolts.

### Out-of-Scope Non-Goals

- User-facing features and screens.
- Android tests in CI.
- Publishing to OSM or Commons. Phase 0 only keeps the data that publishing will need.
- Deciding who reviews edits ([open question 3](docs/FEATURES.md#6-open-questions)).
- Tick, BetaNote and Edit types.
- *(proposed)* Database schema, ingest and API endpoints beyond a stub.
- *(proposed)* Conversion between route and boulder grades.
- *(proposed)* Simplifying long topo lines. The encoder only reports that a path is too long.

## Alternatives Weighed

Only the first four were rejected before this review. The rest are reviewer recommendations, not decisions.

| Alternative | Status | Technical reason |
|---|---|---|
| Reject records that fail strict validation | Rejected in the concept | Drops real routes: 54% of length values and 3 to 8% of grade values are not plain. |
| Store only parsed values | Rejected in the concept | Loses the original text needed for display, re-parsing and comparing old values before write-back. |
| Send edits straight to OSM | Rejected by author | The author chose review first. Without it, a wrong edit reaches a shared public database unchecked. |
| Emulator tests in CI | Rejected by author | They are slow, and Phase 0 has no screens to test. |
| Compare old values only after a 409 | Reviewers recommend against | The freshly fetched version is current, so earlier changes do not cause a 409. |
| Copy tags and version onto each record | Reviewers recommend against | One element feeds several records, so the copies can disagree. |
| Store parsed values without a parser version | Reviewers recommend against | Server and phone can run different parsers, and nothing shows which values are old. |
| Use the OSM ID as the record ID | Design and structural recommend against | The ID disappears when a mapper replaces the element, which breaks ticks and notes. |
| Hand-write the TypeScript types | Reviewers recommend against | Copies drift from the Rust types without a build error. |
| Separate conversion table for each pair of systems | Inventive-catalyst recommends against | Tables can contradict each other, and chained conversion widens ranges. |
| Reuse an existing grade table | Open | Could save research. Contents, range support and licences are **[U]**. |
| Include Tick and BetaNote in Phase 0, as planned now | Reviewers recommend against | Nothing in Phase 0 uses them, and no stored data depends on them yet. |

## Key Decisions & Staging for Next Steps

### Decided by the author

- All builds and tests must pass on GitHub Actions.
- No Android tests.
- Display rules: "ca. 25m" shows as "~25m" or "~80ft"; an exact 25m shows as "82ft"; "6a+/b?" keeps its "?".
- A grade with no exact equivalent converts to a range. A route matches a filter when any part of its range is inside it.
- Edits are reviewed in Beta Bank before going to OSM.
- Routes with a missing grade, an unreadable grade or a wide span (such as `dal_3a_al_6c`) are left out of the main filter results. The app shows a count, such as "12 routes with unclear grades", that opens the list. Narrow ranges such as 5.10b/c still follow the overlap rule. This settles objection 7, and the span part of objection 3.
- The app launches in North America first, where YDS is the main route grade system. It stays usable in other regions.
- OpenBeta ingest moves from Phase 6 to Phase 1.
- British grades can wait. Phase 0 shows them as original text, without conversion.

| Topic | Decision |
|---|---|
| Types in Phase 0 | Area, Route, Pitch, Photo, TopoLine and the source entry. Tick, BetaNote and Edit wait for the phases that use them. |
| Source entry | Works for both OSM and OpenBeta. A route can point to more than one, so the rule for matching duplicates can wait until Phase 1. |
| OpenBeta fields | Keep the original record. Its API schema has separate grade fields (including YDS, V-scale, French, Font and UIAA) and a safety rating, which climbers need to see. |
| Parsed values | Compute on demand. Store them only if search later needs it. |
| TypeScript types | Generate from Rust, only for types that cross into the app. |
| Grade table | Write our own after comparing existing tables and checking their licences. Order of work: YDS and Hueco (V-scale), then French, Font and UIAA. |
| Several grades, none in the user's system (question 4) | Convert from the first one present. Routes: YDS, French, UIAA. Boulders: Hueco, Font. |
| Lossless paths (question 6) | An unedited path returns exactly the original text. |
| YDS forms (question 7) | `5.10` covers 5.10a to 5.10d, `5.10-` covers a to b, `5.10+` covers c to d. `5.9+` is shown as written and filtered as 5.9. |
| Length ranges (question 7) | Supported: `20-25m` is kept as a low and a high value. |
| Approximate feet (question 8) | Round to the nearest 5. |
| Test data | Real values saved in the repo with expected results and attribution. CI never calls outside data services. |

### Adopted by default

These were put to the author on 2026-12-13 as "adopted unless you object". The author did not object, but did not confirm them one by one.

- A wide span is a written from-to value whose ends are more than one grade apart in its own system. `6b+/6c` is narrow; `6a-8b` is wide.
- Compare each edited tag's old value after every fetch from OSM, before sending (objection 1).
- Store one source entry per OSM element. Records point to it (objection 2).
- Give routes our own IDs, separate from the OSM reference (objection 5).
- Run the parser and codec test data against the WASM build in Node, in CI (objection 6).

### Left for the formal design

The author has not been asked about these reviewer recommendations:

- When publishing, send the full OSM element, not only its tags. Never write normalized values, unless the user edits that value (objection 12).
- Read `climbing:bolts=yes` as "bolted, number unknown" (objection 10).
- Never convert between route and boulder grades (objection 3).
- Return a "too long" error when a topo path does not fit in an OSM tag (objection 9).
- Set a target share of real values that must parse (objection 10).
- Pin tool versions and make a fresh clone build with one script (objection 13).

### Data coverage in North America

Checked on 2026-12-13 through the taginfo API (worldwide and Geofabrik's North America extract) and the OpenBeta API. The two taginfo sites use different snapshots, so their counts do not match exactly.

| Data | North America | Worldwide |
|---|---|---|
| OSM `climbing=route` plus `climbing=route_bottom` | 8,007 | 59,514 |
| OSM `climbing:grade:yds_class` | 7,122 | 7,023 |
| OSM `climbing:grade:hueco` | 127 | 1,257 |
| OSM `wikimedia_commons:path` (topo lines) | 16 | 6,977 |
| OpenBeta climbs, USA | 206,266 | |
| OpenBeta climbs, Canada | 1,839 | |

- With OSM alone, a North American MVP would have about 8,000 routes and almost no topo lines to view.
- OpenBeta ingest therefore moved from Phase 6 to Phase 1 (step 6 of the plan).
- The Phase 0 source entry must support OpenBeta records from the start, not only OSM elements.

### Suggested order of work

1. **Decide.** Done on 2026-12-13, except for the items left for the formal design.
2. **Update the docs.** Done on 2026-12-13 in [PLAN-OVERVIEW.md](docs/designs/PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features) and [FEATURES.md §5](docs/FEATURES.md#5-core-data-model-sketch).
3. **Build the thin path.** Workspace, pinned tools, CI, and one trivial `beta-core` value shown in the production web build and on the emulator. This also settles most of the tooling claims marked **[U]**.
4. **Check external facts.** OsmAPP suffix letters, path grammar, long paths and numbered keys; the OSM tag length limit; OSM keys and taginfo counts for British, Font and Hueco.
5. **Add the types.** Source entry, record IDs, provenance and domain types.
6. **Add parsing and grades.** Saved test values first, then parsers, then the grade table, conversion and filter matching.
7. **Add the codec.** It can run in parallel with step 6.
8. **Repeat the manual emulator check** at the end of Phase 0.
