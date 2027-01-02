import { Count, Hazard, Length, Place } from '../core/api-types';
import { ConvertedLength } from '../core/conversion';
import type { Missing } from '../core/downloads';
import { isNoAnswer } from '../core/server';

/** English texts for the fixed texts of the API. */
type Labels = ReadonlyMap<string, string>;

export const STYLES: Labels = new Map([
  ['sport', 'Sport'],
  ['trad', 'Trad'],
  ['boulder', 'Boulder'],
  ['top_rope', 'Top rope'],
  ['alpine', 'Alpine'],
  ['ice', 'Ice'],
  ['mixed', 'Mixed'],
  ['aid', 'Aid'],
  ['deep_water', 'Deep water solo'],
  ['snow', 'Snow'],
]);

/** The systems that `beta-core` can read. A grade in any other one has its own name. */
export const GRADE_SYSTEMS: Labels = new Map([
  ['yds', 'YDS'],
  ['hueco', 'V scale'],
  ['french', 'French'],
  ['font', 'Font'],
  ['uiaa', 'UIAA'],
]);

export const ANCHOR_KINDS: Labels = new Map([
  ['bolted', 'Bolted'],
  ['sling', 'Sling'],
  ['tree', 'Tree'],
  ['trad_gear', 'Trad gear'],
  ['missing', 'The source says that there is no anchor'],
  // The page always shows the tags too.
  ['other', 'Described by its tags'],
]);

/** What is at a point of a line: the letter in its circle, and its name. */
export const MARKERS: ReadonlyMap<string, readonly [string, string]> = new Map([
  ['bolt', ['B', 'bolt']],
  ['anchor', ['A', 'anchor']],
  ['piton', ['P', 'piton']],
  ['sling', ['S', 'sling']],
  ['unfinished', ['U', 'unfinished']],
]);

/** What a position is. */
export const PLACES: Labels = new Map([
  ['start', 'Start'],
  ['top', 'Top'],
  ['centre', 'Centre'],
  ['its_area', 'Position of the crag, not of the climb'],
]);

/** The first part of a source, such as `osm/node/1`. */
export const SOURCES: Labels = new Map([
  ['osm', 'OpenStreetMap'],
  ['openbeta', 'OpenBeta'],
]);

/** Name and explanation. Meanings: https://wiki.openstreetmap.org/wiki/Climbing */
export const HAZARDS: ReadonlyMap<string, readonly [string, string?]> = new Map([
  ['animal_nest', ['Animal nest', 'birds, bees or other animals']],
  ['bad_protection', ['Bad protection', 'old or unreliable gear']],
  ['death_fall_zone', ['A fall here can be fatal']],
  ['dirty_rock', ['Dirty rock']],
  ['first_bolt_high', ['High first bolt']],
  ['highball', ['Highball', 'a tall boulder']],
  ['long_runout', ['Long runout', 'large distance between protection']],
  ['loose_rock', ['Loose rock']],
  ['missing_anchor', ['Missing anchor']],
  ['rockfall_zone', ['Rockfall zone']],
  ['slippery_rock', ['Slippery rock']],
  ['unstable_anchor', ['Anchor in poor condition']],
  ['vegetation', ['Vegetation']],
  ['wet', ['Often wet', 'also in dry weather']],
]);

/** Meanings: https://en.wikipedia.org/wiki/Yosemite_Decimal_System */
export const SAFETY: Labels = new Map([
  ['PG', 'PG: adequate protection, falls are not long'],
  ['PG13', 'PG13: between PG and R'],
  ['R', 'R: poor protection, a long fall with injuries is possible'],
  ['X', 'X: little or no protection, a fall can be fatal'],
]);

/** An unknown text is shown as it is, because the server can be newer than the app. */
export function label(labels: Labels, text: string): string {
  return labels.get(text) ?? withSpaces(text);
}

function withSpaces(text: string): string {
  return text.replaceAll('_', ' ');
}

/** Such as "Long runout (8): large distance between protection". */
export function hazardText(hazard: Hazard): string {
  const [name, explanation] = HAZARDS.get(hazard.kind) ?? [withSpaces(hazard.kind)];
  const value = hazard.text === 'yes' ? '' : ` (${hazard.text})`;
  return `${name}${value}${explanation ? `: ${explanation}` : ''}`;
}

