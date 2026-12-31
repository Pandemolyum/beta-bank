# Phase 0b: Climbing Data Types, Grades and Topo Lines

*   **Author:** Pandemolyum
*   **Status:** Approved
*   **Date:** 2026-12-14
*   **Last updated:** 2026-12-31

--------------------------------------------------------------------------------

## Overview

Beta Bank will be an app for outdoor climbers. It will show climbing areas, routes and topos (photos with route lines drawn on them), and work without a network. Today it has one placeholder page. Its route data will come from two open databases, OpenStreetMap (OSM) and OpenBeta, and its photos from Wikimedia Commons.

[Phase 0a](phase-0a-skeleton-wasm-ci.md) created the empty project. Its Rust crate, `beta-core`, compiles to native code for the server and to WebAssembly (WASM) for the app. So far it only returns its version and the build commit.

This design gives `beta-core` its first real content:

*   **Types** that hold areas, routes, pitches, photos and topo lines, and that record where each piece of data came from
*   **Parsers** that read grades, route lengths and topo lines from the text that the sources store
*   **Grade conversion** between climbing grade systems

It covers steps 2 to 4 of the [build plan](PLAN-OVERVIEW.md#phase-0-foundations-no-user-facing-features). Nothing new appears on screen. The import of OSM data (step 5) is the first work that uses these types, and the first screen follows in step 8.

## The Problem

### What climbers need to know

The author listed what matters most at the crag: the name, because climbers refer to a route by it, the grade, where the route starts, the number of bolts and pitches, the length, a photo with the line drawn on it, and the type of anchor at the top. A recorded length that is too short is dangerous: a climber may bring a rope that is too short and be lowered off its end.

The open data covers these needs unevenly. We measured 8,035 North American OSM routes on 2026-12-14:

| Need | Routes that have it | Comment |
|---|---|---|
| Name | 96% | 46 routes carry a tag saying that they have no name. |
| Grade | 91% | |
| Position of the route | 100% | Half of the routes are within 2.9 m of the next one. Phone GPS is typically [accurate to about 4.9 m](https://www.gps.gov/gps-accuracy) under open sky, so the order along the wall matters too. |
| Length | 40% | 99% of these do not state a unit. |
| Number of bolts | 23% | |
| Number of pitches | 5% | |
| Photo with a line | 12 routes | |
| Type of anchor | Not counted | About 100 tags, spread over several keys |

OpenBeta adds first ascents, the area tree and, through its API, the order of routes along the wall. Its [export of 232,037 climbs](https://github.com/OpenBeta/parquet-exporter/releases/tag/v2026-12-13) has no bolt counts, and every length in it is `-1`, which means unknown. Anchors, and many lengths and photos, will have to come from users.

### Why the planned types do not fit

The [current sketch](../FEATURES.md#5-core-data-model-sketch) was written before we looked at real data. The data shows these problems:

| What the data shows | What it breaks |
|---|---|
| At Red River Gorge, Kentucky, we matched 981 routes, without checking them by hand: 958 by name and distance, and 23 by similar spelling. In 205 of the 958, OSM and OpenBeta give different grades. | A single grade per route would hide one of them. |
| A name does not identify a route. 90,026 OpenBeta climbs (39%) share their name with another climb. | Names cannot be used as IDs or to link records without a second check, such as the position. |
| OSM and OpenBeta write the name differently for at least 105 of these 981 routes, for example "Sams Boy Toy" and "Sam's Boy Toy". Routes with very different names were not matched. | With a single name, a climber who knows the other spelling may not find the route. |
| 23,259 OpenBeta climbs (10%) have several styles, such as trad and top rope. | The sketch allows one discipline per route. |
| OpenBeta gives each climb at Red River Gorge the position of its crag. | Shown as a route position, this would send people to the wrong place. |
| Of 3,042 OSM lengths without a unit, on routes not marked as multi-pitch, 47 are over 50 m. | They may be feet or the total of several pitches. The sketch cannot say that this is unclear. |
| OpenBeta writes `-1` for an unknown length, and stores 76,188 V grades in its field for YDS grades. | Copying values as they are would turn missing or mislabelled data into false data. |
| OSM topo lines can contain dotted segments. We found 139 in the topo lines of the whole world. | The sketch has no place for them, so writing a line back to OSM would lose them. |
| Storing coordinates as numbers changes 137 of the 8,290 topo lines in OSM, for example `0.40` to `0.4`. | An edit to one point would change other points in OSM. |

### Why solve this before any screen exists

Later phases store or show these types: the import, the downloads for offline use, the logbook and the topo editor. Changing them after users have saved ticks and drawings would mean converting data on phones that may be offline. Today there are no users and no stored data.

The main risk is the opposite one: designing types that nothing uses yet. To limit it, every type and field in this design must hold real records, or have a named later step that needs it.

## Goals

1.  **Real records load.** Test records from OSM, OpenBeta and Wikimedia Commons load into the types. A missing or unreadable value never causes a record to be rejected. The one exception is a photo without an author or a license, which we may not show.
2.  **Names are kept as each source writes them.** A route or area can have several names: the main name from each source, and other names that a source lists. The code never uses a name as an ID.
3.  **Every value has a source.** For any value, the code can say which source it came from. If two sources disagree, both values remain available.
4.  **Unknown stays unknown.** A value that is missing, a value that cannot be read, and a known "none" are three different results.
5.  **Grades and lengths are read from the original text.** YDS, V, French, Font and UIAA grades, and lengths in metres and feet, are read into comparable values. The original text is always kept. A length says whether its unit was stated and which part of the route it covers.
6.  **Grades convert to a range.** Converting between route grade systems, or between boulder grade systems, gives the lowest and highest matching grade. One grade can match several grades in another system, so a single result would hide some of them.
7.  **Topo lines survive unchanged.** Reading a line and writing it back gives the same text, byte for byte, including dotted segments and unknown markers. Editing one point does not change the others.
8.  **Users can add values.** A value from a user fits the same types as imported data, even if it is the only value that the user gives. Drawn topo lines are the exception, and step 20 adds what they need.
9.  **Native and WASM builds agree.** The shared test cases for grades, lengths and topo lines give the same results in both. Records are tested only in the native build.
10. **The parsers must not crash on any input.** Any text gives a result or a value marked as unreadable.
11. **Tests cover the parsers.** Tests run at least 90% of the lines in `grade`, `length` and `topo` together, and CI checks this. Other modules that read source objects, such as `osm`, are tested with real records instead.

## Non-Goals

*   **Importing data.** Downloading from OSM or OpenBeta, storing records in a database, and creating IDs belong to steps 5 and 6. This phase only turns one source object, already in memory, into our types.
*   **Deciding which records describe the same route.** The types can link an OSM record and an OpenBeta record. The rules for finding the matches belong to step 6. OSM can also describe one climb with several objects, such as a way with a `route_bottom` and a `route_top` point. Step 5 links these, using the points of the way and the members of the relation.
*   **Choosing a winner when sources disagree.** Step 8 decides what the screen shows.
*   **Calculating how far a value can be trusted.** The [trust rule](../FEATURES.md#5-core-data-model-sketch) for lengths and anchors needs confirmations from users, which do not exist yet.
*   **Searching by name.** Ignoring case, accents and punctuation, and finding near spellings, belongs to [B4](../FEATURES.md#31-browse-and-discover) in step 14. This phase keeps the names that the search will need.
*   **Screens, accounts, moderation and drawing.**
*   **Converting British, Saxon and other grades.** They are kept as text.
*   **Converting between route grades and boulder grades.** They describe different kinds of climbing.
*   **Ticks, notes and edits.** Their types come with the phases that use them.

## Open Questions

None of these block this phase. Each one lists the step that needs the answer, if it is known.

*   **OpenBeta source (step 6):** answered on 2026-12-24. The import [uses the API](phase-1b-openbeta-import.md#alternative-a-the-weekly-parquet-export), because the export has no order along the wall and no area IDs.
*   **Disagreement between sources (step 8):** answered on 2026-12-25. The page of a climb shows [all values with their sources](phase-1d-area-and-climb-screens.md#the-climb-page), and says if the grades don't overlap. Lists show the grade of OpenBeta, with a mark if there are more.
*   **Placeholder names (step 8):** 880 OpenBeta climbs are named "Unknown", 474 "[Redacted]" and 349 "Unnamed". This phase keeps that text. Answered on 2026-12-25: the screen [shows it as a name](phase-1d-area-and-climb-screens.md#what-the-screens-must-handle), because it is what the source says.
*   **Topo viewer at launch (step 10):** only 6 photos in North America have lines in OSM today. What does the viewer show there?
*   **Confirming lengths and anchors (step not decided):** when can users do this, and what happens after a review? See [open question 7](../FEATURES.md#6-open-questions).

## Critical User Journeys (CUJs)

No climber uses this phase directly. The user in these journeys is the developer who writes the next steps.

### CUJ 1: Read a route that two sources describe

*   **Given**: an OSM record and an OpenBeta record for the same route at Red River Gorge, with different grades and a different spelling of the name
*   **When**: the developer links both records to one route and asks for its names and grades
*   **Then**: both names and both grades are returned, each with its source. The length comes from OSM and the order along the wall from OpenBeta.

### CUJ 2: Read a length that could mislead

*   **Given**: an OSM route with `climbing:length=50` and no other information about pitches
*   **When**: the developer reads its length
*   **Then**: the result is 50 m, marked as "unit assumed" and "coverage not stated", so that a screen can warn the climber

### CUJ 3: Change one point of a topo line

*   **Given**: a topo line from OSM with a dotted segment, an unknown marker and the coordinate `0.40`
*   **When**: the developer moves a different point and writes the line back
*   **Then**: only the moved point differs from the original text

### CUJ 4: Load a record with unreadable values

*   **Given**: a made-up OSM route with two faults from real data: the grade `progetto/WIP`, and a file name in the topo tag
*   **When**: the record is loaded
*   **Then**: the route loads with its name and position. The grade and the line are marked as unreadable, and their original text is kept.

### CUJ 5: Add a value as a user

*   **Given**: a route with an OSM record that has no length
*   **When**: a record from a user, with only a length, is linked to the route
*   **Then**: the route has a length whose source is the user. The OSM record is unchanged, and importing it again does not remove the user's value.

## Technical Plan (Architecture)

### Overview of the parts

Everything is in `beta-core`. The code is plain Rust with no new runtime dependencies, so the server and the app share it.

```text
 OSM object        OpenBeta object      Commons photo      a user's value
 (tags, position)  (fields, position)   (metadata)         (from step 20)
      |                  |                   |                  |
      v                  v                   v                  |
 +-----------------------------------------------+              |
 | osm, openbeta, photo                          |              |
 | one source object in, one record out          |              |
 +-----------------------------------------------+              |
      |            uses            |                            |
      |                            v                            |
      |              +--------------------------+               |
      |              | grade, length, topo      |<--- boundary  |
      |              | text in, value out       |     (WASM)    |
      |              +--------------------------+               |
      v                                                         v
 +---------------------------------------------------------------+
 | RouteRecord, AreaRecord: what ONE source says                 |
 +---------------------------------------------------------------+
      |
      v
 +---------------------------------------------------------------+
 | Route, Area: our own ID, plus the records that describe it    |
 +---------------------------------------------------------------+
```

The parsers `grade`, `length` and `topo` know nothing about records or sources. They can be built and tested first.

### Records and sources

A **record** holds what one source says about one route or area. A **route** is our own ID plus a list of records. Because each record has exactly one source, every value in it does too, and no value needs a source of its own. The one exception is a pitch that OSM maps as its own object: it has its own `info`, with its ID, version and tags.

```text
Source       osm(node | way | relation, number)
             openbeta(climb | area, uuid)
             commons(file name)
             user(contribution id)

SourceInfo   source, version?, license, synced_at, original (map of text to text)

Route        id, records[]
Area         id, records[]
```

*   **Linking:** adding a record to a route links it. If the route already has a record from that source, the new one replaces it. The route's ID and its other records do not change. Removing a record undoes a wrong link.
*   **Reading:** a route has methods for the fields that climbers need most, such as `names()`, `grades()` and `lengths()`. Each returns all values with their sources. No method picks a winner, with one exception since [Phase 1c](phase-1c-read-api.md#the-api): a list shows one main name, and for an area also one type and one position. The first record that has a value gives it.
*   **IDs:** a route or area ID is text that the caller provides. `beta-core` cannot create IDs itself, because it must not use random numbers or the clock.
*   **Original data:** `original` keeps the OSM tags unchanged and the OpenBeta fields as text. It is the authority, as the [spec](../FEATURES.md#5-core-data-model-sketch) requires: the fields that come from tags or text are read from it, and can be read again if a parser improves. The position, the parents and the pitches come from the source object itself.
*   **Local edits:** a route has local edits if one of its records comes from a user. No separate flag can become outdated.
*   **User records:** each contribution has its own ID, and is one record with only the fields that the user gave. It can only add values. Saying that another source is wrong, the state of a review, and what happens to the record after publishing belong to the `Edit` type in step 27. The ID is not an account ID, because drawing comes before accounts in the [build plan](PLAN-OVERVIEW.md#phase-4-drawing-topos-on-the-phone-the-main-differentiator). The license is text that the caller provides, because [open question 4](../FEATURES.md#6-open-questions) is not answered yet.

### Fields

`?` marks an optional field, and `[]` a list.

```text
RouteRecord  info: SourceInfo
             names: Names
             grades: Grade[]
             styles: set of sport, trad, boulder, top rope, alpine, ice, mixed,
                     aid, deep water, snow, or other text
             length?: Length
             bolts?, pitch_count?: Count
             pitches: Pitch[], pitches_may_be_missing
             anchor?: Anchor
             first_ascent?, safety?, description?: text
             place?: Place
             hazards: Hazard[]
             parents: { area: Source, order? }[]
             topo_lines: TopoLine[]

AreaRecord   info, names, kind (area | crag | boulder), place?, description?,
             hazards: Hazard[], parents: Source[]

Names        main?, others[], has_no_name
Count        text, value (number | some | unreadable)
Pitch        info?: SourceInfo, number, grades[], length?, hazards: Hazard[]
Hazard       kind, text
Anchor       tags, kind? (bolted | sling | tree | trad gear | missing | other text),
             bolt_count?, unstable
Place        latitude, longitude, what (start | top | centre | its area, for a climb)
Photo        info: SourceInfo, author, width, height
```

Three different facts stay apart:

| Fact | How it is stored | Example |
|---|---|---|
| Nothing recorded | The field is absent | OpenBeta's `-1`, "unknown" as first ascent |
| Recorded, but unreadable | The text is kept, the value is absent | Grade `progetto/WIP`, length `0` |
| Known to be none | A value that says so | `noname=yes`, `0` bolts or `climbing:bolts=no`, `climbing:hazard:missing_anchor=yes` |

Notes on single fields:

*   **Pitches:** OSM can describe each pitch as its own line, grouped in a relation. 10 routes in the North American sample do this. A total length does not give the longest pitch: "Fantasme" is 45 m long, in pitches of 30 m and 15 m. `longest_pitch()` gives the longest one, but only if every pitch has a readable length and none could be missing. `pitches_may_be_missing` is true if the relation has a line that the import did not get, for example because it lies outside the region or has no `climbing=route`. This line may be a longer pitch. It may also be a path, so `climbing:pitches` decides if it states a number.
*   **Anchor:** the tags that describe it are kept. `kind` is never used to conclude that lowering off is safe. `unstable` is true if OSM has `climbing:hazard:unstable_anchor=yes`, so a bolted anchor in poor condition keeps its warning. Since [Phase 1d](phase-1d-area-and-climb-screens.md#hazard-tags), every hazard tag is also in the field `hazards` of its climb, pitch, top or area, unless its value is `no`. This includes the two about anchors. An anchor can be on a separate OSM point at the top of the route: 238 of 403 North American route ways include one. That point becomes its own route record, with only an anchor and a place. The caller links it to the route. On it, `climbing:bolts` counts the bolts of the anchor, not of the route.
*   **Place:** an OSM route mapped as a point, or its `route_bottom` point, gives the start. A `route_top` point gives the top. A way or a relation gives only the centre of the object, and a screen must not show that as the start. OpenBeta gives the position of the area.
*   **Order along the wall:** it belongs to the link between a route and its area, because a route can be in two areas.
*   **Photos:** this phase covers only photos from Commons. Photos taken with the phone come with step 19, and their license is still [open question 4](../FEATURES.md#6-open-questions). If a route or an area names a photo without a line, the tag stays in `original` until a screen needs it.
*   **Photo author:** Commons delivers this as HTML. It is stored unchanged, and a screen must never insert it into the page as HTML. **Changed on 2026-12-26:** `Photo.author` is plain text, made from `Attribution` or else `Artist`. Only `original` still has the HTML ([Phase 1f](phase-1f-topo-viewer.md#the-credit)).
*   **Known limit:** OSM allows a grade on a boulder that has a single problem. `AreaRecord` has no grades, so this grade stays in `original`.

### Reading grades

```text
Grade    system, text, rows (first, last) or unreadable, uncertain
```

Grade conversion uses the two tables from OpenBeta's [sandbag](https://github.com/OpenBeta/sandbag) library (MIT license), at commit `88b2359`. The files are copied without changes, together with their license notice. One table has 108 rows for route grades and the other has 108 rows for boulder grades. Each column is a grade system, and grades in the same row are equally hard. Harder grades are in later rows, and one grade can cover several rows.

Reading a grade means finding its rows in the table. The result is the first and last row, so grades can be compared, filtered and converted:

| Text | Rule | Result |
|---|---|---|
| `5.9` | The table has this grade: take its rows | 5.9 |
| `5.10` | The table has only its letter grades: take all of them | 5.10a to 5.10d |
| `5.10-`, `5.10+` | Lower or upper half of the letter grades | 5.10a to b, 5.10c to d |
| `5.9+`, `3-` (UIAA) | The table has only the plain grade: take the lower or upper half of its rows | Upper half of 5.9, lower half of UIAA 3 |
| `V2-3`, `6+/7-`, `5.10b/c`, `5.10d/11a` | From the first grade to the second | V2 to V3, UIAA 6+ to 7-, 5.10b to c, 5.10d to 5.11a |
| `V-easy` | Everything below V0- | VB- to VB+ |
| `5c?` | Read without the question mark, marked as uncertain | 5c |
| `?`, `III`, `2/1`, `4th` | Not in the table, or in the wrong order | Unreadable |

*   When a middle row is shared, both halves include it.
*   All grades can be in upper or lower case, because people often do not use the usual one. The source says which system a grade belongs to, so `7B` in a French field is read as French 7b. The prototype below still rejected such values, at most 11 in OSM worldwide.
*   The table has `5` in one row where the YDS grade `5.0` is expected. The file stays unchanged, and the code reads that cell as `5.0`.
*   If OpenBeta's field for YDS grades contains a V grade, the grade is stored as a V grade.
*   OpenBeta also gives a French or Font grade for most climbs. The French grade is calculated: for 129,767 of 129,785 North American climbs with both, it depends only on the YDS grade. We assume the same for Font and UIAA grades, which we did not measure. If a climb has a YDS or V grade, its French, Font and UIAA grades are ignored, even if the YDS or V grade is unreadable, because they would look like a second opinion. Some differ from OpenBeta's own table: for 5.7 it stores 5a, and the table gives 4b to 4c.
*   Saxon, British, Polish and other grades keep their text and have no rows.

**Converting** a grade gives the entries of the other system at its first and last row. For example, `5.9` gives French 5b to 5c, and `V3` gives Font 5C+ to 6A+. Route grades never convert to boulder grades.

**Differences from other tables:** users see the result of this table. For example, it gives UIAA 12- for 5.15d, while [Wikipedia](https://en.wikipedia.org/wiki/Grade_(climbing)#Comparison_tables) gives 12+.

### Reading lengths

```text
Length   text, metres?, unit?, covers (whole route | not stated)
```

**Changed on 2026-12-26:** `unit` (metres or feet) replaces the flag `unit_stated`, because [Phase 1e](phase-1e-grade-system-and-units.md#rules-for-grades-and-lengths) must know which unit the source used. The [API](phase-1c-read-api.md#the-json-format) and the expected results keep `unit_stated`.

*   A number alone is read as metres, following the [OSM wiki](https://wiki.openstreetmap.org/wiki/Climbing), and `unit` is empty. `m`, `ft` and `'` set it.
*   `0`, and text such as `10 m 1 exp`, are unreadable.
*   `covers` is "whole route" if OSM says that the route has one pitch, or if all separately mapped pitches have a readable length and their sum differs from the route's length by less than 1 m. The second case does not apply if a pitch [could be missing](#fields). In every other case it is "not stated". The OSM wiki says that a route without `climbing:pitches` has one pitch. We ignore this on purpose, because few routes state the number, and a wrong "whole route" is dangerous.

### Topo lines

```text
TopoLine   tag (for example wikimedia_commons:2:path), photo?, text,
           points[] or unreadable
Point      x, y: Coordinate,  marker?,  dotted_after
Marker     bolt B | anchor A | piton P | sling S | unfinished U | other text
Coordinate text, number
```

*   **No loss:** each coordinate keeps its text. Writing a line uses that text, so only a point that was moved changes. A moved point is limited to 0 to 1 and rounded to 3 decimals, as the [format's description](https://wiki.openstreetmap.org/wiki/Key:wikimedia_commons:path) suggests.
*   **Markers:** the letters come from the [OsmAPP source](https://github.com/zbycz/osmapp/blob/24ec893f9fffca1270f2eb390cb2bb65b76c7953/src/components/FeaturePanel/Climbing/utils/boltCodes.ts). Any other text after the coordinates is kept as an unknown marker. Our code is written from the format, not copied, because OsmAPP is GPL-3.0.
*   **Which line:** one OSM object can have several photos, each with its own line. The source and the tag together identify an imported line. Step 20 decides what identifies a line drawn in the app, which has no tag.
*   **Photo version:** a photo keeps its upload time as its version. An imported line cannot say which version it was drawn on, because the tag does not contain it. Steps 19 and 20 decide how a line drawn in the app is tied to its photo, which may not be published yet.
*   **Out of range:** 2 lines in OSM have a coordinate slightly above 1. They are read and written unchanged.
*   **Length limit:** an OSM value can have at most 255 characters, which is about 20 points. `encode()` does not check this. Step 24, the export, must.

### The boundary to TypeScript

Data crosses as `wasm-bindgen` classes. An object of such a class lives in Rust's memory, and TypeScript calls methods on it. `wasm-bindgen` also writes their TypeScript types, so no other tool is needed.

| Export | Methods and properties |
|---|---|
| `GradeReading.read(system, text)` | `uncertain`, `convertTo(system)`, which returns an array of two texts: the lowest and the highest grade |
| `LengthReading.read(text)` | `metres`, `unitStated` |
| `TopoLine.parse(text)` | `pointCount`, `x(i)`, `y(i)`, `marker(i)`, `dottedAfter(i)`, `encode()` |

*   **Systems** are `yds`, `hueco` (the V scale), `french`, `font` and `uiaa`.
*   **Unreadable text or any other system** returns `undefined`. So does a conversion between route and boulder grades. An invalid point number returns `undefined`.
*   **`marker(i)`** returns the text of the marker as written, such as `B` or `whatever🙂`, and an empty text for a point without a marker.
*   **Moving a point** is only in Rust for now. Step 20, the editor, decides how TypeScript calls it.
*   **No object is passed to Rust by value.** Rust would then own it, and in our test it could not be used afterwards. The exported methods only borrow their object, so it can be used several times.
*   **Memory:** TypeScript must call `free()` when it no longer needs an object. Using the object after that throws an error. The garbage collector may free a forgotten object later, but this is not guaranteed. Only the `BetaCore` service will handle this: it copies each result into a plain read-only object and frees the original at once.
*   **OSM IDs** are 64-bit numbers, which arrive in TypeScript as `bigint`. They will cross as text, such as `osm/node/12898274110`. Nothing in this phase sends one yet.
*   **Records stay in Rust** until the first screen needs them in step 8. The app itself does not call the new classes yet. Only the tests do.

**Size:** a prototype with these grade and topo exports made the `.wasm` file 86 KB (45 KB gzipped), up from 19 KB. About 42 KB of this is Rust's code for decimal numbers. More exports that use decimal numbers do not add it again.

### How it is tested

| Kind | What it checks |
|---|---|
| Expected results | A list of texts and the values that they must give, including texts that must be unreadable. The same files are used by the Rust tests and by `test:wasm`, so a build that gives a different result for a listed text fails a test. |
| Real records | Small files with real records. A test states how many values in each file are unreadable, so a change that makes more values unreadable fails the test. |
| Random text | Generated text goes into every parser. No input may cause a crash, give a range in the wrong order, or change when a topo line is written back. |
| Coverage | CI fails if tests run less than 90% of the lines in `grade`, `length` and `topo` together. |

Clippy also rejects the usual causes of a crash outside of tests: `unwrap`, `expect`, `panic!`, direct indexing and cutting text at a byte position.

The real records come from:

*   **Red River Gorge:** routes and areas from both sources, including routes with different grades and names
*   **Quebec:** routes with separate pitches
*   **Czechia:** UIAA and Saxon grades, and topo lines
*   **Anywhere:** single cases, such as a dotted segment, an unknown marker, a missing name and an area with two parents
*   **Commons:** photo metadata

OSM records are under the ODbL, unlike the MIT code, so they are in their own folder with a notice. Names and IDs of OSM mappers are removed. Commons metadata keeps the photo author, because the licenses require attribution.

### What we have already tried

A prototype with the parser rules above read the data that we collected. The OSM grades and topo lines are all those worldwide on 2026-12-14. The grades come from the tags `climbing:grade:yds_class`, `hueco`, `french`, `font` and `uiaa`:

| Data | Values | Unreadable |
|---|---|---|
| OSM grades: YDS, V, French, Font, UIAA | 43,432 | 102 (0.2%) |
| OpenBeta YDS grades | 144,614 | 794 (0.5%), all "3rd", "4th" or "Easy 5th" |
| OpenBeta V grades | 81,645 | 8 |
| OpenBeta French grades | 130,985 | 2 |
| OSM lengths in North America and the Czech region | 4,041 | 57, of which 52 are `0` |
| OSM topo lines | 8,290 | 83, which are not lines |

All 8,207 topo lines were written back byte for byte, and moving one point left the others unchanged. 300,000 random texts caused no crash. The test also found a fault in an earlier version of the grade rules: `5.10-` was read as only 5.10a.

Reading a value does not prove that it is right. The list of expected results checks that.

A second prototype loaded routes as one record per source, and no route was rejected.

**Not tried yet:** anchors, pitches as separate items, areas in this form, and Commons photos in these types.

### Changes to the current sketch

This design replaces the [sketch in the spec](../FEATURES.md#5-core-data-model-sketch):

| Field in the sketch | Change | Reason |
|---|---|---|
| `SourceEntry` | Becomes `SourceInfo` inside each record | One record per source |
| `Route.discipline` | Becomes a set of styles | 10% of OpenBeta climbs have several |
| `Area.kind`: country, region, sector | Removed | Neither source states them. Step 8 can use the position in the tree. |
| `Area` outline, rock type, aspect, access notes | Postponed to [B2 and B7](../FEATURES.md#31-browse-and-discover) (steps 13 and 30). The text stays in `original`. | No earlier step uses them |
| `Length.low_m`, `high_m`, `approximate` | Removed | None of the 17,373 values of `climbing:length` and `climbing:length:max` in OSM worldwide is a range or marked as approximate. The separate `:min` and `:max` tags stay in `original`. |
| `updated_at` | Replaced by `synced_at` and `version` per record | Each source changes at its own time |
| `name` | Becomes `Names`, with a main name and others | Sources write names differently |
| `Area.parent_id`, `Route.area_id` | Become a list of parents | An area or a route can be in two areas |
| `Route.grades` by system | Becomes a list | Each grade contains its system |
| `Pitch.description` | Removed | We found no data for it |
| `TopoLine.id`, `photo_id`, `route_id` | Replaced by the source, the tag and the photo's name | These identify a line already |
| `Photo.id`, `commons_file`, `license` | Become part of `SourceInfo` | A photo has a source like any other record |
| `Photo.local_uri` | Postponed to step 19 | No photo is taken with the phone before |
| `Photo.area_id` | Removed | A topo line names its photo |
| `Photo.revision_id` | Becomes the `version` in `SourceInfo` | Commons identifies a version of a file by its upload time |
| `TopoLine.pitch_index`, bolts and anchors per pitch | Postponed to [T9](../FEATURES.md#33-topos-and-drawing-on-the-phone) (step 34) | We found no data for this in our samples |
| Markers crux, start and top in [T4](../FEATURES.md#33-topos-and-drawing-on-the-phone) | Not part of the format | `S` already means sling. T4 must decide how to store them. |

## Risks & Mitigations

| Risk | Detection | Mitigation or status |
|---|---|---|
| A type does not fit what step 5 needs | Step 5 | Types hold real records in tests, except for cases that the samples do not contain. Nothing is stored yet, so a change costs only code. |
| A grade is read without an error, but wrongly | The list of expected results | The author checks the list before the parsers are merged. The original text is always kept, so values can be read again. |
| The HTML in a photo's author field contains harmful code | Not detected | The text is stored unchanged. The project instructions will forbid inserting it into the page as HTML. |
| Harmful or malformed text makes a parser crash | Random texts in the tests | Clippy rejects the usual causes of a crash, and text that cannot be read is kept as unreadable. |
| Climbers disagree with OpenBeta's table | User reports | Accepted. Changing a row would make our copy differ from theirs. |
| A wrong length leads to an accident | Not detected in this phase | Each length states what is known about its unit and what it covers. Step 8 can add warnings for suspicious values, such as a long route without pitch information. It must never remove the basic warning. The [trust rule](../FEATURES.md#5-core-data-model-sketch) adds warnings later. |
| TypeScript forgets `free()` | Not detected | The garbage collector may free the object later, without a guarantee. The project instructions allow only the `BetaCore` service to hold such objects. |
| After a panic, the objects in Rust's memory are unusable | TypeScript receives a `RuntimeError` | No object outlives a call, so there is nothing to recover. [Phase 0a](phase-0a-skeleton-wasm-ci.md) found that simple functions still work after a panic. The first design that keeps an object must decide how to recover. |
| Grade reading is too slow for filters in step 14 | Not measured on a phone | Values can be read once and stored. Step 14 decides. |
| A Commons photo is replaced, and its lines no longer fit | Not detected | The import can notice that a photo has a new version, but not which version a line was drawn on. The OSM community is still [discussing this](../FEATURES.md#21-usable-open-sources). |
| The format for topo lines changes | Not detected | Unknown markers are kept. A line that cannot be read keeps its text. |

Scale is not measured yet. Each record keeps its original text next to the values read from it. This phase stores nothing, so step 5 must measure the memory and storage that this needs.

## Alternatives Considered

Each alternative ends with the trade-off that decided it.

### Alternative A: Our own grade conversion table

*   **Pros**: Narrow ranges, and each row is a choice that the project can explain. The build plan asked for this.
*   **Cons**: We would have to write and check every row. Someone must be able to judge each row, including grades that they do not climb.
*   **Reason for Rejection**: OpenBeta's table is used as it is. It exists, its MIT license fits this project, it comes from the same project as most of our North American data, and nobody has to judge each row. The build plan changes accordingly.

### Alternative B: Combine several published grade tables

*   **Pros**: A range would cover what all tables say, so it would show where they disagree.
*   **Cons**: Wider ranges, so a grade filter returns more routes. An error in one table widens our result. Wikipedia's table is CC BY-SA, and we would have to find out whether using it like this brings share-alike duties. OsmAPP's table is GPL-3.0 and cannot be included.
*   **Reason for Rejection**: The ranges would be wider, and the license question for Wikipedia's table would have to be answered first. OpenBeta's table has neither problem.

### Alternative C: Plain JavaScript objects across the boundary (`tsify`)

*   **Pros**: Objects behave like any other in TypeScript. They need no `free()`, work with Angular signals, and can express "read or unreadable" as a type that the compiler checks.
*   **Cons**: One more library. In a small test, the package was 90 KB, against 27 KB with classes. The library's older way of passing objects leaks memory and is deprecated.
*   **Reason for Rejection**: Classes gave a smaller package in our test and need no new library. If step 8 shows that sending whole records needs plain objects, this can be added for records only.

### Alternative D: Calculate the trust state in this phase

*   **Pros**: The rule for lengths and anchors would be tested early, which could reveal missing fields.
*   **Cons**: Nothing can produce a confirmation before accounts exist in step 25. The rule also does not yet say what happens to a value after a review. An early prototype returned a value that had been found wrong to "confirmed".
*   **Reason for Rejection**: Nothing can use it before users can confirm values, so it moves to the phase that collects confirmations. This design keeps what it will need: our own IDs, records from users, and lengths that state their unit and coverage.

### Alternative E: A source on every single value

*   **Pros**: Values from several sources sit side by side in one list, without a step to collect them.
*   **Cons**: Every field needs a wrapper type. The first draft used this, and still left position, styles, parents and order without a source. Importing a source again means finding and replacing its values in every list.
*   **Reason for Rejection**: One record per source gives every value a source with plain types, and importing a source again replaces one record.

### Alternative F: One merged value per field

*   **Pros**: The simplest type, and the one that OpenBeta and openclimbing.org use. Screens would need no rule for disagreements.
*   **Cons**: The import would have to pick a winner and drop the other value.
*   **Reason for Rejection**: 205 of 958 matched routes have different grades. Dropping one hides the disagreement, and it cannot be undone without importing again.

### Alternative G: Keep records outside the route and link them by key

*   **Pros**: Matches a database with separate tables, which step 5 may use. A record can exist without a route.
*   **Cons**: Every read needs a lookup, and a link can point to a record that is missing.
*   **Reason for Rejection**: In memory, a route that owns its records cannot have a broken link. The database in step 5 can still use separate tables.

### Alternative H: Store topo coordinates as numbers only

*   **Pros**: Simpler points that use less memory.
*   **Cons**: `0.40` would be written as `0.4`.
*   **Reason for Rejection**: 137 of the 8,290 values in OSM would not come back unchanged. When a user edits one point of such a line and publishes it, points that they did not touch would change too.

### Alternative I: JSON text across the boundary

*   **Pros**: Easy to inspect, and it needs no `free()`.
*   **Cons**: TypeScript types would have to be written by hand and could differ from the Rust types. In a small test, the package was 127 KB, the largest of the options.
*   **Reason for Rejection**: Larger than plain objects, without their checked types.

### Alternative J: Design the types in step 5, together with the import

*   **Pros**: The types would be shaped by the first code that uses them.
*   **Cons**: The import, the database and the types would all be new at the same time. A parser fault would be harder to find.
*   **Reason for Rejection**: The parsers can be tested now against real data, and need no import. For the records, the risk is limited by loading real records and by leaving out fields that no data supports. Nothing is stored before step 5, so the types can still change then.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

### Order of work

1.  **Parsers** (files 1 to 9, and file 15, which the tests need). `cargo test` passes, including the expected results.
2.  **Boundary** (files 10 and 11). `test:wasm` gives the same results as the Rust tests.
3.  **Coverage in CI** (files 12 to 14).
4.  **Records** (files 16 to 24). The real records load.
5.  **Documentation and project instructions** (files 25 to 35).

Commit after each step. Merge steps 1 to 3 before step 4 starts. All commands run from `app/`.

### Target Files to Create/Modify

#### Parsers

| # | File | Action | What and why |
|---|---|---|---|
| 1 | `crates/beta-core/data/sandbag/routes.csv`, `boulder.csv`, `LICENSE` | Create | Unchanged copies from OpenBeta's [sandbag](https://github.com/OpenBeta/sandbag) at commit `88b235957c12c0c4fe95adfc2a24468d09c105ad` (`src/data/` and the repo root). The MIT license requires its notice in every copy. |
| 2 | `crates/beta-core/data/sandbag/README.md` | Create | Says where the files come from, that they must not be edited, and that the cell `5` is read as `5.0`. |
| 3 | `crates/beta-core/src/lib.rs` | Modify | Declares the modules with `pub mod`, because the tests in `crates/beta-core/tests/` see only public items. Step 4 adds the modules of files 16 to 21. Outside of tests, denies clippy's `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` and `string_slice`, which are common causes of a panic. The random texts in file 9 look for others. |
| 4 | `crates/beta-core/src/grade.rs` | Create | `System`, `Grade` and the rules in [Grade rules](#grade-rules). Includes the two tables with `include_str!`, so they are part of the program. |
| 5 | `crates/beta-core/src/length.rs` | Create | `Length` and `Covers`, see [Length rules](#length-rules). |
| 6 | `crates/beta-core/src/topo.rs` | Create | `TopoPath`, `Point`, `Marker` and `Coordinate`, see [Topo line rules](#topo-line-rules). A comment cites the OsmAPP file with the marker letters. |
| 6a | `crates/beta-core/src/number.rs` | Create | Splits a decimal number off the start of a text. Shared by files 5 and 6. |
| 7 | `fixtures/expected/grades.json`, `lengths.json`, `topo-lines.json` | Create | Texts and the results that they must give, see [Expected results](#expected-results). Used by files 8 and 11. |
| 8 | `crates/beta-core/tests/expected.rs` | Create | Checks every entry in file 7 in the native build. |
| 9 | `crates/beta-core/tests/random_text.rs` | Create | Builds 100,000 texts from pieces such as `5.`, `V`, `/`, `\|`, `é` and an emoji, at most 12 pieces each. A small generator in the test file uses a fixed start value, so that a failure can be repeated. No parser may crash, no range may be in the wrong order, and each topo line that can be read must be written back unchanged. |

#### Boundary

| # | File | Action | What and why |
|---|---|---|---|
| 10 | `crates/beta-core/src/boundary.rs` | Modify | Adds the classes `GradeReading`, `LengthReading` and `TopoLine` from [The boundary to TypeScript](#the-boundary-to-typescript). Each wraps a type from files 4 to 6 and holds no logic. All methods borrow the object, so it stays usable. |
| 11 | `app/wasm-tests/expected.test.mjs` | Create | Checks every entry in file 7 through the WASM package. It skips the entries that move a point. Also checks that invalid point numbers and unknown systems return `undefined`, and that an object can still be used after `encode()`. Frees each object. Loads the package in the same way as `smoke.test.mjs`. |

`app/src/app/core/beta-core.ts` does not change, because no screen uses the classes yet.

#### Coverage

| # | File | Action | What and why |
|---|---|---|---|
| 12 | `rust-toolchain.toml` | Modify | Adds the component `llvm-tools`, which measures coverage. |
| 13 | `app/package.json` | Modify | Adds `config.cargoLlvmCovVersion` = `0.9.4` and the script `coverage:rust`. It is separate from `check:rust`, so developers need the extra tool only for coverage. The pattern below has double quotes and no slash, so that it also works on Windows. |
| 14 | `.github/workflows/ci.yml` | Modify | The `rust` job installs [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov) with `cargo install cargo-llvm-cov --locked --version <recorded version>`, reading the version in the same way as for `wasm-pack`, and runs `coverage:rust`. |
| 15 | `crates/beta-core/Cargo.toml`, `Cargo.lock` | Modify | Adds `serde_json` 1 as a development dependency, to read the test files. The app and the server do not include it. |

`coverage:rust` runs:

```sh
cargo llvm-cov -p beta-core --locked --fail-under-lines 90 \
  --ignore-filename-regex "[^a-z_](lib|source|route|area|photo|osm|openbeta)[.]rs$"
```

The limit applies to the three parser files together. `boundary.rs` is not in the list, because it is compiled only for WASM.

File 15 belongs to step 1. It is listed here because it is about tools.

#### Records

| # | File | Action | What and why |
|---|---|---|---|
| 16 | `crates/beta-core/src/source.rs` | Create | `Source` and `SourceInfo`. A source is written as `osm/node/7123582791`, `openbeta/climb/<uuid>`, `commons/<file name>` or `user/<id>`. This is the form that will cross to TypeScript. |
| 17 | `crates/beta-core/src/route.rs` | Create | `Route`, `RouteRecord`, `Names`, `Count`, `Pitch`, `Anchor`, `Style`, `Place`, `ParentLink` and the record type `TopoLine`, see [Record methods](#record-methods). This `TopoLine` is not the exported class with the same name in file 10. |
| 18 | `crates/beta-core/src/area.rs` | Create | `Area`, `AreaRecord` and `AreaKind`. |
| 19 | `crates/beta-core/src/photo.rs` | Create | `Photo`, see [From Commons](#from-commons). Creating one fails if the author or the license is missing, because without them we cannot give the attribution that most licenses require, or know whether we may show the photo. This is the one case where a record is rejected. |
| 20 | `crates/beta-core/src/osm.rs` | Create | Turns an OSM object into a record, see [From OSM](#from-osm). |
| 21 | `crates/beta-core/src/openbeta.rs` | Create | Turns an OpenBeta object into a record, see [From OpenBeta](#from-openbeta). |
| 22 | `fixtures/osm/*.json`, `fixtures/openbeta/*.json`, `fixtures/commons/*.json` | Create | The records listed in [Real records](#real-records). |
| 23 | `fixtures/README.md` | Create | For each folder: the source, the query, the date, the license and the attribution. `osm/` is ODbL ("© OpenStreetMap contributors"), `openbeta/` is CC0, and `commons/` has an author and a license per photo. Says that mapper names and IDs were removed, and that the lists in `expected/` were made for this project (MIT), with some single texts copied from OSM tags. |
| 24 | `crates/beta-core/tests/real_records.rs` | Create | Loads file 22 and checks the cases in [Real records](#real-records) and CUJs 1, 2, 4 and 5, and the number of unreadable values in each file. CUJ 3 is in file 8. |

#### Documentation and project instructions

| # | File | Action | What and why |
|---|---|---|---|
| 25 | `docs/FEATURES.md` | Modify | In §5, replaces the types that this design defines, and keeps `Tick`, `BetaNote`, `Edit` and the heading. Updates the rules below the sketch: "One SourceEntry per source object" becomes one record per source, and the last paragraph uses the photo's `version` instead of `Photo.revision_id`. In §2.1, removes "sector" from the types that match OSM one to one. Corrects T4: crux, start and top are not part of the format. Adds the dotted segment to §2.1. Adds route order and area IDs to the OpenBeta row in §2.1: the API has them and the export does not. |
| 26 | `docs/designs/PLAN-OVERVIEW.md` | Modify | Links steps 2 to 4 to this design, and replaces `SourceEntry` in step 2 with the record types. Step 3 says that OpenBeta's table is used, not our own. Adds a note before step 6 (export or API) and before step 22 (how to store crux, start and top). Adds to the notes that are not tied to a step: the trust rule for lengths and anchors needs confirmations from users, see [open question 7](../FEATURES.md#6-open-questions). Adds notes for later steps: step 5 links the OSM objects of one climb and measures storage, steps 19 and 20 decide how a drawn line is identified and tied to its photo, and step 24 checks the limit of 255 characters. |
| 27 | `README.md` | Modify | Adds `cargo-llvm-cov` to the tools, `coverage:rust` to the commands, and the license notes for `fixtures/` and the grade tables. |
| 28 | `CLAUDE.md` | Modify | Adds `coverage:rust` to the commands and `fixtures/` to the folder tree. Updates the project status: `beta-core` has the data types, the parsers and grade conversion, and the app still shows one placeholder page. |
| 29 | `.claude/rules/rust-core.md` | Modify | Adds: fields need real data or a named step that uses them, files in `data/sandbag/` are never edited, and a class object is never passed to Rust by value. Changes "Prefer `serde` types at the WASM boundary": results of the parsers cross as classes, and step 8 decides the format for records. |
| 30 | `.claude/rules/angular.md` | Modify | Adds: only the `BetaCore` service creates objects from `beta-core`. It copies each result into a plain read-only object and calls `free()` at once. Also adds: never insert a photo's author as HTML. |
| 31 | `.claude/rules/topo-path-format.md` | Modify | Adds the dotted segment and the five marker letters (`B`, `A`, `P`, `S`, `U`), with a link to the OsmAPP source. Says that a line is identified by its source and tag. Replaces `Photo.revision_id` with the photo's `version`, and says that steps 19 and 20 decide how a drawn line is tied to it. Removes "empty paths" from the round-trip tests, because an empty text is unreadable. Says that imported coordinates are kept even if they are slightly outside 0 to 1. |
| 32 | `.claude/rules/data-licensing.md` | Modify | Adds `fixtures/**` and `crates/beta-core/data/**` to its paths, and the files `osm.rs`, `openbeta.rs` and `photo.rs`, so that it loads for them. Adds: OpenBeta's French grades are calculated from the YDS grade, and we assume the same for Font and UIAA, so they are not a second opinion. Says that local edits are derived from the user records and not stored as a flag. |
| 33 | `.claude/skills/osm-query/SKILL.md` | Modify | Adds the query for test files: fetch objects by ID, for a relation also its members, with `out meta center;`. Adds: remove `user`, `uid` and `changeset` before saving a test file, and describe the file in `fixtures/README.md`. |
| 34 | `.claude/agents/wasm-boundary-reviewer.md` | Modify | Replaces "non-serde types crossing the boundary" with the rule of file 29. Allows the methods that read one point of a topo line. |
| 35 | `.claude/agents/licensing-reviewer.md` | Modify | Replaces "local-edits flag" with "user records", from which local edits are derived. |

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
pub struct Length { pub text: String, pub metres: Option<f64>, pub unit: Option<Unit>, pub covers: Covers }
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
    pub has_unread_lines: bool,  // the relation has a line that is not in `members`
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

#### Grade rules

`Grade` has `system`, `text`, an optional range of rows, and `uncertain`. It is created from a system and a text, and creating it never fails.

Systems: `yds`, `hueco`, `french`, `font`, `uiaa`, and `other` with a name. An `other` grade keeps its text and has no rows. The tests count it as unreadable.

| System | File | Column |
|---|---|---|
| `yds`, `french`, `uiaa` | `routes.csv` | `yds`, `french`, `uiaa` |
| `hueco` | `boulder.csv` | `v` |
| `font` | `boulder.csv` | `font`, written in lower case there |

No cell in these columns is empty, and a unit test checks this. The other columns, such as `saxon`, are not used.

Upper and lower case are the same in every rule. The rules are applied in this order:

1.  Remove spaces at both ends. If the text ends in `?`, remove it and set `uncertain`.
2.  In `yds`, a text that does not start with `5.` is unreadable.
3.  In `hueco`, `V-easy`: from the first row of `VB-` to the last row of `VB+`.
4.  The table has the text: its first to last row.
5.  The text ends in `+` or `-`, and the table has the rest of it: the upper or lower half of its rows. For an odd number of rows, both halves include the middle row.
6.  YDS, French or Font with only a number, such as `5.10` or `6`, with or without `+` or `-`: all letter grades with that number, or the upper or lower half of them. Each different entry counts as one grade, including entries with `+`: French `6` has six, from `6a` to `6c+`. For an odd number of grades, both halves include the middle one.
7.  Two grades joined by `/`, or by `-` followed by a digit or `V`, with or without spaces around it: from the first row of the first grade to the last row of the second. Each part is read with rules 2 to 6. The second part may leave out the start that it shares with the first, as in `5.10b/c`, `5.10d/11a`, `V2-3` and `7a+/b`:
    *   Try the second part as it is written. Then try it with the first character of the first part in front, then the first two, and so on, but never the whole first part. Otherwise `V2/1` would be read as V2 to V21. Skip a start that ends inside a number. Otherwise `V10/9` would be read as V10 to V19.
    *   Use the first result that can be read and is not easier than the first grade. A grade is easier if its first or last row comes before the first or last row of the other.
    *   If there is none, the text is unreadable.
8.  Anything else is unreadable.

`convert(target)` returns the entries of the target system at the first and last row. It returns nothing if the grade is unreadable, if the target is `other`, or if one system is for routes and the other for boulders. Font grades are returned in upper case and French grades in lower case, whatever the case of the text that was read.

#### Length rules

```text
length = digits ["." digits] {" "} [unit]
unit   = "m" | "ft" | "'"
```

Spaces at both ends are removed first. Digits are only `0` to `9`, and units are in lower case. One foot is 0.3048 m. A length of 0, and any text that does not have this form, is unreadable. `covers` is given by the caller, because the text does not contain it.

#### Topo line rules

```text
line   = point { "|" point }
point  = x "," y [marker] [":"]
x, y   = ["-"] digits ["." digits]
marker = any text without "|", not ending in ":"
```

*   `digits` are only `0` to `9`.
*   `:` after a point means that the segment to the next point is dotted.
*   If one point cannot be read, the whole line is unreadable. The text is kept.
*   `TopoPath` is the list of points. `TopoLine` in a record has the tag, the photo's name, the text, and the `TopoPath` if the text can be read. The exported class `TopoLine` wraps `TopoPath`.
*   `move_point(index, x, y)` returns false, and changes nothing, if the index does not exist or a number is not finite. Otherwise it limits both numbers to 0 to 1, rounds them to 3 decimals, and returns true. The new text has no zeros at the end and is never `-0`, such as `1` or `0.123`. The marker and the dotted segment of the point do not change.

#### Record methods

| Method | Behavior |
|---|---|
| `Route::new(id)` | A route with no records |
| `set_record(record)` | Replaces the record with the same source and keeps its position, or adds it at the end |
| `remove_record(source)` | Returns the removed record, if there was one |
| `names()`, `grades()`, `lengths()`, `bolts()`, `anchors()`, `places()` | All values with their source, in the order in which the records were added. `grades()` and `lengths()` give only values of the whole route. Pitches and all other fields are read through `records()`. |
| `has_local_edits()` | True if a record comes from a user |
| `RouteRecord::longest_pitch()` | The longest pitch in metres, if there is at least one pitch, every pitch has a readable length, and none could be missing: `pitch_count` is equal to the number of pitches, or it is absent or unreadable and `pitches_may_be_missing` is false |

`Area` has `new`, `records()`, `set_record`, `remove_record`, `names()`, `places()` and `has_local_edits()`, with the same behavior.

#### From OSM

Input: the type, ID, version, position and tags of one object, the IDs of the areas that contain it, the objects of its pitches if it is a relation, and the time of the import. The license is `ODbL-1.0`.

| Object | Result |
|---|---|
| `climbing=route` or `route_bottom` | A route record |
| `climbing=route_top` | A route record with only an anchor and a place |
| `climbing=area`, `crag` or `boulder` | An area record |
| Anything else | Nothing |

| Tag | Field |
|---|---|
| `name` | `names.main` |
| `alt_name`, `old_name`, `official_name`, `loc_name`, `short_name`, `name:*` | `names.others`. A `name:*` tag with a further part, such as `name:etymology:wikidata`, is not a name. |
| `noname=yes` | `names.has_no_name` |
| `climbing:grade:<system>` with no further part | `grades`. `yds_class` is YDS, and `fb` and `fontainebleau` are Font. |
| `climbing:<style>`, where `<style>` is `sport`, `trad`, `boulder`, `toprope`, `ice`, `mixed`, `aid` or `deepwater` | `styles`, unless the value is `no`. Others, such as `climbing:speed`, stay in `original`. |
| `climbing:length` | `length` |
| `climbing:bolts`, `climbing:pitches` | `bolts`, `pitch_count`. For `climbing:bolts`, `no` is read as 0 and `yes` as "some". On a `route_top`, `climbing:bolts` is the anchor's bolt count. |
| `climbing:anchor`, `climbing:anchor:bolts`, `climbing:bolt`, `climbing:lower_off`, `climbing:chains`, `climbing:abseil_point`, `climbing:hazard:missing_anchor`, `climbing:hazard:unstable_anchor` | `anchor`, see below |
| `author` | `first_ascent` |
| `description` | `description` |
| `wikimedia_commons:path` and `wikimedia_commons:<n>:path` | `topo_lines`, with the photo from the same tag without `:path`, read with `file_name` from [From Commons](#from-commons) |

A value with several entries separated by `;` is read as one text and not split. All tags also stay in `original`.

**Anchor:** a route has an anchor if it has at least one of the anchor tags. On a `route_top`, `climbing:bolts` is one of them. `tags` contains all of them.

| Field | Rule |
|---|---|
| `kind` | "missing" if `climbing:hazard:missing_anchor=yes`, whatever the other tags say. Otherwise from `climbing:anchor`: `bolted` and `bolt` give bolted, `textile` gives sling, `tree` gives tree, `trad` gives trad gear, and any other value gives its text. Without that tag, `kind` is absent. |
| `bolt_count` | `climbing:anchor:bolts`. On a `route_top` without that tag, `climbing:bolts`. |
| `unstable` | True if `climbing:hazard:unstable_anchor=yes` |

**Place:** `what` is "start" for a point with `climbing=route` or `route_bottom`, "top" for `route_top`, and "centre" for every way, relation and area.

**Length:** `covers` is "whole route" in two cases. Every other case gives "not stated", including the length of a single pitch:

*   `climbing:pitches` is 1, and no pitches are mapped separately.
*   Pitches are mapped separately, every one has a readable length, and their sum differs from the route's length by less than 1 m. `climbing:pitches` is equal to the number of these pitches, or it is absent or unreadable and the relation has no unread line.

**Counts:** digits only. `climbing:pitches` of `0`, `yes` or `no`, and texts such as `5-6`, are unreadable.

**Pitches:** each member of the relation that is a way with `climbing=route` becomes one pitch, with its own `info`. Its number is its position among these members, starting at 1. The OSM wiki does not say that members are in climbing order, so the number is not proof of the order. Grades and length come from the tags of that way, by the rules above. Other members, such as paths, are not pitches. A member that is a way, but was not in the answer, sets `pitches_may_be_missing`. The caller must not import a way on its own if it is a pitch of a relation.

#### From OpenBeta

Input: the UUID, the parent UUID, the position, a map of text fields, and the time of the import. The map uses the names from the API. Names inside an object are joined with a dot, such as `grades.yds`. The caller makes the map from the API's answer, and in this phase the test does. The license is `CC0-1.0`.

True and false arrive as the texts `true` and `false`. Fields that are `null` are left out.

| API field | Field |
|---|---|
| `name`; for an area, `areaName` | `main` |
| `grades.yds`, `vscale`, `french`, `font`, `uiaa` | `grades`, by the rule below. Other systems stay in `original`. |
| `type.trad`, `sport`, `alpine`, `snow`, `ice`, `mixed`, `aid` | The style with the same name |
| `type.bouldering`, `tr`, `deepwatersolo` | `boulder`, `top rope`, `deep water` |
| `metadata.leaf`, `metadata.isBoulder` | The area kind, by the rule below |
| `fa` | `first_ascent` |
| `safety`, for example `PG13` or `X` | `safety` |
| `content.description` | `description` |
| `metadata.leftRightIndex` | The order along the wall |
| `length` | `length`, by the [Length rules](#length-rules). `covers` is "not stated". |
| `boltsCount` | `bolts` |
| `pitches` | Not read, because it was empty for every climb that we looked at. It stays in `original`. |

Step 6 [imports from the API](phase-1b-openbeta-import.md), so these names are right.

*   **Not recorded:** empty text, `-1`, `UNSPECIFIED`, and a first ascent of `unknown`, in upper or lower case. They stay in `original`.
*   **Grades:** the `yds` field is read as a V grade if it starts with `V` or `v`. The same grade in `vscale` is not added twice. If there is a YDS or V grade, the French, Font and UIAA fields are ignored, for the reason in [Reading grades](#reading-grades).
*   **Place:** for a climb, `what` is "its area", because OpenBeta gives a climb the position of its area. For an area, it is "centre".
*   **Order:** kept if it is 0 or more, and not `999999`. OpenBeta writes this number if [nobody has set the order](phase-1b-openbeta-import.md#the-order-along-the-wall).
*   **Styles:** each `type` field that is true.
*   **Area kind:** boulder if `metadata.isBoulder` is true, crag if `metadata.leaf` is true, otherwise area.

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
*   **File names:** `file_name` removes `File:` from the start, replaces each `_` with a space, and removes spaces at both ends and repeated spaces. Like Commons, it makes the first letter upper case. It returns nothing if the text does not start with `File:`. Photos and topo lines both use it, so that a line finds its photo.

#### Expected results

The author checks these before step 1 is merged. File 7 contains at least the entries below. A system name in front of a result means a conversion to that system.

| System | Text | Expected |
|---|---|---|
| YDS | `5.9` | French 5b to 5c |
| YDS | `5.9+` | French 5b+ to 5c |
| YDS | `5.10` | YDS 5.10a to 5.10d |
| YDS | `5.10-` / `5.10+` | YDS 5.10a to 5.10b / 5.10c to 5.10d |
| YDS | `5.10a/b`, `5.10d/11a` | YDS 5.10a to 5.10b, 5.10d to 5.11a |
| YDS | `5.12A` | The same as `5.12a`: UIAA 8+ |
| YDS | `5.0` | French 1a to 1c+ |
| YDS | `4th`, `Easy 5th`, `V2` | Unreadable |
| V | `V3` | Font 5C+ to 6A+, and no French grade |
| V | `V2-3`, `V2 - 3`, `V3/V4`, `V7/8` | V2 to V3, V2 to V3, V3 to V4, V7 to V8 |
| V | `V1/2`, `V1-2` | V1 to V2, not V1 to V12 |
| V | `V-easy` | VB- to VB+ |
| YDS | `5.10/11` | 5.10a to 5.11d |
| French | `6`, `6-`, `6+` | 6a to 6c+, 6a to 6b, 6b+ to 6c+ |
| V | `V?`, `V32` | Unreadable |
| Font | `5`, `5+` | V scale V1 to V3, V scale V2 to V3 |
| Font | `6A/6B` | V scale V3 to V4 |
| French | `7a+/b` | YDS 5.11d to 5.12b |
| French | `5c?` | 5c, uncertain |
| French | `7B` | The same as `7b` |
| Font | `6a` | The same as `6A` |
| French | `?`, `progetto/WIP`, `4b/4a` | Unreadable |
| UIAA | `6+/7-` | YDS 5.10a to 5.10b |
| UIAA | `3+`, `4-` | French 3b+ to 3c+, French 4a |
| UIAA | `III`, `2/1` | Unreadable |

| Length | Expected |
|---|---|
| `20`, `24.3` | 20 m, 24.3 m, unit not stated |
| `20m`, `20 m` | 20 m, unit stated |
| `50 ft`, `50'` | 15.24 m, unit stated |
| `0`, `0.0`, `-1`, `+5`, `.5`, `1e3`, `inf`, `NaN`, `24,3`, `20M`, `10 m 1 exp`, empty text | Unreadable |

| Topo line | Expected |
|---|---|
| `0.40,0.2B:\|0.3,0.4whatever🙂\|0.5,0.6A` | 3 points: a bolt with a dotted segment after it, an unknown marker, an anchor. Written back unchanged. |
| The same, with point 2 (counted from 0) moved to 0.12345, 2 | `0.40,0.2B:\|0.3,0.4whatever🙂\|0.123,1A` |
| `0.176,1.001\|0.27,0.581B` | Read and written back unchanged |
| `File:ABOAG.jpg`, `0.1`, `0.1,0.2\|`, empty text | Unreadable |

#### Format of the expected results

Each file in `fixtures/expected/` is a list of entries such as these:

```json
{ "system": "yds", "text": "5.9", "uncertain": false,
  "convert": { "yds": ["5.9", "5.9"], "french": ["5b", "5c"], "font": null } }
{ "system": "yds", "text": "4th", "unreadable": true }

{ "text": "50 ft", "metres": 15.24, "unit_stated": true, "convert": { "m": 15.2, "ft": null } }
{ "text": "inf", "unreadable": true }

{ "text": "0.1,0.2B:|0.3,0.4",
  "points": [ { "x": 0.1, "y": 0.2, "marker": "B", "dotted": true },
              { "x": 0.3, "y": 0.4, "marker": "", "dotted": false } ],
  "move": { "index": 1, "x": 0.12345, "y": 2, "result": "0.1,0.2B:|0.123,1" } }
{ "text": "0.1", "unreadable": true }
```

`null` means that there is no conversion. `move` is optional. Metres must match to 0.000001. Every readable topo line must also be written back unchanged.

#### Real records

OSM records come from the Overpass API by ID, with `out meta center`. `user`, `uid` and `changeset` are then removed. OpenBeta records come from its GraphQL API, and photos from the Commons API. Data can change after this design was written, so the tests check the saved files, not these descriptions.

Contains information from [OpenStreetMap](https://www.openstreetmap.org/copyright), © OpenStreetMap contributors, under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). OpenBeta data is under [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

| File | Records | What it tests |
|---|---|---|
| `osm/red-river-gorge.json` and `openbeta/red-river-gorge.json` | Golden Snow Cone (node 7123582791, climb `91a8acd6-ef35-56a7-9b9a-63e1b222ebf3`), Sams Boy Toy (7123582586, `882873c6-9575-57e0-b3b0-bc694cff2e36`), Barren Gold (7123582489, `9b2090aa-4edb-5013-ba04-2f61e54bb661`), Alpha Dog (7116988891, `2aba95d4-cac5-5f29-8305-a5d702f4f7ca`), Hot September (node 7313037216), the OSM crags that contain them, and the OpenBeta area "Bear's Den, The" (`dfaefd99-8fd5-574c-b8ba-f870ad066e53`) with its parents | CUJ 1, see the values below |
| `openbeta/red-river-gorge.json` | Perfect Puzzle (`f53a506f-01c3-5e80-b216-f6e15c4f5d1d`), Old People Are Awesome (`75bcab84-0d27-5299-a1be-3987338b8ab7`) | Perfect Puzzle: `V2` in the YDS field gives one V grade, and Font `5+` is ignored. Old People Are Awesome: safety `R`. |
| `osm/quebec.json` | Fantasme (relation 22983527) and Trad Sale (22983531) with their pitches, Dolní leb (node 5312859811), L'Envoutée (5314022511), node 5314022506, Père Maillot pardonnez-nous (6506335143) | Fantasme: pitches of 30 m (way 1592390282) and 15 m (way 1592390281), longest 30 m, and "whole route" because the sum is 45 m. Trad Sale: 5 pitches without a length, so no longest pitch. Dolní leb: length `0` is unreadable. L'Envoutée: second name "Yukon BC". Node 5314022506: no name. Père Maillot: CUJ 2, 50 m with "not stated". |
| `osm/single-cases.json` | Nodes 14453950784 (`50 ft`), 11570532444 (two lines, both dotted, Czechia), 11691593341 (a coordinate of 1.001, Czechia), 13894159167 (Saxon `VI` and UIAA `6`, Czechia), 10937117028 (a `route_top` with a bolted anchor and 2 bolts), 408401001 (a memorial, which gives no record), way 867765399 (a crag with two parents), way 523596925 (YDS grade `4`) | One case each |
| `commons/photos.json` | The photos of node 11570532444 | Author, license, size and upload time |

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

### Verification Plan

| Check | How | Expected result |
|---|---|---|
| Rust | `npm run check:rust` | Formatting, clippy for both targets and all tests pass |
| Both builds agree | `npm run wasm`, then `npm run test:wasm` | All entries of file 7 pass in WASM |
| Coverage | `npm run coverage:rust` | At least 90% of the lines in `grade.rs`, `length.rs` and `topo.rs` |
| The app still works | `npm run lint`, `npm test`, `npm run build`, `npm run test:e2e` | All pass. The page still shows the version. |
| Phone | `npm run build`, then `npm run android:run` with a phone | The page shows the version and commit. Phase 0a asks for this check at the end of Phase 0. |
| Package size | The output of `npm run wasm` | At most 130 KB, uncompressed. The prototype was 86 KB. If it is larger, find out why before merging. |
| A fault is found | On a test branch, change the rules so that `5.10-` gives only 5.10a. Run `npm run check:rust`, then `npm run wasm` and `npm run test:wasm`. | The Rust tests and `test:wasm` both fail |
| Coverage check works | During step 3, on a test branch, remove the tests for grades, including the random texts | `coverage:rust` fails |
| Clippy rejects `unwrap` | On a test branch, add an `unwrap()` to `grade.rs` | `check:rust` fails |
| Server has no extra dependencies | `cargo tree -p beta-server -e normal` | Only `beta-server` and `beta-core` |
| Licenses | Run the `licensing-reviewer` agent on files 1, 2, 22 and 23 | No open problems |
| Tool updates | Check the pinned tools for new versions, as [Phase 0a](phase-0a-skeleton-wasm-ci.md#risks--mitigations) requires at the start of each phase | Done before step 1, in a separate change |

The rows that use a test branch are done once, by hand, and are not merged.

**Not tested before this design:** the coverage command, the clippy rules inside this repo, and the record types as described here. The grade, length and topo rules, the clippy rules, and the classes for grades and topo lines were tried in throwaway crates. The exact form of the rules in this version was tried only for grades.

--------------------------------------------------------------------------------

<!-- Provenance: Indicates initial structural drafting via EGM. -->

*Drafted with EGM*
