import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import climbFile from '../../../../fixtures/api/climb.json';
import { Anchor, ClimbAnswer, ClimbDetails, ClimbRecord, Length } from '../core/api-types';
import { keepAnswers } from '../core/server';
import { Climb } from './climb';

const long: ClimbAnswer = climbFile;
const [osm, openbeta] = long.route.records;

/** A record without any value. */
const EMPTY: ClimbRecord = {
  ...openbeta,
  grades: [],
  styles: [],
  first_ascent: null,
  safety: null,
  description: null,
  place: null,
};

async function open(answer: ClimbAnswer) {
  TestBed.configureTestingModule({
    providers: [
      provideRouter([]),
      provideHttpClient(withInterceptors([keepAnswers])),
      provideHttpClientTesting(),
    ],
  });
  const fixture = TestBed.createComponent(Climb);
  fixture.componentRef.setInput('id', answer.route.id);
  TestBed.tick();
  const http = TestBed.inject(HttpTestingController);
  const request = http.expectOne(`http://127.0.0.1:3000/v1/routes/${answer.route.id}`);
  return { fixture, http, request, page: fixture.nativeElement as HTMLElement };
}

/** "Long" with these fields. */
async function render(route: Partial<ClimbDetails> = {}) {
  const answer = { ...long, route: { ...long.route, ...route } };
  const { fixture, request, page } = await open(answer);
  request.flush(answer);
  await fixture.whenStable();
  return page;
}

/** One record, which is empty except for these fields. */
const renderRecord = (record: Partial<ClimbRecord>) =>
  render({ records: [{ ...EMPTY, ...record }], paths: [], grades: [], grades_conflict: false });

/** The text as a reader sees it: with a space between two elements. */
function clean(element?: Element | null): string {
  if (!element) return '';
  const nodes = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  const texts: string[] = [];
  while (nodes.nextNode()) texts.push(nodes.currentNode.textContent ?? '');
  return texts.join(' ').replace(/\s+/g, ' ').replaceAll(' ,', ',').trim();
}

function fact(page: HTMLElement, label: string) {
  const facts = [...page.querySelectorAll('.fact')];
  const found = facts.find((fact) => clean(fact.querySelector('dt')) === label);
  return found && [...found.querySelectorAll('dd')].map(clean);
}

const warnings = (page: HTMLElement) => [...page.querySelectorAll('app-warnings li')].map(clean);