/** Why there is no answer of the server, as a whole sentence. */
export function serverProblem(error: unknown): string {
  return isNoAnswer(error) ? "Can't reach the server." : 'The server has a problem.';
}

/** Such as "OpenStreetMap and OpenBeta". */
export function sourceNames(sources: readonly string[]): string {
  const names = new Set(sources.map((source) => label(SOURCES, source.split('/')[0])));
  return new Intl.ListFormat('en').format(names);
}

/** Such as "OpenStreetMap way 11". Only the numbers of OSM say something to a reader. */
export function objectName(source: string): string {
  const [first, kind, id] = source.split('/');
  const parts = [label(SOURCES, first), kind, first === 'osm' ? id : undefined];
  return parts.filter((part) => part).join(' ');
}

export function countText(count: Count): string {
  switch (count.kind) {
    case 'number':
      return count.value === 0 ? 'None' : String(count.value);
    case 'some':
      return 'Yes, number not stated';
    default:
      return count.text;
  }
}

/** Never "0 m": a length of 0 can't be read. */
export function lengthText(length: Length, converted: ConvertedLength | null = null): string {
  if (length.metres === null) return 'Unknown';
  if (converted) return convertedText(converted);
  return length.unit_stated ? length.text : `${length.text} m`;
}

/** Such as "98 ft". */
export function convertedText({ value, unit }: ConvertedLength): string {
  return `${value} ${unit}`;
}

export function styleNames(styles: readonly string[]): string {
  return styles.map((style) => label(STYLES, style)).join(', ');
}

/** Such as "37.70030, -83.70030". */
export function positionText({ latitude, longitude }: Place): string {
  return `${latitude.toFixed(5)}, ${longitude.toFixed(5)}`;
}

/** Such as "7.1 MB". 1 MB is 1,000,000 bytes. */
export function sizeText(bytes: number): string {
  return bytes < 100_000 ? 'less than 0.1 MB' : `${megabytes(bytes)} MB`;
}

/** Such as "7.1". */
export function megabytes(bytes: number): string {
  return (bytes / 1_000_000).toFixed(1);
}

function photoCount(count: number): string {
  return count === 1 ? '1 photo' : `${count} photos`;
}

type FileCounts = Pick<Missing, 'photos' | 'maps'>;

/** `one` and `many` are the words for the maps. */
function mapsAndPhotos({ photos, maps }: FileCounts, one: string, many: string): string {
  const map = maps === 0 ? [] : [maps === 1 ? one : `${maps} ${many}`];
  return [...map, ...(photos === 0 ? [] : [photoCount(photos)])].join(' and ');
}

/** What a download asks for, such as "Map and 4 photos". */
export function filesText(counts: FileCounts): string {
  return mapsAndPhotos(counts, 'Map', 'maps');
}

/** A download without all of its photos and maps. */
export function missingText(missing: Missing): string {
  const age = missing.hasOlderMaps ? 'new ' : '';
  const files = mapsAndPhotos(missing, `the ${age}map`, `${age}maps`);
  const verb = missing.photos + missing.maps === 1 ? 'is' : 'are';
  return `Download not complete: ${files} ${verb} missing`;
}

export const CANT_READ = "This version of the app can't read this download. Update the download.";
export const ANOTHER_RUNS = 'Another download is running';
export const NO_MAP = 'There is no map for this area yet.';

/** Such as "914 results". */
export function resultCount(count: number): string {
  if (count === 0) return 'No results';
  return count === 1 ? '1 result' : `${count} results`;
}

/** The button below the first entries of a list. `sent` of its entries are there. */
export function showAllText(count: number, sent: number): string {
  return count > sent ? `Show the first ${sent}` : `Show all ${count}`;
}

/** Below a list of which not all entries are there. */
export function endOfList(count: number, sent: number): string {
  return `The first ${sent} of ${count}. Add a filter, or search in a smaller area.`;
}

export function climbCount(count: number): string {
  if (count === 0) return 'No climbs recorded';
  return count === 1 ? '1 climb' : `${count} climbs`;
}
