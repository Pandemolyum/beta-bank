# Goldfish Annotated Review Report

**Status: resolved** (2026-12-14). All `PROPOSE FIX` items were accepted and applied. `CONTEST` and `DECLINE` items were not changed.

**Target:** `docs/designs/phase-0b-data-types-grades-topo.md` (`471..745`, plus the lines of the design that must change with them)
**Date:** 2026-12-14
**Input:** `implementation_readiness_report.md` (P) and `intermediate_zoom_out_report.md` (Stage 8). The earlier report for the feature section is in `goldfish_review_report_stage7.md`.

| Suggestion | Blocker | Major | Nit | Meaning |
|---|---|---|---|---|
| PROPOSE FIX | 2 | 15 | 4 | Applied with "auto accept" |
| CONTEST | 0 | 1 | 0 | No change proposed, with evidence |
| DECLINE | 0 | 0 | 1 | Recorded, not fixed |

Related findings are grouped, so one item can cover several. All edits were tested on a copy: each text to replace occurs exactly once, and no two edits overlap. Line numbers refer to the document before any edit.

## Prioritized Findings & AI Suggestions

### S1. Types, parsers and converters have no Rust interface - Severity: Blocker

*   **Findings:** P1, P3, P17, Stage 8 N6
*   **Affected Scope:** line 204 (Fields); line 626 (From OSM); line 491 (Parsers); line 558 (Documentation and project instructions); line 604 (Record methods); line 602 (Record methods); line 608 (Record methods); line 188 (Records and sources)
*   **Discrepancy Description:** The plan names no functions, input types or result types. Tests in their own folder need public modules, and CUJ 5 needs a way to create a user's record.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The new block follows the fields of the design. It limits the methods that collect values to the six that the journeys and "What climbers need to know" use. Pitch values are read only through `pitches`, so they cannot be taken for values of the whole route. No source gives one record two lengths, so `lengths` becomes `length?`.
*   ***Proposed Edit:***

    Line 204, replace:

    ````text
                 lengths: Length[]
                 bolts?
    ````

    with:

    ````text
                 length?: Length
                 bolts?
    ````

    Line 626, replace:

    ````text
    | `climbing:length` | `lengths` |
    ````

    with:

    ````text
    | `climbing:length` | `length` |
    ````

    Line 491, replace:

    ````text
    | 3 | `crates/beta-core/src/lib.rs` | Modify | Declares the modules. Outside of tests, denies clippy's `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` and `string_slice`, so that input cannot easily cause a crash. |
    ````

    with:

    ````text
    | 3 | `crates/beta-core/src/lib.rs` | Modify | Declares the modules with `pub mod`, because the tests in `crates/beta-core/tests/` see only public items. Step 4 adds the modules of files 16 to 21. Outside of tests, denies clippy's `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` and `string_slice`, which are common causes of a panic. The random texts in file 9 look for others. |
    ````

    Line 558, replace:

    ````text
    ### Component details
    ````

    with:

    ````text
    ### Component details

    #### Rust interface

    These are the public items. Fields of the record types are public and have the names from [Fields](#fields).

    ```rust
    // grade.rs
    pub enum System { Yds, Hueco, French, Font, Uiaa, Other(String) }
    impl System {
        pub fn from_name(name: &str) -> System; // any unknown name gives Other
    }
    impl Grade {
        pub fn read(system: System, text: &str) -> Grade;
        pub fn system(&self) -> &System;
        pub fn text(&self) -> &str;
        pub fn uncertain(&self) -> bool;
        pub fn rows(&self) -> Option<(usize, usize)>; // None if unreadable
        pub fn convert(&self, target: &System) -> Option<(String, String)>;
    }

    // length.rs
    pub enum Covers { WholeRoute, NotStated }
    pub struct Length { pub text: String, pub metres: Option<f64>, pub unit_stated: bool, pub covers: Covers }
    impl Length {
        pub fn read(text: &str, covers: Covers) -> Length;
    }

    // topo.rs
    impl TopoPath {
        pub fn parse(text: &str) -> Option<TopoPath>;
        pub fn points(&self) -> &[Point];
        pub fn move_point(&mut self, index: usize, x: f64, y: f64) -> bool;
        pub fn encode(&self) -> String;
    }

    // source.rs
    pub struct SourceInfo {
        pub source: Source,
        pub version: Option<String>, // OSM: the object's version. Commons: the upload time.
        pub license: String,
        pub synced_at: String,       // UTC, such as 2026-12-14T09:30:00Z, given by the caller
        pub original: BTreeMap<String, String>,
    }

    // route.rs
    impl RouteRecord {
        pub fn new(info: SourceInfo) -> RouteRecord; // all other fields empty
        pub fn longest_pitch(&self) -> Option<f64>;
    }
    impl Route {
        pub fn new(id: String) -> Route;
        pub fn records(&self) -> &[RouteRecord];
        pub fn set_record(&mut self, record: RouteRecord);
        pub fn remove_record(&mut self, source: &Source) -> Option<RouteRecord>;
        pub fn names(&self) -> Vec<(&Source, &Names)>; // the same form for the other five
        pub fn has_local_edits(&self) -> bool;
    }

    // osm.rs
    pub struct OsmObject {
        pub kind: OsmKind, pub id: u64, pub version: u32,
        pub latitude: f64, pub longitude: f64,
        pub tags: BTreeMap<String, String>,
        pub parents: Vec<Source>,
        pub members: Vec<OsmObject>, // for a relation, in its order
    }
    pub enum OsmRecord { Route(RouteRecord), Area(AreaRecord) }
    pub fn read(object: &OsmObject, synced_at: &str) -> Option<OsmRecord>;

    // openbeta.rs
    pub struct OpenBetaObject {
        pub uuid: String, pub parent: Option<String>,
        pub latitude: Option<f64>, pub longitude: Option<f64>,
        pub fields: BTreeMap<String, String>,
    }
    pub fn read_climb(object: &OpenBetaObject, synced_at: &str) -> RouteRecord;
    pub fn read_area(object: &OpenBetaObject, synced_at: &str) -> AreaRecord;

    // photo.rs
    pub struct CommonsFile {
        pub title: String, pub timestamp: String, pub width: u32, pub height: u32,
        pub metadata: BTreeMap<String, String>,
    }
    pub enum PhotoError { MissingAuthor, MissingLicense }
    pub fn read(file: &CommonsFile, synced_at: &str) -> Result<Photo, PhotoError>;
    pub fn file_name(value: &str) -> Option<String>;
    ```

    `AreaRecord` and `Area` follow the same pattern. A user's record is made with `RouteRecord::new`, and the caller then sets the fields that the user gave. Its `synced_at` is the time when the user gave the value, and its `original` is empty.
    ````

    Line 604, replace:

    ````text
    | `names()`, `grades()`, `lengths()`, `bolts()`, `anchors()`, `places()` and so on | All values with their source, in the order in which the records were added |
    ````

    with:

    ````text
    | `names()`, `grades()`, `lengths()`, `bolts()`, `anchors()`, `places()` | All values with their source, in the order in which the records were added. `grades()` and `lengths()` give only values of the whole route. Pitches and all other fields are read through `records()`. |
    ````

    Line 602, replace:

    ````text
    | Replaces the record with the same source, or adds it |
    ````

    with:

    ````text
    | Replaces the record with the same source and keeps its position, or adds it at the end |
    ````

    Line 608, replace:

    ````text
    `Area` has the same first three methods, `names()`, `places()` and `has_local_edits()`.
    ````

    with:

    ````text
    `Area` has `new`, `records()`, `set_record`, `remove_record`, `names()`, `places()` and `has_local_edits()`, with the same behavior.
    ````

    Line 188, replace:

    ````text
    *   **Reading:** a route has one method per field, such as `names()`, `grades()` and `lengths()`. Each returns
    ````

    with:

    ````text
    *   **Reading:** a route has methods for the fields that climbers need most, such as `names()`, `grades()` and `lengths()`. Each returns
    ````

### S2. There is no rule for reading a Commons photo - Severity: Blocker

*   **Findings:** P2, P15, P40, Stage 8 N11
*   **Affected Scope:** line 222 (Fields); line 663 (From OpenBeta); line 631 (From OSM); line 535 (Records)
*   **Discrepancy Description:** The plan does not name the API fields, the meaning of "missing", the error, or the query. Photo names are not brought into one form, so a line may not find its photo.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** I read the two photos of node 11570532444 from the Commons API on 2026-12-14 to confirm the fields. The API itself treats `_` as a space. A photo's version is its upload time, so a separate `uploaded_at` is not needed.
*   ***Proposed Edit:***

    Line 222, replace:

    ````text
    Photo        info: SourceInfo, author, width, height, uploaded_at?
    ````

    with:

    ````text
    Photo        info: SourceInfo, author, width, height
    ````

    Line 663, replace:

    ````text
    #### Expected results
    ````

    with:

    ````text
    #### From Commons

    Input: the answer of the Commons API for one file:

    ```text
    https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2
      &prop=imageinfo&iiprop=timestamp|size|extmetadata&titles=File:<name>
    ```

    | API field | Field |
    |---|---|
    | `title` | The source, `commons/<file name>` |
    | `imageinfo.timestamp` | `info.version` |
    | `imageinfo.width`, `height` | `width`, `height` |
    | `extmetadata.Artist` | `author`, unchanged, because it can be HTML |
    | `extmetadata.LicenseShortName`, such as `CC0` or `CC BY-SA 4.0` | `info.license` |
    | All of `extmetadata` | `info.original` |

    *   **Missing:** an author or a license is missing if the field is absent, or contains only spaces. The result is then `MissingAuthor` or `MissingLicense`.
    *   **File names:** `file_name` removes `File:` from the start, replaces each `_` with a space, and removes spaces at both ends. It returns nothing if the text does not start with `File:`. Photos and topo lines both use it, so that a line finds its photo.

    #### Expected results
    ````

    Line 631, replace:

    ````text
    with the photo from the same tag without `:path` |
    ````

    with:

    ````text
    with the photo from the same tag without `:path`, read with `file_name` from [From Commons](#from-commons) |
    ````

    Line 535, replace:

    ````text
    `Photo`. Creating one from Commons data fails if the author or the license is missing, because showing such a photo would break its license.
    ````

    with:

    ````text
    `Photo`, see [From Commons](#from-commons). Creating one fails if the author or the license is missing, because without them we cannot give the attribution that most licenses require, or know whether we may show the photo.
    ````

### S3. `movePoint` in TypeScript brings rules for an editor that does not exist - Severity: Major

*   **Findings:** Stage 8 M2 (Z4), P9
*   **Affected Scope:** line 310 (The boundary to TypeScript); line 313 (The boundary to TypeScript); line 314 (The boundary to TypeScript); line 315 (The boundary to TypeScript); line 397 (Risks & Mitigations); line 398 (Risks & Mitigations); line 551 (Documentation and project instructions); line 504 (Boundary)
*   **Discrepancy Description:** This one method is the reason for the exception to the `free()` rule, the recovery steps after a panic and a permanent project rule. The result of `marker(i)` is not defined.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** This replaces my earlier contest (R28). Moving a point is still built and tested in Rust, so CUJ 3 does not change. Without the method, no object outlives a call.
*   ***Proposed Edit:***

    Line 310, replace:

    ````text
    `dottedAfter(i)`, `movePoint(i, x, y)`, `encode()` |
    ````

    with:

    ````text
    `dottedAfter(i)`, `encode()` |
    ````

    Line 313, replace:

    ````text
    An invalid point number returns `undefined` or `false`.
    ````

    with:

    ````text
    An invalid point number returns `undefined`.
    *   **`marker(i)`** returns the text of the marker as written, such as `B` or `whatever🙂`, and an empty text for a point without a marker.
    *   **Moving a point** is only in Rust for now. Step 20, the editor, decides how TypeScript calls it.
    ````

    Line 314, replace:

    ````text
    The exported methods only borrow their object, so it can still be read and encoded after a point was moved.
    ````

    with:

    ````text
    The exported methods only borrow their object, so it can be used several times.
    ````

    Line 315, replace:

    ````text
    it copies grades and lengths into plain read-only objects and frees the originals. A topo line that is being edited is the exception, and its editor frees it.
    ````

    with:

    ````text
    it copies each result into a plain read-only object and frees the original at once.
    ````

    Line 397, replace:

    ````text
    The project instructions allow only the `BetaCore` service and the topo editor to hold such objects.
    ````

    with:

    ````text
    The project instructions allow only the `BetaCore` service to hold such objects.
    ````

    Line 398, replace:

    ````text
    | TypeScript receives a `RuntimeError` | Nothing uses the classes in this phase. Before step 8 does, `BetaCore` must discard all objects, load the package again and create the objects again from their last text. |
    ````

    with:

    ````text
    | TypeScript receives a `RuntimeError` | No object outlives a call, so there is nothing to recover. [Phase 0a](phase-0a-skeleton-wasm-ci.md) found that simple functions still work after a panic. The first design that keeps an object must decide how to recover. |
    ````

    Line 551, replace:

    ````text
    It copies grades and lengths into plain read-only objects and calls `free()`. A topo line that is being edited is the exception, and its editor calls `free()`. Also adds:
    ````

    with:

    ````text
    It copies each result into a plain read-only object and calls `free()` at once. Also adds:
    ````

    Line 504, replace:

    ````text
    Also checks that invalid point numbers and unknown systems return `undefined` or `false`, and that an object can still be used after `encode()`. Frees each object.
    ````

    with:

    ````text
    It skips the entries that move a point. Also checks that invalid point numbers and unknown systems return `undefined`, and that an object can still be used after `encode()`. Frees each object. Loads the package in the same way as `smoke.test.mjs`.
    ````

### S4. `photo_version` and the identity of a line do not fit lines drawn in the app - Severity: Major

*   **Findings:** Stage 8 M3, P10, P35
*   **Affected Scope:** line 288 (Topo lines); line 297 (Topo lines); line 298 (Topo lines); line 383 (Changes to the current sketch); line 400 (Risks & Mitigations); line 552 (Documentation and project instructions); line 76 (Goals); line 533 (Records); line 594 (Topo line rules); line 494 (Parsers)
*   **Discrepancy Description:** A photo just taken with the phone has no upload time, and a drawn line has no OSM tag. No file contains the record type `TopoLine`.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** My fix R8 added the wrong claim. The photo keeps its version, and the steps that create photos and lines decide how to tie them together.
*   ***Proposed Edit:***

    Line 288, replace:

    ````text
    (for example wikimedia_commons:2:path), photo?, photo_version?, text,
               points[] or unreadable
    ````

    with:

    ````text
    (for example wikimedia_commons:2:path), photo?, text,
               points[] or unreadable
    ````

    Line 297, replace:

    ````text
    The source and the tag together identify a line.
    ````

    with:

    ````text
    The source and the tag together identify an imported line. Step 20 decides what identifies a line drawn in the app, which has no tag.
    ````

    Line 298, replace:

    ````text
    *   **Photo version:** `photo_version` is the upload time of the photo that the line was drawn on. A line drawn in the app has one. An imported line does not, because the tag does not say which version the mapper used.
    ````

    with:

    ````text
    *   **Photo version:** a photo keeps its upload time as its version. An imported line cannot say which version it was drawn on, because the tag does not contain it. Steps 19 and 20 decide how a line drawn in the app is tied to its photo, which may not be published yet.
    ````

    Line 383, replace:

    ````text
    | Becomes `Photo.uploaded_at`, and `photo_version` on each line |
    ````

    with:

    ````text
    | Becomes the `version` in `SourceInfo` |
    ````

    Line 400, replace:

    ````text
    | For lines drawn in the app, `photo_version` differs from `uploaded_at` | Not detected for imported lines.
    ````

    with:

    ````text
    | Not detected | The import can notice that a photo has a new version, but not which version a line was drawn on.
    ````

    Line 552, replace:

    ````text
    Replaces `Photo.revision_id` with `Photo.uploaded_at` and `photo_version`.
    ````

    with:

    ````text
    Replaces `Photo.revision_id` with the photo's `version`, and says that steps 19 and 20 decide how a drawn line is tied to it. Removes "empty paths" from the round-trip tests, because an empty text is unreadable. Says that imported coordinates are kept even if they are slightly outside 0 to 1.
    ````

    Line 76, replace:

    ````text
    A value from a user fits the same types as imported data, even if it is the only value that the user gives.
    ````

    with:

    ````text
    A value from a user fits the same types as imported data, even if it is the only value that the user gives. Drawn topo lines are the exception, and step 20 adds what they need.
    ````

    Line 533, replace:

    ````text
    `Style`, `Place` and `ParentLink`, see [Record methods](#record-methods). |
    ````

    with:

    ````text
    `Style`, `Place`, `ParentLink` and the record type `TopoLine`, see [Record methods](#record-methods). This `TopoLine` is not the exported class with the same name in file 10. |
    ````

    Line 594, replace:

    ````text
    `TopoLine` in a record adds the tag and the photo to it.
    ````

    with:

    ````text
    `TopoLine` in a record has the tag, the photo's name, the text, and the `TopoPath` if the text can be read.
    ````

    Line 494, replace:

    ````text
    Create | `TopoPath`, `Point`, `Marker` and `Coordinate`, see [Topo line rules](#topo-line-rules). |
    ````

    with:

    ````text
    Create | `TopoPath`, `Point`, `Marker` and `Coordinate`, see [Topo line rules](#topo-line-rules). A comment cites the OsmAPP file with the marker letters. |
    ````

### S5. The OpenBeta rules are incomplete and skip three fields - Severity: Major

*   **Findings:** Stage 8 M1 (Z1), P11
*   **Affected Scope:** line 639 (From OpenBeta); line 641 (From OpenBeta); line 646 (From OpenBeta); line 652 (From OpenBeta); line 656 (From OpenBeta); line 661 (From OpenBeta); line 660 (From OpenBeta)
*   **Discrepancy Description:** The order is described twice, the API's style names are missing, and nothing says who makes the nested answer flat. Three fields are not read, so a real value would look like "nothing recorded".
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** You accepted keeping the adapter in this phase (R13). These edits complete it, using the API's own description and six real climbs. **The alternative** is still to move files 21 and 22 (OpenBeta part) to step 6.
*   ***Proposed Edit:***

    Line 639, replace:

    ````text
    Input: the UUID, position, parent UUID, order, a map of text fields with the names from the API, and the time of the import.
    ````

    with:

    ````text
    Input: the UUID, the parent UUID, the position, a map of text fields, and the time of the import. The map uses the names from the API. Names inside an object are joined with a dot, such as `grades.yds`. The caller makes the map from the API's answer, and in this phase the test does.
    ````

    Line 641, replace:

    ````text
    True and false arrive as the texts `true` and `false`.
    ````

    with:

    ````text
    True and false arrive as the texts `true` and `false`. Fields that are `null` are left out.
    ````

    Line 646, replace:

    ````text
    | `grades` | `grades`, by the rule below |
    | `type` | `styles` |
    ````

    with:

    ````text
    | `grades.yds`, `vscale`, `french`, `font`, `uiaa` | `grades`, by the rule below. Other systems stay in `original`. |
    | `type.trad`, `sport`, `alpine`, `snow`, `ice`, `mixed`, `aid` | The style with the same name |
    | `type.bouldering`, `tr`, `deepwatersolo` | `boulder`, `top rope`, `deep water` |
    | `metadata.leaf`, `metadata.isBoulder` | The area kind, by the rule below |
    ````

    Line 652, replace:

    ````text
    | `length`, `boltsCount`, `pitches` | Not read in this phase. They stay in `original`. |

    These names are an assumption. Step 6 still has to choose between the API and the export, see [Open Questions](#open-questions). If it chooses the export, this table changes, and the rules below stay.
    ````

    with:

    ````text
    | `length` | `length`, by the [Length rules](#length-rules). `covers` is "not stated". |
    | `boltsCount` | `bolts` |
    | `pitches` | Not read, because it was empty for every climb that we looked at. It stays in `original`. |

    This assumes that step 6 imports from the API, which is still an [open question](#open-questions). If it chooses the export, the names in this table and in the rules below must be checked again, and there is no order along the wall.
    ````

    Line 656, replace:

    ````text
    a first ascent of `unknown` in any case.
    ````

    with:

    ````text
    a first ascent of `unknown`, in upper or lower case.
    ````

    Line 661, replace:

    ````text
    *   **Area kind:** boulder if `isBoulder` is true, crag if `leaf` is true, otherwise area.
    ````

    with:

    ````text
    *   **Area kind:** boulder if `metadata.isBoulder` is true, crag if `metadata.leaf` is true, otherwise area.
    ````

    Line 660, replace:

    ````text
    *   **Styles:** each `type` that is true.
    ````

    with:

    ````text
    *   **Styles:** each `type` field that is true.
    ````

### S6. The grade rules leave cases open - Severity: Major

*   **Findings:** P4, P5, P6, P24, P42, P43, P46
*   **Affected Scope:** line 564 (Grade rules); line 569 (Grade rules); line 573 (Grade rules); line 574 (Grade rules); line 577 (Grade rules); line 665 (Expected results); line 678 (Expected results); line 681 (Expected results)
*   **Discrepancy Description:** `V1/2` could mean V1 to V2 or V1 to V12. It is unclear whether `6a+` counts as a grade of its own, which columns are used, and which systems rules 2 and 3 apply to.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** I tested these exact rules with a small script on the two tables at the pinned commit. Every expected result in the plan stays the same, and the new ones below come from that script. No cell is empty. The only group of letter grades with an odd number is 5.16, which has one.
*   ***Proposed Edit:***

    Line 564, replace:

    ````text
    `other` with a name. `other` is always unreadable.

    The rules are applied in this order:
    ````

    with:

    ````text
    `other` with a name. An `other` grade keeps its text and has no rows. The tests count it as unreadable.

    | System | File | Column |
    |---|---|---|
    | `yds`, `french`, `uiaa` | `routes.csv` | `yds`, `french`, `uiaa` |
    | `hueco` | `boulder.csv` | `v` |
    | `font` | `boulder.csv` | `font`, written in lower case there |

    No cell in these columns is empty, and a unit test checks this. The other columns, such as `saxon`, are not used.

    Upper and lower case are the same in every rule. The rules are applied in this order:
    ````

    Line 569, replace:

    ````text
    2.  Unreadable if YDS does not start with `5.`. Upper and lower case are the same in every system.
    3.  `V-easy`: from
    ````

    with:

    ````text
    2.  In `yds`, a text that does not start with `5.` is unreadable.
    3.  In `hueco`, `V-easy`: from
    ````

    Line 573, replace:

    ````text
    all letter grades with that number, or the upper or lower half of them, counted in grades and not in rows.
    ````

    with:

    ````text
    all letter grades with that number, or the upper or lower half of them. Each different entry counts as one grade, including entries with `+`: French `6` has six, from `6a` to `6c+`. For an odd number of grades, both halves include the middle one.
    ````

    Line 574, replace:

    ````text
    7.  Two grades joined by `/`, or by `-` followed by a digit or `V`: from the first row of the first grade to the last row of the second. The second may leave out what it shares with the first: `5.10b/c`, `5.10d/11a`, `V2-3`, `7a+/b`. Unreadable if the second grade is easier.
    ````

    with:

    ````text
    7.  Two grades joined by `/`, or by `-` followed by a digit or `V`, with or without spaces around it: from the first row of the first grade to the last row of the second. Each part is read with rules 2 to 6. The second part may leave out the start that it shares with the first, as in `5.10b/c`, `5.10d/11a`, `V2-3` and `7a+/b`:
        *   Try the second part as it is written. Then try it with the first character of the first part in front, then the first two, and so on.
        *   Use the first result that can be read and is not easier than the first grade. A grade is easier if its first or last row comes before the first or last row of the other.
        *   If there is none, the text is unreadable.
    ````

    Line 577, replace:

    ````text
    It returns nothing if the grade is unreadable, or if one system
    ````

    with:

    ````text
    It returns nothing if the grade is unreadable, if the target is `other`, or if one system
    ````

    Line 665, replace:

    ````text
    The author checks these before step 1 is merged. File 7 contains at least:

    | System |
    ````

    with:

    ````text
    The author checks these before step 1 is merged. File 7 contains at least the entries below. A system name in front of a result means a conversion to that system.

    | System |
    ````

    Line 678, replace:

    ````text
    | V | `V2-3`, `V3/V4`, `V7/8` | V2 to V3, V3 to V4, V7 to V8 |
    | V | `V-easy` | V VB- to VB+ |
    ````

    with:

    ````text
    | V | `V2-3`, `V2 - 3`, `V3/V4`, `V7/8` | V2 to V3, V2 to V3, V3 to V4, V7 to V8 |
    | V | `V1/2`, `V1-2` | V1 to V2, not V1 to V12 |
    | V | `V-easy` | VB- to VB+ |
    | YDS | `5.10/11` | 5.10a to 5.11d |
    | French | `6`, `6-`, `6+` | 6a to 6c+, 6a to 6b, 6b+ to 6c+ |
    ````

    Line 681, replace:

    ````text
    | Font | `5`, `5+` | V V1 to V3, V V2 to V3 |
    | Font | `6A/6B` | V V3 to V4 |
    ````

    with:

    ````text
    | Font | `5`, `5+` | V scale V1 to V3, V scale V2 to V3 |
    | Font | `6A/6B` | V scale V3 to V4 |
    ````

### S7. "A number" and the rule for `covers` are not exact - Severity: Major

*   **Findings:** P8, P14, P28, Stage 8 N5
*   **Affected Scope:** line 581 (Length rules); line 697 (Expected results); line 635 (From OSM); line 283 (Reading lengths); line 658 (From OpenBeta); line 221 (Fields)
*   **Discrepancy Description:** Rust's number parser accepts `inf` and `NaN`, so a rope length could be infinite. "From OSM" does not mention `covers` or `place`.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The exact form excludes every special case of Rust's parser. The OSM section now contains both safety rules.
*   ***Proposed Edit:***

    Line 581, replace:

    ````text
    A length is a number, optional spaces, and an optional `m`, `ft` or `'`. One foot is 0.3048 m. A length of 0 is unreadable, and so is any other text. `covers` is given by the caller, because the text does not contain it.
    ````

    with:

    ````text
    ```text
    length = digits ["." digits] {" "} [unit]
    unit   = "m" | "ft" | "'"
    ```

    Spaces at both ends are removed first. Digits are only `0` to `9`, and units are in lower case. One foot is 0.3048 m. A length of 0, and any text that does not have this form, is unreadable. `covers` is given by the caller, because the text does not contain it.
    ````

    Line 697, replace:

    ````text
    | `0`, `-1`, `10 m 1 exp`, empty text | Unreadable |
    ````

    with:

    ````text
    | `0`, `0.0`, `-1`, `+5`, `.5`, `1e3`, `inf`, `NaN`, `24,3`, `20M`, `10 m 1 exp`, empty text | Unreadable |
    ````

    Line 635, replace:

    ````text
    **Pitches:** each member of the relation that is a way
    ````

    with:

    ````text
    **Place:** `what` is "start" for a point with `climbing=route` or `route_bottom`, "top" for `route_top`, and "centre" for every way, relation and area.

    **Length:** `covers` is "whole route" in two cases. Every other case gives "not stated", including the length of a single pitch:

    *   `climbing:pitches` is 1, and no pitches are mapped separately.
    *   Pitches are mapped separately, every one has a readable length, and their sum differs from the route's length by less than 1 m.

    **Counts:** digits only. `climbing:pitches` of `0`, `yes` or `no`, and texts such as `5-6`, are unreadable.

    **Pitches:** each member of the relation that is a way
    ````

    Line 283, replace:

    ````text
    and these add up to the route's length, to the nearest metre. Otherwise
    ````

    with:

    ````text
    and their sum differs from the route's length by less than 1 m. Otherwise
    ````

    Line 658, replace:

    ````text
    *   **Place:** the position of the area, not of the climb.
    ````

    with:

    ````text
    *   **Place:** for a climb, `what` is "its area", because OpenBeta gives a climb the position of its area. For an area, it is "centre".
    ````

    Line 221, replace:

    ````text
    Place        latitude, longitude, what (start | top | centre | its area)
    ````

    with:

    ````text
    Place        latitude, longitude, what (start | top | centre | its area, for a climb)
    ````

### S8. The anchor rules are incomplete - Severity: Major

*   **Findings:** P13
*   **Affected Scope:** line 628 (From OSM); line 633 (From OSM)
*   **Discrepancy Description:** It is unclear what wins if an anchor is both missing and bolted, and which tag sets the number of bolts.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** "Missing" wins, because it is the safer reading.
*   ***Proposed Edit:***

    Line 628, replace:

    ````text
    | `anchor`. `kind` comes from `climbing:anchor`: `bolted` and `bolt`, `textile` (sling), `tree` and `trad`. A missing anchor comes from `climbing:hazard:missing_anchor=yes`, and `unstable` from `climbing:hazard:unstable_anchor=yes`. |
    ````

    with:

    ````text
    | `anchor`, see below |
    ````

    Line 633, replace:

    ````text
    All tags also stay in `original`.
    ````

    with:

    ````text
    All tags also stay in `original`.

    **Anchor:** a route has an anchor if it has at least one of the anchor tags. `tags` contains all of them, and on a `route_top` also `climbing:bolts`.

    | Field | Rule |
    |---|---|
    | `kind` | "missing" if `climbing:hazard:missing_anchor=yes`, whatever the other tags say. Otherwise from `climbing:anchor`: `bolted` and `bolt` give bolted, `textile` gives sling, `tree` gives tree, `trad` gives trad gear, and any other value gives its text. Without that tag, `kind` is absent. |
    | `bolt_count` | `climbing:anchor:bolts`. On a `route_top` without that tag, `climbing:bolts`. |
    | `unstable` | True if `climbing:hazard:unstable_anchor=yes` |
    ````

### S9. `move_point` does not describe its main behavior - Severity: Major

*   **Findings:** P25
*   **Affected Scope:** line 595 (Topo line rules); line 592 (Topo line rules)
*   **Discrepancy Description:** The limit, the rounding and the number format are missing from the rules.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** The expected result in the plan depends on the number format.
*   ***Proposed Edit:***

    Line 595, replace:

    ````text
    if the index does not exist or a number is not finite.
    ````

    with:

    ````text
    if the index does not exist or a number is not finite. Otherwise it limits both numbers to 0 to 1, rounds them to 3 decimals, and returns true. The new text has no zeros at the end and is never `-0`, such as `1` or `0.123`. The marker and the dotted segment of the point do not change.
    ````

    Line 592, replace:

    ````text
    *   `:` after a point means
    ````

    with:

    ````text
    *   `digits` are only `0` to `9`.
    *   `:` after a point means
    ````

### S10. It is unclear whether OpenBeta's UIAA grade is ignored - Severity: Major

*   **Findings:** P12, Stage 8 N1, P36
*   **Affected Scope:** line 268 (Reading grades); line 657 (From OpenBeta); line 553 (Documentation and project instructions)
*   **Discrepancy Description:** The design ignores French and Font grades, and the plan also UIAA. File 32 turns an assumption into a fixed rule.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** UIAA grades have no evidence and no values in the six climbs I checked, so they get the same treatment as Font, marked as assumed.
*   ***Proposed Edit:***

    Line 268, replace:

    ````text
    We assume the same for Font grades, which we did not measure. If a climb has a YDS or V grade, its French and Font grades are ignored,
    ````

    with:

    ````text
    We assume the same for Font and UIAA grades, which we did not measure. If a climb has a YDS or V grade, its French, Font and UIAA grades are ignored, even if the YDS or V grade is unreadable,
    ````

    Line 657, replace:

    ````text
    the French, Font and UIAA fields are ignored. For 129,767 of 129,785 North American climbs with both, the French grade depends only on the YDS grade, so it is calculated and not a second opinion.
    ````

    with:

    ````text
    the French, Font and UIAA fields are ignored, for the reason in [Reading grades](#reading-grades).
    ````

    Line 553, replace:

    ````text
    so that it loads for these files. Adds: OpenBeta's French and Font grades are calculated and are not a second opinion.
    ````

    with:

    ````text
    and the files `osm.rs`, `openbeta.rs` and `photo.rs`, so that it loads for them. Adds: OpenBeta's French grades are calculated from the YDS grade, and we assume the same for Font and UIAA, so they are not a second opinion. Says that local edits are derived from the user records and not stored as a flag.
    ````

### S11. The format of the expected-result files is not defined - Severity: Major

*   **Findings:** P7
*   **Affected Scope:** line 706 (Expected results)
*   **Discrepancy Description:** A Rust and a JavaScript test read the same files, but the plan gives no keys.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** One example per file is enough for both tests to agree.
*   ***Proposed Edit:***

    Line 706, replace:

    ````text
    #### Real records
    ````

    with:

    ````text
    #### Format of the expected results

    Each file in `fixtures/expected/` is a list of entries such as these:

    ```json
    { "system": "yds", "text": "5.9", "uncertain": false,
      "convert": { "yds": ["5.9", "5.9"], "french": ["5b", "5c"], "font": null } }
    { "system": "yds", "text": "4th", "unreadable": true }

    { "text": "50 ft", "metres": 15.24, "unit_stated": true }
    { "text": "inf", "unreadable": true }

    { "text": "0.1,0.2B:|0.3,0.4",
      "points": [ { "x": 0.1, "y": 0.2, "marker": "B", "dotted": true },
                  { "x": 0.3, "y": 0.4, "marker": "", "dotted": false } ],
      "move": { "index": 1, "x": 0.12345, "y": 2, "result": "0.1,0.2B:|0.123,1" } }
    { "text": "0.1", "unreadable": true }
    ```

    `null` means that there is no conversion. `move` is optional. Metres must match to 0.000001. Every readable topo line must also be written back unchanged.

    #### Real records
    ````

### S12. The real-record tests do not say which record shows what - Severity: Major

*   **Findings:** P16, P47, Stage 8 N12
*   **Affected Scope:** line 712 (Real records); line 713 (Real records); line 714 (Real records); line 715 (Real records); line 718 (Real records); line 540 (Records); line 708 (Real records)
*   **Discrepancy Description:** The plan does not name the route with grades 5.12d and 5.10c, or the record for CUJ 2. One record does not show what it should.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** I read every record from the public APIs on 2026-12-14. **Node 408401001 is a memorial plaque, not a climb**, so it gives no record. It now tests that case, and CUJ 4 already covers the file name in the tag. Hot September has no climb in OpenBeta listed here, so it stays an OSM-only case.
*   ***Proposed Edit:***

    Line 712, replace:

    ````text
    | CUJ 1: grades 5.12d and 5.10c, two spellings of a name, length from one source and order from the other. Also `0` bolts, and a route with one pitch. |
    ````

    with:

    ````text
    | CUJ 1, see the values below |
    ````

    Line 713, replace:

    ````text
    | A V grade in the YDS field, and a safety rating |
    ````

    with:

    ````text
    | Perfect Puzzle: `V2` in the YDS field gives one V grade, and Font `5+` is ignored. Old People Are Awesome: safety `R`. |
    ````

    Line 714, replace:

    ````text
    | Longest pitch of 30 m, the OSM way that each pitch comes from, pitches without a length, length `0`, a second name, no name, and CUJ 2 |
    ````

    with:

    ````text
    | Fantasme: pitches of 30 m (way 1592390282) and 15 m (way 1592390281), longest 30 m, and "whole route" because the sum is 45 m. Trad Sale: 5 pitches without a length, so no longest pitch. Dolní leb: length `0` is unreadable. L'Envoutée: second name "Yukon BC". Node 5314022506: no name. Père Maillot: CUJ 2, 50 m with "not stated". |
    ````

    Line 715, replace:

    ````text
    Nodes 14453950784 (a length in feet), 11570532444 (two lines, both dotted), 11691593341 (above 1), 13894159167 (Saxon and UIAA), 10937117028 (an anchor on a `route_top`), 408401001 (a file name instead of a line), way 867765399
    ````

    with:

    ````text
    Nodes 14453950784 (`50 ft`), 11570532444 (two lines, both dotted, Czechia), 11691593341 (a coordinate of 1.001, Czechia), 13894159167 (Saxon `VI` and UIAA `6`, Czechia), 10937117028 (a `route_top` with a bolted anchor and 2 bolts), 408401001 (a memorial, which gives no record), way 867765399
    ````

    Line 718, replace:

    ````text
    CUJ 4 uses a made-up record, because no single real record has both faults. So does a missing anchor: the samples have no route with that tag. The test for an unstable anchor also uses a made-up record.
    ````

    with:

    ````text
    Values for CUJ 1:

    | Route | OSM | OpenBeta |
    |---|---|---|
    | Golden Snow Cone | 5.12d, 16 m | 5.10c, order 13 |
    | Sams Boy Toy / Sam's Boy Toy | 5.11c, 22 m | 5.11c, order 8 |
    | Barren Gold | 5.11d, 19 m | 5.12a, order 16 |
    | Alpha Dog | 5.9, 20 m, 1 pitch, so "whole route" | 5.9+, order 23 |
    | Hot September | 5.9, 30.48 m, `0` bolts | Not used |

    If a record no longer shows its case when it is saved, choose another one and update these tables. The author checks the number of unreadable values in each file before step 4 is merged.

    These cases use made-up records, written in `real_records.rs`: CUJ 4, because we found no record with both faults; a missing and an unstable anchor; an anchor that is both missing and bolted; `climbing:bolts` with `yes` and `no`; and a photo without an author or a license.
    ````

    Line 540, replace:

    ````text
    CUJs 1, 2, 4 and 5. CUJ 3 is in file 8.
    ````

    with:

    ````text
    CUJs 1, 2, 4 and 5, and the number of unreadable values in each file. CUJ 3 is in file 8.
    ````

    Line 708, replace:

    ````text
    OpenBeta records come from its GraphQL API.
    ````

    with:

    ````text
    OpenBeta records come from its GraphQL API, and photos from the Commons API.
    ````

### S13. Two reviewer agents would reject this design - Severity: Major

*   **Findings:** P18, Stage 8 N4, N8
*   **Affected Scope:** line 550 (Documentation and project instructions); line 555 (Documentation and project instructions); line 479 (Order of work)
*   **Discrepancy Description:** `wasm-boundary-reviewer` reports types that do not use `serde`, and `licensing-reviewer` expects a stored local-edits flag. File 29 makes a rule for all data, although step 8 decides the format for records.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Confirmed in both agent files. The new rows follow the rules of the design.
*   ***Proposed Edit:***

    Line 550, replace:

    ````text
    Changes "Prefer `serde` types at the WASM boundary" to classes. |
    ````

    with:

    ````text
    Changes "Prefer `serde` types at the WASM boundary": results of the parsers cross as classes, and step 8 decides the format for records. |
    ````

    Line 555, replace:

    ````text
    `docs/designs/` has no index file to update.
    ````

    with:

    ````text
    | 34 | `.claude/agents/wasm-boundary-reviewer.md` | Modify | Replaces "non-serde types crossing the boundary" with the rule of file 29. Allows the methods that read one point of a topo line. |
    | 35 | `.claude/agents/licensing-reviewer.md` | Modify | Replaces "local-edits flag" with "user records", from which local edits are derived. |
    ````

    Line 479, replace:

    ````text
    **Documentation and project instructions** (files 25 to 33).
    ````

    with:

    ````text
    **Documentation and project instructions** (files 25 to 35).
    ````

### S14. The `osm-query` skill cannot produce the test files - Severity: Major

*   **Findings:** P19
*   **Affected Scope:** line 554 (Documentation and project instructions)
*   **Discrepancy Description:** Its query returns no version and no centre, and the converter needs both.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Confirmed in the skill.
*   ***Proposed Edit:***

    Line 554, replace:

    ````text
    Adds: remove `user`, `uid` and `changeset` before saving a test file,
    ````

    with:

    ````text
    Adds the query for test files: fetch objects by ID, for a relation also its members, with `out meta center;`. Adds: remove `user`, `uid` and `changeset` before saving a test file,
    ````

### S15. Two checks can pass by mistake, and file 15 is in the wrong step - Severity: Major

*   **Findings:** P20, P21, P32, P48, Stage 8 N10
*   **Affected Scope:** line 475 (Order of work); line 477 (Order of work); line 481 (Order of work); line 526 (Coverage); line 730 (Verification Plan); line 731 (Verification Plan); line 729 (Verification Plan); line 732 (Verification Plan); line 735 (Verification Plan); line 739 (Verification Plan)
*   **Discrepancy Description:** `test:wasm` does not rebuild the package. After step 4, the record tests also run the grade code, so the coverage trial may pass.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Confirmed: `package.json` has no `pretest:wasm` script.
*   ***Proposed Edit:***

    Line 475, replace:

    ````text
    1.  **Parsers** (files 1 to 9).
    ````

    with:

    ````text
    1.  **Parsers** (files 1 to 9, and file 15, which the tests need).
    ````

    Line 477, replace:

    ````text
    3.  **Coverage in CI** (files 12 to 15).
    ````

    with:

    ````text
    3.  **Coverage in CI** (files 12 to 14).
    ````

    Line 481, replace:

    ````text
    Steps 1 to 3 can be merged before step 4 starts.
    ````

    with:

    ````text
    Merge steps 1 to 3 before step 4 starts. All commands run from `app/`.
    ````

    Line 526, replace:

    ````text
    File 15 is needed from step 1 on. It is listed here because it is about tools.
    ````

    with:

    ````text
    File 15 belongs to step 1. It is listed here because it is about tools.
    ````

    Line 730, replace:

    ````text
    On a test branch, change the rule for `5.10-` | The Rust tests and `test:wasm` both fail |
    ````

    with:

    ````text
    On a test branch, change the rules so that `5.10-` gives only 5.10a. Run `npm run check:rust`, then `npm run wasm` and `npm run test:wasm`. | The Rust tests and `test:wasm` both fail |
    ````

    Line 731, replace:

    ````text
    On a test branch, remove the tests for grades, including the random texts |
    ````

    with:

    ````text
    During step 3, on a test branch, remove the tests for grades, including the random texts |
    ````

    Line 729, replace:

    ````text
    | About 90 KB. If it is above 130 KB, find out why before merging. |
    ````

    with:

    ````text
    | At most 130 KB, uncompressed. The prototype was 86 KB. If it is larger, find out why before merging. |
    ````

    Line 732, replace:

    ````text
    | A crash is prevented |
    ````

    with:

    ````text
    | Clippy rejects `unwrap` |
    ````

    Line 735, replace:

    ````text
    | Tool updates | Phase 0a asks for an update check at the start of each phase | Done before step 1 |
    ````

    with:

    ````text
    | Tool updates | Check the pinned tools for new versions, as [Phase 0a](phase-0a-skeleton-wasm-ci.md#risks--mitigations) requires at the start of each phase | Done before step 1, in a separate change |
    ````

    Line 739, replace:

    ````text
    The grade and topo rules, the clippy rules and the classes were tried in throwaway crates.
    ````

    with:

    ````text
    The grade, length and topo rules, the clippy rules, and the classes for grades and topo lines were tried in throwaway crates. The exact form of the rules in this version was tried only for grades.
    ````

### S16. Instructions for the documents are incomplete or wrong - Severity: Major

*   **Findings:** P22, P23, P34, P41, Stage 8 N4, N9
*   **Affected Scope:** line 546 (Documentation and project instructions); line 547 (Documentation and project instructions); line 549 (Documentation and project instructions); line 552 (Documentation and project instructions)
*   **Discrepancy Description:** "Replaces the sketch" would delete `Tick`, `BetaNote` and `Edit`. "Says where the trust rule waits" has no answer. Later steps get work that the build plan does not mention.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Each instruction now says what to write. Values stay computed from `original`, as the spec says, until a step needs to store them.
*   ***Proposed Edit:***

    Line 546, replace:

    ````text
    Replaces the sketch in §5 with the types from this design, including the last paragraph about `Photo.revision_id`.
    ````

    with:

    ````text
    In §5, replaces the types that this design defines, and keeps `Tick`, `BetaNote`, `Edit` and the heading. Updates the rules below the sketch: "One SourceEntry per source object" becomes one record per source, and the last paragraph uses the photo's `version` instead of `Photo.revision_id`. In §2.1, removes "sector" from the types that match OSM one to one.
    ````

    Line 547, replace:

    ````text
    Links steps 2 to 4 to this design.
    ````

    with:

    ````text
    Links steps 2 to 4 to this design, and replaces `SourceEntry` in step 2 with the record types.
    ````

    Line 547, replace:

    ````text
    Says where the trust rule waits.
    ````

    with:

    ````text
    Adds to the notes that are not tied to a step: the trust rule for lengths and anchors needs confirmations from users, see [open question 7](../FEATURES.md#6-open-questions). Adds notes for later steps: step 5 links the OSM objects of one climb and measures storage, steps 19 and 20 decide how a drawn line is identified and tied to its photo, and step 24 checks the limit of 255 characters.
    ````

    Line 549, replace:

    ````text
    to the folder tree. Updates the project status.
    ````

    with:

    ````text
    to the folder tree. Updates the project status: `beta-core` has the data types, the parsers and grade conversion, and the app still shows one placeholder page.
    ````

    Line 552, replace:

    ````text
    Adds the dotted segment and the five letters, with the links to the source.
    ````

    with:

    ````text
    Adds the dotted segment and the five marker letters (`B`, `A`, `P`, `S`, `U`), with a link to the OsmAPP source.
    ````

### S17. The license note for `expected/` goes too far - Severity: Major

*   **Findings:** P26
*   **Affected Scope:** line 539 (Records)
*   **Discrepancy Description:** Some texts come from OSM tags, such as `File:ABOAG.jpg`.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Single short texts are not a problem, but the note should be true.
*   ***Proposed Edit:***

    Line 539, replace:

    ````text
    and that `expected/` was written for this project (MIT).
    ````

    with:

    ````text
    and that the lists in `expected/` were made for this project (MIT), with some single texts copied from OSM tags.
    ````

### S18. A pitch could be imported twice - Severity: Nit

*   **Findings:** Stage 8 N7
*   **Affected Scope:** line 635 (From OSM)
*   **Discrepancy Description:** A pitch is also tagged `climbing=route`, so it could become its own route.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Only the caller sees both objects, so the rule belongs to the import.
*   ***Proposed Edit:***

    Line 635, replace:

    ````text
    Other members, such as paths, are not pitches.
    ````

    with:

    ````text
    Other members, such as paths, are not pitches. The caller must not import a way on its own if it is a pitch of a relation.
    ````

### S19. Two statements in the design are not exact - Severity: Nit

*   **Findings:** Stage 8 N2, N3
*   **Affected Scope:** line 145 (Overview of the parts); line 190 (Records and sources)
*   **Discrepancy Description:** Users' values start with drawings in step 20, not in step 32. Position, parents and pitches are not read from `original`.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** Both are small corrections.
*   ***Proposed Edit:***

    Line 145, replace:

    ````text
     (tags, position)  (fields, position)   (metadata)         (step 32)
    ````

    with:

    ````text
     (tags, position)  (fields, position)   (metadata)         (from step 20)
    ````

    Line 190, replace:

    ````text
    the other fields are read from it, and can be read again if a parser improves.
    ````

    with:

    ````text
    the fields that come from tags or text are read from it, and can be read again if a parser improves. The position, the parents and the pitches come from the source object itself.
    ````

### S20. Small gaps in the test and tool instructions - Severity: Nit

*   **Findings:** P30, P31, P37
*   **Affected Scope:** line 497 (Parsers); line 514 (Coverage); line 513 (Coverage)
*   **Discrepancy Description:** The random generator, the text length and the install command are not stated.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** No new dependency is needed.
*   ***Proposed Edit:***

    Line 497, replace:

    ````text
    with a fixed start value so that a failure can be repeated.
    ````

    with:

    ````text
    at most 12 pieces each. A small generator in the test file uses a fixed start value, so that a failure can be repeated.
    ````

    Line 514, replace:

    ````text
    in the recorded version, the same way as `wasm-pack`, and runs `coverage:rust`.
    ````

    with:

    ````text
    with `cargo install cargo-llvm-cov --locked --version <recorded version>`, reading the version in the same way as for `wasm-pack`, and runs `coverage:rust`.
    ````

    Line 513, replace:

    ````text
    so developers need the extra tool only for coverage.
    ````

    with:

    ````text
    so developers need the extra tool only for coverage. In JSON, the backslash in the pattern below must be doubled.
    ````

### S21. The OSM table is hard to read - Severity: Nit

*   **Findings:** P38, P44, P45
*   **Affected Scope:** line 623 (From OSM); line 625 (From OSM); line 633 (From OSM); line 606 (Record methods)
*   **Discrepancy Description:** Some cells list several tags and fields by position, and three styles of the wiki are not mentioned.
*   ***AI Suggestion:*** PROPOSE FIX
*   ***Justification:*** One row per field is easier to follow.
*   ***Proposed Edit:***

    Line 623, replace:

    ````text
    | `name`; `alt_name`, `old_name`, `official_name`, `loc_name`, `short_name` and `name:*`; `noname=yes` | `main`; `others`; `has_no_name` |
    ````

    with:

    ````text
    | `name` | `names.main` |
    | `alt_name`, `old_name`, `official_name`, `loc_name`, `short_name`, `name:*` | `names.others` |
    | `noname=yes` | `names.has_no_name` |
    ````

    Line 625, replace:

    ````text
    | `climbing:sport`, `trad`, `boulder`, `toprope`, `ice`, `mixed`, `aid`, `deepwater` | `styles`, unless the value is `no` |
    ````

    with:

    ````text
    | `climbing:<style>`, where `<style>` is `sport`, `trad`, `boulder`, `toprope`, `ice`, `mixed`, `aid` or `deepwater` | `styles`, unless the value is `no`. Others, such as `climbing:speed`, stay in `original`. |
    ````

    Line 633, replace:

    ````text
    A value longer than one entry is not split at `;`.
    ````

    with:

    ````text
    A value with several entries separated by `;` is read as one text and not split.
    ````

    Line 606, replace:

    ````text
    every pitch has a readable length, and the number of pitches does not contradict `pitch_count`
    ````

    with:

    ````text
    every pitch has a readable length, and `pitch_count` is absent, unreadable, or equal to the number of pitches
    ````

### S22. All records are built before their first user - Severity: Major

*   **Findings:** Stage 8 M4
*   **Affected Scope:** Lines 65, 467, 481
*   **Discrepancy Description:** The reviewer suggests allowing only fields that steps 5 to 8 need.
*   ***AI Suggestion:*** CONTEST
*   ***Justification:*** The narrower rule would remove users' values (Goal 8) and photos, which steps 10 and 20 need. Alternative J gives the reasons for designing the records now. S15 does take over one part of the recommendation: the parsers are merged before the records start.

### S23. Other nits - Severity: Nit

*   **Findings:** Stage 8 N13, N9; P27, P29, P33, P39, Z7, Z10
*   **Affected Scope:** See the reports
*   **Discrepancy Description:** Detail in the design section, the name of the exported class, and a comparison with sandbag's tests.
*   ***AI Suggestion:*** DECLINE
*   ***Justification:*** P27, P29, P33 and P39 are fixed as part of S1 and S7, and Stage 8's N9 as part of S16. The other three are optional, and the exported name can still change in step 8.
