import { fakeMissing } from '../testing';
import {
  ANCHOR_KINDS,
  GRADE_SYSTEMS,
  HAZARDS,
  MARKERS,
  PLACES,
  SAFETY,
  SOURCES,
  STYLES,
  climbCount,
  endOfList,
  resultCount,
  showAllText,
  countText,
  filesText,
  hazardText,
  label,
  lengthText,
  missingText,
  objectName,
  sizeText,
  sourceNames,
} from './labels';

describe('labels', () => {
  // The lists of docs/designs/phase-1c-read-api.md, phase-1d-area-and-climb-screens.md and
  // phase-1f-topo-viewer.md. A misspelled text would compile.
  it.each([
    ['styles', STYLES, 'sport trad boulder top_rope alpine ice mixed aid deep_water snow'],
    ['grade systems', GRADE_SYSTEMS, 'yds hueco french font uiaa'],
    ['anchors', ANCHOR_KINDS, 'bolted sling tree trad_gear missing other'],
    ['markers', MARKERS, 'bolt anchor piton sling unfinished'],
    ['places', PLACES, 'start top centre its_area'],
    ['sources', SOURCES, 'osm openbeta'],
    ['safety ratings', SAFETY, 'PG PG13 R X'],
    [
      'hazards',
      HAZARDS,
      'animal_nest bad_protection death_fall_zone dirty_rock first_bolt_high highball ' +
        'long_runout loose_rock missing_anchor rockfall_zone slippery_rock unstable_anchor ' +
        'vegetation wet',
    ],
  ])('has a label for all %s', (_, labels: ReadonlyMap<string, unknown>, texts) => {
    expect([...labels.keys()]).toEqual(texts.split(' '));
  });

  it('shows an unknown text as it is', () => {
    expect(label(STYLES, 'via_ferrata')).toBe('via ferrata');
    expect(label(ANCHOR_KINDS, 'glue_in')).toBe('glue in');
    expect(label(STYLES, 'constructor')).toBe('constructor');
    expect(label(SAFETY, 'PG-13')).toBe('PG-13');
  });

  it('names a hazard with its value', () => {
    expect(hazardText({ kind: 'long_runout', text: 'yes' })).toBe(
      'Long runout: large distance between protection',
    );
    expect(hazardText({ kind: 'long_runout', text: '8' })).toBe(
      'Long runout (8): large distance between protection',
    );
    expect(hazardText({ kind: 'missing_anchor', text: 'yes' })).toBe('Missing anchor');
    expect(hazardText({ kind: 'falling_ice', text: 'yes' })).toBe('falling ice');
    expect(hazardText({ kind: 'falling_ice', text: 'in_spring' })).toBe('falling ice (in_spring)');
  });

  it('names each source once', () => {
    expect(sourceNames(['osm/node/1'])).toBe('OpenStreetMap');
    expect(sourceNames(['osm/way/1', 'osm/node/1', 'openbeta/climb/x'])).toBe(
      'OpenStreetMap and OpenBeta',
    );
  });

  it('names an object of a source', () => {
    expect(objectName('osm/way/11')).toBe('OpenStreetMap way 11');
    expect(objectName('openbeta/climb/x')).toBe('OpenBeta climb');
  });

  it('counts bolts', () => {
    expect(countText({ text: '8', kind: 'number', value: 8 })).toBe('8');
    expect(countText({ text: 'no', kind: 'number', value: 0 })).toBe('None');
    expect(countText({ text: 'yes', kind: 'some', value: null })).toBe('Yes, number not stated');
    expect(countText({ text: 'a few', kind: 'unreadable', value: null })).toBe('a few');
    expect(countText({ text: 'x', kind: 'from_a_newer_server', value: null })).toBe('x');
  });

  it('shows a length in the unit of the source, or in metres', () => {
    const length = { covers: 'not_stated' };
    expect(lengthText({ ...length, text: '30', metres: 30, unit_stated: false })).toBe('30 m');
    expect(lengthText({ ...length, text: '50 ft', metres: 15.24, unit_stated: true })).toBe(
      '50 ft',
    );
    expect(lengthText({ ...length, text: '0', metres: null, unit_stated: false })).toBe('Unknown');
  });

  it('shows a converted length, but never for an unknown one', () => {
    const length = { covers: 'not_stated', unit_stated: false };
    const converted = { value: 98, unit: 'ft' } as const;
    expect(lengthText({ ...length, text: '30', metres: 30 }, converted)).toBe('98 ft');
    // The server decides what is unknown, also if the app has another version of the rules.
    expect(lengthText({ ...length, text: 'zero', metres: null }, converted)).toBe('Unknown');
  });

  it('shows a size in MB', () => {
    expect([7_095_507, 50_000_000, 100_000, 99_999, 0].map(sizeText)).toEqual([
      '7.1 MB',
      '50.0 MB',
      '0.1 MB',
      'less than 0.1 MB',
      'less than 0.1 MB',
    ]);
  });

  it.each([
    [0, 1, '1 photo', '1 photo is missing', undefined],
    [0, 2, '2 photos', '2 photos are missing', undefined],
    [1, 0, 'Map', 'the map is missing', 'the new map is missing'],
    [
      1,
      1,
      'Map and 1 photo',
      'the map and 1 photo are missing',
      'the new map and 1 photo are missing',
    ],
    [
      1,
      4,
      'Map and 4 photos',
      'the map and 4 photos are missing',
      'the new map and 4 photos are missing',
    ],
    [2, 0, '2 maps', '2 maps are missing', '2 new maps are missing'],
    [
      2,
      4,
      '2 maps and 4 photos',
      '2 maps and 4 photos are missing',
      '2 new maps and 4 photos are missing',
    ],
  ])('names %i maps and %i photos', (maps, photos, question, text, withOlder) => {
    expect(filesText({ maps, photos })).toBe(question);
    const missing = fakeMissing({ maps, photos });
    expect(missingText(missing)).toBe(`Download not complete: ${text}`);
    if (withOlder) {
      expect(missingText({ ...missing, hasOlderMaps: true })).toBe(
        `Download not complete: ${withOlder}`,
      );
    }
  });

  it('counts results', () => {
    expect([0, 1, 914].map(resultCount)).toEqual(['No results', '1 result', '914 results']);
    expect(showAllText(35, 35)).toBe('Show all 35');
    expect(showAllText(914, 100)).toBe('Show the first 100');
    expect(endOfList(914, 100)).toBe(
      'The first 100 of 914. Add a filter, or search in a smaller area.',
    );
  });

  it('counts climbs', () => {
    expect([0, 1, 2].map(climbCount)).toEqual(['No climbs recorded', '1 climb', '2 climbs']);
  });
});
