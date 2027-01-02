// Helpers for the tests. The app never imports this file.
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { vi } from 'vitest';
import type { CragEntry, MapFile, SearchAnswer } from './core/api-types';
import { BETA_CORE_LOADER, BetaCore, BetaCoreApi } from './core/beta-core';
import { DeviceFiles, FilesPlugin } from './core/device-files';
import { answerFromDownload } from './core/download-answers';
import {
  Activity,
  Contents,
  Download,
  DownloadInfo,
  Downloads,
  PACK_FORMAT,
  Problem,
} from './core/downloads';
import { PACK_READER_LOADER, PackPackage, PackReaderApi, PackSearchApi } from './core/pack-reader';
import { keepAnswers } from './core/server';
import { Choices, PREFERENCES_PLUGIN, Settings } from './core/settings';
import type { Crag } from './map/map-data';
import { MAP_VIEW, MapViewApi, MapViewOptions } from './map/map-view';

/** Requests as in the app, but answered by the test. */
export const SERVER_PROVIDERS = [
  provideHttpClient(withInterceptors([answerFromDownload, keepAnswers])),
  provideHttpClientTesting(),
];

/** Stores the settings in memory. */
export class FakePreferences {
  readonly stored: Map<string, string>;
  /** Nothing can be stored or removed. */
  isBroken = false;

  constructor(stored: Record<string, string> = {}) {
    this.stored = new Map(Object.entries(stored));
  }

  get = async ({ key }: { key: string }) => ({ value: this.stored.get(key) ?? null });

  set = async ({ key, value }: { key: string; value: string }) => {
    if (this.isBroken) throw new Error('disk full');
    this.stored.set(key, value);
  };

  remove = async ({ key }: { key: string }) => {
    if (this.isBroken) throw new Error('disk full');
    this.stored.delete(key);
  };
}

export const providePreferences = (plugin: FakePreferences) => ({
  provide: PREFERENCES_PLUGIN,
  useValue: plugin,
});

/** The filesystem plugin with the rules of Android. Stores the files in memory. */
export class FakeFilesystem implements FilesPlugin {
  /** The texts, or the Base64 texts, by their path. A folder is `null`. */
  readonly entries = new Map<string, string | null>();
  /** Nothing can be renamed. */
  isBroken = false;

  readdir: FilesPlugin['readdir'] = async ({ path }) => {
    if (this.entries.get(path) !== null) throw missing('readdir', path);
    const paths = [...this.entries.keys()].filter((other) => parentOf(other) === path);
    return { files: paths.map((path) => this.describe(path)) };
  };

  writeFile: FilesPlugin['writeFile'] = async ({ path, data, encoding, recursive }) => {
    if (typeof data !== 'string') throw new Error("The 'writeFile' input parameters aren't valid.");
    // Throws if it is no Base64.
    if (!encoding) atob(data);
    for (let folder = parentOf(path); folder; folder = parentOf(folder)) {
      if (!recursive && !this.entries.has(folder)) throw new Error('Missing parent directory');
      this.entries.set(folder, null);
    }
    this.entries.set(path, data);
    return { uri: `file:///data/${path}` };
  };

  rename: FilesPlugin['rename'] = async ({ from, to }) => {
    const content = this.entries.get(from);
    if (this.isBroken) throw new Error("'rename' failed with: disk full");
    if (content === undefined) throw missing('rename', from);
    if (this.entries.has(to)) throw new Error(`${to} would be deleted before it is replaced`);
    this.entries.delete(from);
    this.entries.set(to, content);
  };

  deleteFile: FilesPlugin['deleteFile'] = async ({ path }) => {
    if (!this.entries.delete(path)) throw missing('deleteFile', path);
  };

  rmdir: FilesPlugin['rmdir'] = async ({ path }) => {
    if (this.entries.get(path) !== null) throw missing('rmdir', path);
    for (const other of this.entries.keys()) {
      if (other === path || other.startsWith(`${path}/`)) this.entries.delete(other);
    }
  };

