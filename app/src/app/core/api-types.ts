/**
 * The answers of the read API, with its names. The format is described in
 * docs/designs/phase-1c-read-api.md and phase-1d-area-and-climb-screens.md.
 *
 * Fixed texts, such as the kind of an anchor, are `string`: the server can be newer than the app.
 * `null` means that the source says nothing.
 */

export interface AreasAnswer extends Answer {
  /** The ID of the area that the app opens first. */
  readonly start: string | null;
  readonly areas: readonly AreaEntry[];
}

export interface AreaAnswer extends Answer {
  readonly area: AreaDetails;
}

export interface ClimbAnswer extends Answer {
  readonly route: ClimbDetails;
}

export interface Answer {
  readonly license: License;
  readonly attribution: readonly Credit[];
}

export interface License {
  readonly name: string;
  readonly url: string;
}

export interface Credit {
  readonly text: string;
  readonly url: string;
}

export interface AreaDetails {
  readonly id: string;
  readonly name: string | null;
  readonly other_names: readonly string[];
  /** `null` if no area contains it, for example because all its objects are gone. */
  readonly is_placed: boolean | null;
  readonly paths: readonly (readonly PathStep[])[];
  readonly records: readonly AreaRecord[];
  readonly areas: readonly AreaEntry[];
  readonly routes: readonly ClimbEntry[];
}

export interface ClimbDetails {
  readonly id: string;
  readonly name: string | null;
  readonly other_names: readonly string[];
  readonly is_placed: boolean | null;
  readonly paths: readonly (readonly PathStep[])[];
  readonly grades: readonly ListedGrade[];
  readonly grades_conflict: boolean;
  readonly may_be_closed: boolean;
  readonly records: readonly ClimbRecord[];
}

/** An area in a path. */
export interface PathStep {
  readonly id: string;
  readonly name: string | null;
  readonly is_placed: boolean;
  readonly has_hazards: boolean;
}

/** An area in a list. */
export interface AreaEntry {
  readonly id: string;
  readonly name: string | null;
  readonly other_names: readonly string[];
  readonly kind: string | null;
  readonly place: Place | null;
  readonly is_placed: boolean;
  /** At any depth. */
  readonly climb_count: number;
  /** Names. Empty if the area is placed. */
  readonly first_climbs: readonly string[];
  /** Of the area itself. */
  readonly has_hazards: boolean;
}

/** A climb in a list. */
export interface ClimbEntry {
  readonly id: string;
  readonly name: string | null;
  readonly other_names: readonly string[];
  readonly grade: Grade | null;
  readonly has_other_grades: boolean;
  readonly safety: Safety | null;
  readonly styles: readonly string[];
  readonly wall_order: number | null;
  readonly is_placed: boolean;
  readonly may_be_closed: boolean;
  /** Also of its pitches. */
  readonly has_hazards: boolean;
}

/** What the records of areas and climbs share. */
export interface SourceRecord {
  /** Such as `osm/node/1`. */
  readonly source: string;
  readonly source_url: string | null;
  readonly license: string;
  readonly version: string | null;
  readonly synced_at: string;
  readonly missing_since: string | null;
  readonly names: Names;
}

export interface AreaRecord extends SourceRecord {
  readonly kind: string;
  readonly place: Place | null;
  readonly description: string | null;
  readonly hazards: readonly Hazard[];
}

export interface ClimbRecord extends SourceRecord {
  readonly grades: readonly Grade[];
  readonly styles: readonly string[];
  readonly length: Length | null;
  readonly bolts: Count | null;
  readonly pitch_count: Count | null;
  readonly pitches: readonly Pitch[];
  readonly pitches_may_be_missing: boolean;
  /** In metres. */
  readonly longest_pitch: number | null;
  readonly anchor: Anchor | null;
  readonly first_ascent: string | null;
  readonly safety: Safety | null;
  readonly description: string | null;
  readonly place: Place | null;
  readonly hazards: readonly Hazard[];
}

export interface Names {
  readonly main: string | null;
  readonly others: readonly string[];
  readonly has_no_name: boolean;
}

export interface Grade {
  readonly system: string;
  readonly text: string;
  readonly is_readable: boolean;
  readonly uncertain: boolean;
}

export interface ListedGrade extends Grade {
  readonly sources: readonly string[];
}

export interface Length {
  readonly text: string;
  /** `null` if the text can't be read. */
  readonly metres: number | null;
  readonly unit_stated: boolean;
  readonly covers: string;
}

export interface Count {
  readonly text: string;
  readonly kind: string;
  /** Only for the kind `number`. */
  readonly value: number | null;
}

export interface Pitch {
  readonly number: number;
  readonly grades: readonly Grade[];
  readonly length: Length | null;
  readonly hazards: readonly Hazard[];
  /** This and the next fields are `null` if the pitch has no object of its own. */
  readonly source: string | null;
  readonly source_url: string | null;
  readonly version: string | null;
  readonly synced_at: string | null;
  readonly missing_since: string | null;
}

export interface Anchor {
  readonly tags: Readonly<Record<string, string>>;
  readonly kind: string | null;
  readonly bolt_count: Count | null;
  readonly unstable: boolean;
}

export interface Place {
  readonly latitude: number;
  readonly longitude: number;
  readonly what: string;
}

export interface Safety {
  /** Such as `PG13`. */
  readonly text: string;
  /** A fall can cause injuries or death. `false` is no promise that the climb is safe. */
  readonly is_dangerous: boolean;
}

export interface Hazard {
  /** The last part of the OSM tag, such as `long_runout`. */
  readonly kind: string;
  /** `yes`, or another text such as a number of metres. */
  readonly text: string;
}
