import { DatePipe } from '@angular/common';
import { Component, LOCALE_ID, computed, inject, input } from '@angular/core';
import { Anchor, ClimbRecord, Length } from '../core/api-types';
import { Server } from '../core/server';
import { Attribution } from '../shared/attribution';
import { Icon } from '../shared/icon';
import {
  ANCHOR_KINDS,
  PLACES,
  SAFETY,
  STYLES,
  countText,
  hazardText,
  isDangerous,
  label,
  lengthText,
  objectName,
  sourceNames,
} from '../shared/labels';
import { LoadState } from '../shared/load-state';
import { PageHeading } from '../shared/page-heading';
import { PathNav } from '../shared/path-nav';
import { Sources } from '../shared/sources';
import { Warnings, goneWarning } from '../shared/warnings';

/** One value of a fact, as the page shows it. */
interface Value {
  readonly text: string;
  /** Lengths and anchors, until someone can confirm them. */
  readonly isUnconfirmed: boolean;
  readonly notes: readonly string[];
  /** Empty if no source says anything. */
  readonly sources: string;
}

const UNKNOWN: Value = { text: 'Unknown', isUnconfirmed: false, notes: [], sources: '' };

@Component({
  selector: 'app-climb',
  imports: [Attribution, DatePipe, Icon, LoadState, PageHeading, PathNav, Sources, Warnings],
  templateUrl: './climb.html',
  styleUrl: './climb.scss',
})
export class Climb {
  /** From the address of the page. */
  readonly id = input.required<string>();

  private readonly locale = inject(LOCALE_ID);
  protected readonly resource = inject(Server).climb(this.id);
  protected readonly answer = computed(() =>
    this.resource.hasValue() ? this.resource.value() : undefined,
  );
  private readonly records = computed(() => this.answer()?.route.records ?? []);

  protected readonly warnings = computed(() => {
    const records = this.records();
    const pitches = records.flatMap((record) => record.pitches);
    const safety = records.flatMap(({ safety }) =>
      safety && isDangerous(safety) ? [label(SAFETY, safety)] : [],
    );
    const texts = [
      ...goneWarning('climb', records, this.locale),
      ...(this.answer()?.route.may_be_closed ? ['May be closed: a name says "closed"'] : []),
      ...records.flatMap((record) => record.hazards.map(hazardText)),
      ...pitches.flatMap((pitch) =>
        pitch.hazards.map((hazard) => `Pitch ${pitch.number}: ${hazardText(hazard)}`),
      ),
      ...safety,
    ];
    return [...new Set(texts)];
  });

  /** Without the facts that are left out because nothing is recorded. */
  protected readonly facts = computed(() => {
    const records = this.records();
    const orUnknown = (values: Value[]) => (values.length ? values : [UNKNOWN]);
    const facts: { label: string; values: Value[] }[] = [
      { label: 'Type', values: sameTexts(records, styles) },
      { label: 'Length', values: lengths(records) },
      {
        label: 'Bolts',
        values: orUnknown(sameTexts(records, ({ bolts }) => bolts && countText(bolts))),
      },
      { label: 'Anchor', values: orUnknown(anchors(records)) },
      {
        label: 'Number of pitches',
        values: sameTexts(records, ({ pitch_count }) => pitch_count && countText(pitch_count)),
      },
      {
        label: 'Safety rating',
        values: sameTexts(records, ({ safety }) => safety && label(SAFETY, safety)),
      },
      { label: 'First ascent', values: sameTexts(records, (record) => record.first_ascent) },
      { label: 'Description', values: sameTexts(records, (record) => record.description) },
      { label: 'Position', values: positions(records) },
    ];
    return facts.filter((fact) => fact.values.length);
  });

  /** The pitches of each record that describes them one by one, or that could miss one. */
  protected readonly pitchLists = computed(() => {
    const records = this.records().filter(
      (record) => record.pitches.length || record.pitches_may_be_missing,
    );
    return records.map((record) => ({
      source: record.source,
      mayBeMissing: record.pitches_may_be_missing,
      pitches: record.pitches.map((pitch) => ({
        number: pitch.number,
        grades: pitch.grades.map((grade) => grade.text).join(', '),
        length: pitch.length ? length(pitch.length, record.source, true) : UNKNOWN,
        hazards: pitch.hazards.map(hazardText),
        // Its own object, so that a reader can check a hazard there.
        object: pitch.source && { name: objectName(pitch.source), url: pitch.source_url },
        syncedAt: pitch.synced_at,
      })),
    }));
  });

  protected readonly sourceNames = sourceNames;
}

function styles(record: ClimbRecord): string {
  return record.styles.map((style) => label(STYLES, style)).join(', ');
}

/** Each text once, with all its sources. Records without a text are left out. */
function sameTexts(
  records: readonly ClimbRecord[],
  read: (record: ClimbRecord) => string | null,
): Value[] {
  const sources = new Map<string, string[]>();
  for (const record of records) {
    const text = read(record);
    if (text) sources.set(text, [...(sources.get(text) ?? []), record.source]);
  }
  return [...sources].map(([text, sources]) => {
    return { text, isUnconfirmed: false, notes: [], sources: sourceNames(sources) };
  });
}

function lengths(records: readonly ClimbRecord[]): Value[] {
  const whole = records.flatMap((record) =>
    record.length ? [length(record.length, record.source, false)] : [],
  );
  const longest = records.flatMap((record): Value[] => {
    if (record.longest_pitch === null) return [];
    // It can come from feet.
    const metres = Math.round(record.longest_pitch * 10) / 10;
    const text = `Longest pitch: ${metres} m`;
    return [{ text, isUnconfirmed: true, notes: [], sources: sourceNames([record.source]) }];
  });
  return [...(whole.length ? whole : [UNKNOWN]), ...longest];
}

function length(length: Length, source: string, isPitch: boolean): Value {
  const isKnown = length.metres !== null;
  const notes: string[] = [];
  if (!isKnown) notes.push(`The source says "${length.text}".`);
  if (isKnown && !length.unit_stated) {
    notes.push('The source gives no unit. Metres are assumed.');
  }
  if (isKnown && !isPitch && length.covers !== 'whole_route') {
    notes.push('It may be the length of one pitch, and not of the whole climb.');
  }
  const text = lengthText(length);
  return { text, isUnconfirmed: isKnown, notes, sources: sourceNames([source]) };
}

function anchors(records: readonly ClimbRecord[]): Value[] {
  return records.flatMap((record) => (record.anchor ? [anchor(record.anchor, record.source)] : []));
}

function anchor(anchor: Anchor, source: string): Value {
  const notes = Object.entries(anchor.tags).map(([key, value]) => `${key}=${value}`);
  if (anchor.unstable) notes.unshift('The source says that the anchor is in poor condition');
  if (anchor.bolt_count) notes.unshift(`Bolts: ${countText(anchor.bolt_count)}`);
  const text = anchor.kind === null ? 'Kind not stated' : label(ANCHOR_KINDS, anchor.kind);
  return { text, isUnconfirmed: true, notes, sources: sourceNames([source]) };
}

function positions(records: readonly ClimbRecord[]): Value[] {
  return records.flatMap(({ place, source }): Value[] => {
    if (!place) return [];
    const text = `${place.latitude.toFixed(5)}, ${place.longitude.toFixed(5)}`;
    const notes = [label(PLACES, place.what)];
    return [{ text, isUnconfirmed: false, notes, sources: sourceNames([source]) }];
  });
}