  getUri: FilesPlugin['getUri'] = async ({ path }) => ({ uri: `file:///data/${path}` });

  private describe(path: string) {
    const type = this.entries.get(path) === null ? 'directory' : 'file';
    const name = path.slice(path.lastIndexOf('/') + 1);
    return { name, type, size: 0, mtime: 0, uri: `file:///data/${path}` } as const;
  }
}

const parentOf = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf('/')));
const missing = (method: string, path: string) =>
  new Error(`'${method}' failed because file at '${path}' does not exist.`);

/** The files of the downloads, in memory. */
export class FakeDeviceFiles implements Pick<DeviceFiles, keyof DeviceFiles> {
  readonly files = new Map<string, string | Blob>();
  /** The paths that were read. */
  readonly read: string[] = [];
  /** Writing or removing a path fails if this gives `true`. */
  failing: (path: string) => boolean = () => false;

  constructor(readonly isAvailable = true) {}

  list = async (folder: string) => {
    const inside = [...this.files.keys()].filter((path) => path.startsWith(`${folder}/`));
    const parts = inside.map((path) => path.slice(folder.length + 1).split('/'));
    return [...new Map(parts.map(([name, ...rest]) => [name, rest.length > 0]))].map(
      ([name, isFolder]) => ({ name, isFolder }),
    );
  };

  readText = async (path: string) => {
    this.read.push(path);
    const text = this.files.get(path);
    if (typeof text !== 'string') throw new Error(`${path}: 404`);
    return text;
  };

  readBlob = async (path: string) => {
    this.read.push(path);
    const blob = this.files.get(path);
    if (!(blob instanceof Blob)) throw new Error(`${path}: 404`);
    return blob;
  };

  writeText = (path: string, text: string) => this.write(path, text);
  writeBlob = (path: string, blob: Blob) => this.write(path, blob);

  remove = async (path: string) => {
    if (this.failing(path)) throw new Error(`can't remove ${path}`);
    for (const other of this.files.keys()) {
      if (other === path || other.startsWith(`${path}/`)) this.files.delete(other);
    }
  };

  address = async (folder: string) => `/files/${folder}/`;

  private async write(path: string, content: string | Blob): Promise<void> {
    if (this.failing(path)) throw new Error('disk full');
    if (this.files.has(path)) throw new Error(`${path} would be replaced`);
    this.files.set(path, content);
  }
}

/** A made-up pack: what is inside, and its answers. */
export interface FakePack {
  readonly contents: Contents;
  /** By the kind and the ID, such as `area a1`. `images` is replaced by the address of the folder. */
  readonly answers?: Readonly<Record<string, unknown>>;
}

export function fakeContents(contents: Partial<Contents> = {}): Contents {
  const { area = 'a1' } = contents;
  return {
    format: PACK_FORMAT,
    license: { name: 'ODbL-1.0', url: 'https://example.org/odbl' },
    attribution: [{ text: '© OpenStreetMap contributors', url: 'https://example.org/osm' }],
    area,
    name: `Area ${area}`,
    climb_count: 0,
    ids: [area],
    photos: [],
    images: [],
    crags: [],
    maps: [],
    ...contents,
  };
}

/** Reads a `FakePack`. Calls `free` for each pack that the app frees. */
export function fakePackReader(
  text: string,
  images: string,
  free = () => undefined,
): PackReaderApi {
  if (!text.startsWith('{')) throw new Error('damaged: made up');
  const { contents, answers = {} } = JSON.parse(text) as FakePack;
  if (contents.format !== PACK_FORMAT) throw new Error(`other format: ${contents.format}`);
  const answer = (key: string) => {
    const answer = answers[key];
    return answer === undefined
      ? undefined
      : JSON.stringify(answer).replaceAll('"images/', `"${images}`);
  };
  return {
    area: (id) => answer(`area ${id}`),
    route: (id) => answer(`route ${id}`),
    photo: (file) => answer(`photo ${file}`),
    contents: () => JSON.stringify(contents),
    free,
  };
}