describe('Climb', () => {
  it('has all warnings in their order', async () => {
    const page = await render();
    expect(page.querySelector('h1')?.textContent).toBe('Long');
    expect(warnings(page)).toEqual([
      'May be closed: a name says "closed"',
      'Long runout (8): large distance between protection',
      'Anchor in poor condition',
      'Pitch 2: Missing anchor',
      'R: poor protection, a long fall with injuries is possible',
    ]);
    // A real danger is never red.
    expect(page.querySelectorAll('app-warnings .danger')).toHaveLength(0);
  });

  it('has all grades with their sources, and says that they disagree', async () => {
    const page = await render();
    const text = clean(page);
    expect(text).toContain('5.9, OpenStreetMap');
    expect(text).toContain('5.7, OpenBeta');
    expect(text).toContain('The recorded grades disagree.');
  });

  it('names both sources of the same grade', async () => {
    const grade = { ...long.route.grades[0], sources: [osm.source, openbeta.source] };
    const page = await render({ grades: [grade], grades_conflict: false });
    expect(clean(page)).toContain('5.9, OpenStreetMap and OpenBeta');
    expect(clean(page)).not.toContain('disagree');
  });

  it('shows each fact with its source', async () => {
    const page = await render();
    expect(fact(page, 'Type')).toEqual(['Sport OpenBeta']);
    expect(fact(page, 'Bolts')).toEqual(['8 OpenStreetMap']);
    expect(fact(page, 'First ascent')).toEqual(['Somebody, 1999 OpenBeta']);
    expect(fact(page, 'Description')).toEqual(['Follow the crack. Then go left. OpenBeta']);
    expect(fact(page, 'Position')).toEqual([
      '37.70030, -83.70050 Centre OpenStreetMap',
      '37.70040, -83.70040 Position of the crag, not of the climb OpenBeta',
    ]);
    expect(page.querySelectorAll('app-sources li')).toHaveLength(2);
    expect(page.querySelector('app-attribution')).not.toBeNull();
  });

  it('shows both values if two records differ, and the same value once', async () => {
    const count = (value: number) => ({ text: String(value), kind: 'number', value });
    const records = [
      { ...osm, bolts: count(8), pitch_count: count(2) },
      { ...openbeta, bolts: count(9), pitch_count: count(2) },
    ];
    const page = await render({ records });
    expect(fact(page, 'Bolts')).toEqual(['8 OpenStreetMap', '9 OpenBeta']);
    expect(fact(page, 'Number of pitches')).toEqual(['2 OpenStreetMap and OpenBeta']);
  });

  it('says what is unknown, without the red mark, and leaves out the rest', async () => {
    const page = await renderRecord({});
    const labels = [...page.querySelectorAll('dt')].map(clean);
    expect(labels).toEqual(['Length', 'Bolts', 'Anchor']);
    for (const label of labels) expect(fact(page, String(label))).toEqual(['Unknown']);
    expect(page.querySelectorAll('.danger')).toHaveLength(0);
    expect(clean(page)).toContain('No grade');
    expect(clean(page)).not.toMatch(/hazard/i);
    expect(clean(page)).not.toContain('Pitches');
  });

  const NO_UNIT = 'The source gives no unit. Metres are assumed.';
  const ONE_PITCH = 'It may be the length of one pitch, and not of the whole climb.';

  it.each<[string, Partial<Length>, string]>([
    ['30', { metres: 30 }, `30 m Not confirmed ${NO_UNIT} ${ONE_PITCH} OpenBeta`],
    ['30', { metres: 30, covers: 'whole_route' }, `30 m Not confirmed ${NO_UNIT} OpenBeta`],
    ['50 ft', { metres: 15.24, unit_stated: true }, `50 ft Not confirmed ${ONE_PITCH} OpenBeta`],
    [
      '30 m',
      { metres: 30, unit_stated: true, covers: 'whole_route' },
      '30 m Not confirmed OpenBeta',
    ],
    ['0', {}, 'Unknown The source says "0". OpenBeta'],
  ])('shows the length %s with %o', async (text, more, expected) => {
    const length = { text, metres: null, unit_stated: false, covers: 'not_stated', ...more };
    const page = await renderRecord({ length });
    expect(fact(page, 'Length')).toEqual([expected]);
    expect(clean(page)).not.toMatch(/\b0 m\b/);
  });

  it('shows the longest pitch, also without a length of the climb', async () => {
    const page = await renderRecord({ longest_pitch: 30.48 });
    expect(fact(page, 'Length')).toEqual([
      'Unknown',
      'Longest pitch: 30.5 m Not confirmed OpenBeta',
    ]);
  });

  it.each<[Partial<Anchor>, string]>([
    [{ kind: 'bolted' }, 'Bolted Not confirmed'],
    [{ kind: 'sling' }, 'Sling Not confirmed'],
    [{ kind: 'tree' }, 'Tree Not confirmed'],
    [{ kind: 'trad_gear' }, 'Trad gear Not confirmed'],
    [{ kind: 'missing' }, 'The source says that there is no anchor Not confirmed'],
    [{ kind: 'other' }, 'Described by its tags Not confirmed'],
    [{ kind: 'glue_in' }, 'glue in Not confirmed'],
    [{ kind: null }, 'Kind not stated Not confirmed'],
    [
      { kind: 'bolted', bolt_count: { text: '2', kind: 'number', value: 2 }, unstable: true },
      'Bolted Not confirmed Bolts: 2 The source says that the anchor is in poor condition',
    ],
  ])('shows the anchor %o with all its tags', async (more, expected) => {
    const tags = { 'climbing:anchor': 'x', 'climbing:chains': 'yes' };
    const anchor = { kind: null, bolt_count: null, unstable: false, tags, ...more };
    const page = await renderRecord({ anchor });
    expect(fact(page, 'Anchor')).toEqual([
      `${expected} climbing:anchor=x climbing:chains=yes OpenBeta`,
    ]);
  });

  it('shows pitches with their length and hazards', async () => {
    const page = await render();
    const pitches = [...page.querySelectorAll('.pitch')];
    expect(pitches.map(clean)).toEqual([
      expect.stringMatching(
        /^Pitch 1 No grade Length: Unknown The source says "zero"\. OpenStreetMap way 12, last sync /,
      ),
      expect.stringContaining(
        `Length: 30 m Not confirmed ${NO_UNIT} Missing anchor OpenStreetMap way 11`,
      ),
    ]);
    // `clean` adds spaces, so this is the text without it.
    expect(pitches[0].textContent).toMatch(/OpenStreetMap way 12, last sync \w/);
    // Each pitch has an object of its own.
    expect(pitches.map((pitch) => pitch.querySelector('a')?.href)).toEqual(
      osm.pitches.map((pitch) => pitch.source_url),
    );
    expect(clean(page)).not.toContain('may be missing');
  });

  it('says that a pitch may be missing', async () => {
    const own = { source: null, source_url: null, synced_at: null };
    const pitch = {
      ...osm.pitches[0],
      ...own,
      length: null,
      grades: [...osm.grades, openbeta.grades[0]],
    };
    const page = await renderRecord({ pitches: [pitch], pitches_may_be_missing: true });
    expect(clean(page.querySelector('.pitch'))).toBe('Pitch 1 5.9, 5.7 Length: Unknown');
    expect(clean(page)).toContain('A pitch may be missing here.');
  });

  it('says that all sources dropped the climb, before anything else', async () => {
    const records = [
      { ...osm, missing_since: '2026-02-01T12:00:00Z' },
      { ...openbeta, missing_since: '2026-03-01T12:00:00Z' },
    ];
    const page = await render({ records, paths: [] });
    expect(warnings(page)).toHaveLength(6);
    expect(warnings(page)[0]).toMatch(/^No source has this climb any more, since Mar 1, 2026/);
    expect(clean(page.querySelector('app-path-nav'))).toBe('Go to the start');
  });

  it.each([
    ['PG', 'PG: adequate protection, falls are not long', 0],
    ['X', 'X: little or no protection, a fall can be fatal', 1],
    ['PG-13', 'PG-13', 0],
  ])('explains the rating %s', async (safety, text, count) => {
    const page = await render({ may_be_closed: false, records: [{ ...EMPTY, safety }] });
    expect(fact(page, 'Safety rating')).toEqual([`${text} OpenBeta`]);
    expect(warnings(page)).toHaveLength(count);
  });

  it('shows text from the sources as text, also if it is unknown', async () => {
    const name = '<script>alert(1)</script>';
    const hazards = [{ kind: 'falling_ice', text: 'yes' }];
    const record = { ...EMPTY, styles: ['via_ferrata'], description: '<b>bold</b>', hazards };
    const page = await render({ name, may_be_closed: false, records: [record] });
    expect(page.querySelector('h1')?.textContent).toBe(name);
    expect(page.querySelector('script, b')).toBeNull();
    expect(fact(page, 'Description')).toEqual(['<b>bold</b> OpenBeta']);
    expect(fact(page, 'Type')).toEqual(['via ferrata OpenBeta']);
    expect(warnings(page)).toEqual(['falling ice']);
  });

  it('has a stand-in for a missing name', async () => {
    const page = await render({ name: null, other_names: [] });
    expect(page.querySelector('h1.stand-in')?.textContent).toBe('Unnamed climb');
    expect(clean(page)).not.toContain('Also called');
  });

  it('shows the page after trying again', async () => {
    const { fixture, http, request, page } = await open(long);
    request.error(new ProgressEvent('error'));
    await fixture.whenStable();
    expect(page.querySelector('h1')?.textContent).toBe("Can't reach the server");
    page.querySelector('button')?.click();
    TestBed.tick();
    http.expectOne(request.request.url).flush(long);
    await fixture.whenStable();
    expect(page.querySelector('h1')?.textContent).toBe('Long');
  });
});