/** An answer without results. */
export function fakeSearchAnswer(search: Partial<SearchAnswer['search']> = {}): SearchAnswer {
  const nothing = { count: 0, items: [] };
  const { license, attribution } = fakeContents();
  const lists = { areas: nothing, climbs: nothing, similar: nothing, unclear: nothing };
  return { license, attribution, search: { in_area: null, ...lists, ...search } };
}

/** Every search of it gives the same text, and counts its calls. */
export class FakePackSearches {
  text: string | undefined = JSON.stringify(fakeSearchAnswer());
  readonly created = vi.fn<() => void>();
  readonly add = vi.fn<PackSearchApi['add']>();
  readonly free = vi.fn<PackSearchApi['free']>();
  readonly answer = vi.fn<PackSearchApi['answer']>(() => this.text);

  readonly create = (): PackSearchApi => {
    this.created();
    return { add: this.add, answer: this.answer, free: this.free };
  };
}

/** In place of the package `beta-pack`. */
export const fakePackPackage = (
  read: PackPackage['read'] = (pack, images) => fakePackReader(pack, images),
  searches = new FakePackSearches(),
): PackPackage => ({ read, createSearch: searches.create });

/** In bytes, and not in characters: a "©" has two. */
export const sizeOf = (pack: FakePack) => new Blob([JSON.stringify(pack)]).size;

/** Puts a download on the phone, as an earlier start of the app left it. */
export function putDownload(
  { files }: FakeDeviceFiles,
  pack: FakePack,
  downloadedAt: string,
  change: Partial<DownloadInfo> = {},
): void {
  const time = Date.parse(downloadedAt);
  const info: DownloadInfo = {
    version: 1,
    downloaded_at: downloadedAt,
    pack: `pack-${time}.json`,
    pack_bytes: sizeOf(pack),
    contents: pack.contents,
    ...change,
  };
  const folder = `downloads/${pack.contents.area}`;
  files.set(`${folder}/pack-${time}.json`, JSON.stringify(pack));
  files.set(`${folder}/info-${time}.json`, JSON.stringify(info));
}

/** Downloads with files in memory and made-up packs. */
export const provideDownloads = (files: FakeDeviceFiles) => [
  { provide: DeviceFiles, useValue: files },
  { provide: PACK_READER_LOADER, useValue: async () => fakePackPackage() },
];

/** A download with these contents, as `Downloads` lists it. */
export function fakeDownload(
  contents: Partial<Contents> = {},
  change: Partial<Download> = {},
  downloadedAt = new Date().toISOString(),
): Download {
  const inside = fakeContents(contents);
  const info: DownloadInfo = {
    version: 1,
    downloaded_at: downloadedAt,
    pack: 'pack-1.json',
    pack_bytes: 50_917,
    contents: inside,
  };
  return {
    area: inside.area,
    info,
    state: 'complete',
    missing: fakeMissing(),
    mapCount: inside.maps?.length ?? null,
    ...change,
  };
}

/** What a download lacks: nothing, unless a test says so. */
export const fakeMissing = (missing: Partial<Download['missing']> = {}): Download['missing'] => ({
  photos: 0,
  maps: 0,
  hasOlderMaps: false,
  bytes: 0,
  ...missing,
});

/** The name of a made-up map file. The digits are not those of a content. */
export const mapName = (region: string, day = '20270101', digit = '0') =>
  `${region}_${day}040000_${digit.repeat(64)}.pmtiles`;

/** A map file with a box around 37.7, -83.7. */
export const fakeMap = (name: string, bytes = 5): MapFile => ({
  name,
  bytes,
  south: 37.4,
  west: -84.05,
  north: 38.1,
  east: -83.3,
  data_time: '2027-01-01T04:00:00Z',
});

/** As a tap by a climber, which also moves the focus. */
export function tapButton(inside: Element, name: string): void {
  const button = [...inside.querySelectorAll('button')].find((button) => clean(button) === name);
  button?.focus();
  button?.click();
}

/** What the pages see of `Downloads`. A test sets its signals. */
export class FakeDownloads {
  readonly list = signal<readonly Download[]>([]);
  readonly totalBytes = signal(0);
  readonly maps = signal<readonly string[]>([]);
  readonly openMap = vi.fn<Downloads['openMap']>(async () => new Blob());
  readonly activity = signal<Activity | null>(null);
  readonly problem = signal<Problem | null>(null);
  readonly listState = signal<ReturnType<Downloads['listState']>>('read');
  readonly start = vi.fn<Downloads['start']>(async () => undefined);
  readonly confirm = vi.fn<Downloads['confirm']>();
  readonly cancel = vi.fn<Downloads['cancel']>();
  readonly remove = vi.fn<Downloads['remove']>(async () => undefined);
  readonly answer = () => undefined;
  readonly search = vi.fn<Downloads['search']>(() => null);
  /** From old IDs to new ones. */
  readonly newIds = signal<Readonly<Record<string, string>>>({});
  readonly currentId = (area: string) => this.newIds()[area] ?? area;

  constructor(readonly isAvailable = true) {}

  readonly provider = { provide: Downloads, useValue: this };
}

/** A point of the map. */
export const fakeCrag = (id: string, change: Partial<CragEntry> = {}): CragEntry => ({
  id,
  name: `Crag ${id}`,
  other_names: [],
  kind: 'crag',
  place: { latitude: 37.7, longitude: -83.7, what: 'centre' },
  is_placed: true,
  climb_count: 3,
  first_climbs: [],
  has_hazards: false,
  places_apart: null,
  above: [],
  ...change,
});

/** In place of MapLibre, because the test environment has no WebGL. */
export class FakeMapView {
  /** Of each map that was drawn. */
  readonly drawn: MapViewOptions[] = [];
  crags: readonly Crag[] = [];
  /** MapLibre can't be loaded, or there is no WebGL. */
  isBroken = false;
  readonly reloadTiles = vi.fn<MapViewApi['reloadTiles']>();
  readonly remove = vi.fn<MapViewApi['remove']>();

  get options(): MapViewOptions {
    const options = this.drawn.at(-1);
    if (!options) throw new Error('no map was drawn');
    return options;
  }

  readonly provider = {
    provide: MAP_VIEW,
    useValue: async (options: MapViewOptions): Promise<MapViewApi> => {
      if (this.isBroken) throw new Error('no WebGL');
      this.drawn.push(options);
      const setCrags = (crags: readonly Crag[]) => void (this.crags = crags);
      return { setCrags, reloadTiles: this.reloadTiles, remove: this.remove };
    },
  };
}

/** What the made-up `beta-core` can convert. Real results of the tables. */
const GRADES = new Map([
  ['yds 5.6 to french', ['4a', '4b']],
  ['yds 5.7 to french', ['4b', '4c']],
  ['yds 5.9 to french', ['5b', '5c']],
  ['yds 5.9? to french', ['5b', '5c']],
  ['yds 5.12a to french', ['7a+', '7a+']],
  ['yds 5.9 to uiaa', ['5+', '6']],
  ['hueco V3 to font', ['5C+', '6A+']],
]);

const LENGTHS = new Map([
  ['30 to ft', 98],
  ['18.29 to ft', 60],
  ['30 m to ft', 98],
  ['50 ft to m', 15.2],
  ['30.48 m to ft', 100],
]);

/** Some grades of each system, from easy to hard. */
const STEPS = new Map([
  ['yds', ['5.8', '5.9', '5.10a', '5.10b', '5.11a', '5.12a']],
  ['french', ['5b', '5c', '6a', '6a+', '7a+']],
  ['uiaa', ['5', '5+', '6-', '6']],
  ['hueco', ['V2', 'V3', 'V4', 'V5']],
  ['font', ['5C', '5C+', '6A', '6A+']],
]);

/** Calls `free` for each object that the app frees. No line has a distance unless a test says so. */
export function fakeBetaCore(
  free: () => void = () => undefined,
  lineDistance: BetaCoreApi['lineDistance'] = () => undefined,
): BetaCoreApi {
  return {
    lineDistance,
    coreVersion: () => '1.2.3',
    buildCommit: () => 'abc123',
    gradeSteps: (system) => STEPS.get(system) ?? [],
    showGrade: (system, text, ...chosen) => {
      const systems = chosen.filter((other) => other !== undefined);
      const target = systems.find((other) => GRADES.has(`${system} ${text} to ${other}`));
      const isRecorded = !systems.length || systems.includes(system);
      if (target === undefined || isRecorded) return { isNamed: !isRecorded, free };
      const converted = GRADES.get(`${system} ${text} to ${target}`);
      return { system: target, converted, isNamed: false, free };
    },
    readLength: (text) => ({ convertTo: (unit) => LENGTHS.get(`${text} to ${unit}`), free }),
  };
}

/** The made-up `beta-core`, and settings in memory. */
export const CONVERSION_PROVIDERS = [
  { provide: BETA_CORE_LOADER, useValue: async () => fakeBetaCore() },
  { provide: PREFERENCES_PLUGIN, useFactory: () => new FakePreferences() },
];

export const loadBetaCore = () => TestBed.inject(BetaCore).load();

export async function choose(choices: Partial<Choices>): Promise<void> {
  const settings = TestBed.inject(Settings);
  const { routeGrades, boulderGrades, lengthUnit } = { ...settings.choices(), ...choices };
  await settings.choose('routeGrades', routeGrades);
  await settings.choose('boulderGrades', boulderGrades);
  await settings.choose('lengthUnit', lengthUnit);
}

/**
 * Stand-ins for what jsdom does not have: opening a dialog, capturing a pointer, and the size of an
 * element, which is the same for all elements. Returns a function that changes this size.
 */
export function provideBrowserParts(
  size = { width: 400, height: 300 },
): (size: { width: number; height: number }) => void {
  let current = size;
  const observers = new Set<() => void>();
  class FakeResizeObserver implements ResizeObserver {
    private readonly report: () => void;

    constructor(callback: ResizeObserverCallback) {
      const entry = () => ({ contentRect: current }) as ResizeObserverEntry;
      this.report = () => callback([entry()], this);
    }

    observe(): void {
      observers.add(this.report);
      this.report();
    }

    unobserve(): void {
      this.disconnect();
    }

    disconnect(): void {
      observers.delete(this.report);
    }
  }
  globalThis.ResizeObserver = FakeResizeObserver;
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  HTMLElement.prototype.setPointerCapture = () => undefined;
  return (size) => {
    current = size;
    observers.forEach((report) => report());
  };
}

/** The text without the elements that match, with exactly the spaces that the page has. */
function textWithout(selector: string, element?: Element | null): string {
  const copy = element?.cloneNode(true) as Element | undefined;
  copy?.querySelectorAll(selector).forEach((found) => found.remove());
  return (copy?.textContent ?? '').replace(/\s+/g, ' ').trim();
}

/** Only what is on the screen. */
export const visibleText = (element?: Element | null) => textWithout('.visually-hidden', element);

/** Only what a screen reader reads. */
export const spokenText = (element?: Element | null) =>
  textWithout('[aria-hidden="true"]', element);

/** The text as a reader sees it: with a space between two elements. */
export function clean(element?: Element | null): string {
  if (!element) return '';
  const nodes = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  const texts: string[] = [];
  while (nodes.nextNode()) texts.push(nodes.currentNode.textContent ?? '');
  return texts.join(' ').replace(/\s+/g, ' ').replaceAll(' ,', ',').trim();
}

export const texts = (elements: Iterable<Element>) => [...elements].map(clean);
