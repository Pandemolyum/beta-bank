import { HttpEventType } from '@angular/common/http';
import { HttpTestingController, TestRequest } from '@angular/common/http/testing';
import { computed } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import packFile from '../../../../fixtures/api/pack.json';
import {
  FakeDeviceFiles,
  FakePack,
  FakePackSearches,
  SERVER_PROVIDERS,
  fakeContents,
  fakeMap,
  fakeMissing,
  fakePackPackage,
  provideDownloads,
  putDownload,
  sizeOf,
} from '../testing';
import { Contents, Download, Downloads, PACK_FORMAT, SearchedDownloads } from './downloads';
import { PACK_READER_LOADER } from './pack-reader';
import { NO_QUESTION, SearchQuestion } from './search-question';

const URL = 'http://127.0.0.1:3000/v1';
const DAY = 24 * 60 * 60 * 1000;
const NOW = new Date('2026-12-31T12:00:00.000Z');

/** An image, or a map file. */
interface MadeUpImage {
  readonly name: string;
  readonly bytes: number;
  readonly blob: Blob;
}

async function sha256(text: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
  const digits = [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0'));
  return digits.join('');
}

async function image(text: string): Promise<MadeUpImage> {
  return { name: `${await sha256(text)}.jpg`, bytes: text.length, blob: new Blob([text]) };
}

/** `day` is in January 2027. */
async function map(region: string, day: string, text: string): Promise<MadeUpImage> {
  const name = `${region}_202701${day}040000_${await sha256(text)}.pmtiles`;
  return { name, bytes: text.length, blob: new Blob([text]) };
}

let one: MadeUpImage;
let two: MadeUpImage;
let three: MadeUpImage;
/** Maps of a region with 7 and 9 bytes, and one of another region with 5. */
let oldMap: MadeUpImage;
let newMap: MadeUpImage;
let otherMap: MadeUpImage;

const packOf = (contents: Partial<Contents>, answers: FakePack['answers'] = {}): FakePack => ({
  contents: fakeContents(contents),
  answers,
});

const withImages = (images: readonly MadeUpImage[], contents: Partial<Contents> = {}) =>
  packOf({ images: images.map(({ name, bytes }) => ({ name, bytes })), ...contents });

const withMaps = (maps: readonly MadeUpImage[], contents: Partial<Contents> = {}) =>
  packOf({ maps: maps.map(({ name, bytes }) => fakeMap(name, bytes)), ...contents });

/** A download from before the maps. */
const withoutMaps = (contents: Partial<Contents> = {}) =>
  packOf({ ...contents, crags: undefined, maps: undefined });

/** Puts a download on the phone, as an earlier start of the app left it. */
function put(
  files: FakeDeviceFiles,
  pack: FakePack,
  {
    time = NOW.getTime() - DAY,
    images = [] as readonly MadeUpImage[],
    maps = [] as readonly MadeUpImage[],
    change = {},
  } = {},
) {
  putDownload(files, pack, new Date(time).toISOString(), change);
  for (const { name, blob } of images) files.files.set(`downloads/images/${name}`, blob);
  for (const { name, blob } of maps) files.files.set(`downloads/maps/${name}`, blob);
}

/** Tries again until it does not throw. `vi.waitFor` would move the clock. */
async function eventually<Result>(check: () => Result): Promise<Result> {
  for (let tries = 0; tries < 200; tries++) {
    try {
      return check();
    } catch {
      await new Promise((resolve) => setTimeout(resolve));
    }
  }
  return check();
}

/** A new start of the app with these files. */
function open(files = new FakeDeviceFiles()) {
  TestBed.resetTestingModule();
  TestBed.configureTestingModule({ providers: [...SERVER_PROVIDERS, ...provideDownloads(files)] });
  const downloads = TestBed.inject(Downloads);
  const http = TestBed.inject(HttpTestingController);
  /** Waits for this request. */
  const request = (path: string): Promise<TestRequest> =>
    eventually(() => http.expectOne(`${URL}/${path}`));
  const step = (step: string | undefined) =>
    eventually(() => expect(downloads.activity()?.step).toBe(step));
  const sendPack = async (area: string, pack: FakePack) =>
    (await request(`packs/${area}`)).flush(JSON.stringify(pack));
  const sendImage = async ({ name, blob }: MadeUpImage) =>
    (await request(`${name.endsWith('.pmtiles') ? 'maps' : 'images'}/${name}`)).flush(blob);
  return { downloads, files, http, request, step, sendPack, sendImage };
}

/** The same, after the downloads were read. */
async function openLoaded(files?: FakeDeviceFiles) {
  const opened = open(files);
  await opened.downloads.load();
  return opened;
}

/** Downloads a whole area and agrees to its images. */
async function download(
  { downloads, step, sendPack, sendImage }: ReturnType<typeof open>,
  pack: FakePack,
  images: readonly MadeUpImage[] = [],
) {
  const { area } = pack.contents;
  const done = downloads.start(area);
  await sendPack(area, pack);
  if (images.length) {
    await step('asking');
    downloads.confirm();
    for (const image of images) await sendImage(image);
  }
  await done;
}

const names = ({ files }: FakeDeviceFiles) => [...files.keys()].sort();
/** The names of the map files on the phone. */
const mapNames = (files: FakeDeviceFiles) =>
  names(files).flatMap((name) => (name.startsWith('downloads/maps/') ? [name.slice(15)] : []));
const state = ({ list }: Downloads) => list().map(({ area, state }) => `${area} ${state}`);
const problem = (downloads: Downloads) => downloads.problem()?.text;
const missing = (downloads: Downloads) => downloads.list()[0]?.missing;
const date = ({ info }: Download) => info?.downloaded_at;

it('the app reads the format of the server', () => {
  // The test of the server writes this file.
  expect(packFile.format).toBe(PACK_FORMAT);
});

describe('Downloads', () => {
  beforeAll(async () => {
    [one, two, three] = await Promise.all(['one', 'number two', 'three'].map(image));
    oldMap = await map('gorge', '01', 'old map');
    newMap = await map('gorge', '02', 'newer map');
    otherMap = await map('lana', '01', 'other');
  });

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(NOW);
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
  });

  afterEach(() => {
    TestBed.inject(HttpTestingController).verify();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('stores a new download with its images', async () => {
    const opened = await openLoaded();
    const { downloads, files, step, sendPack, request, sendImage } = opened;
    const pack = withImages([one, two]);
    const done = downloads.start('a1');
    expect(downloads.activity()).toEqual({ step: 'checking', area: 'a1' });
    await sendPack('a1', pack);
    await step('asking');
    expect(downloads.activity()).toEqual({
      step: 'asking',
      area: 'a1',
      isUpdate: false,
      photos: 2,
      maps: 0,
      bytes: 13,
    });
    expect(names(files)).toEqual([]);

    downloads.confirm();
    const first = await request(`images/${one.name}`);
    // The pack comes before the images.
    const time = NOW.getTime();
    const [info, stored] = [`downloads/a1/info-${time}.json`, `downloads/a1/pack-${time}.json`];
    expect(names(files)).toEqual([info, stored]);
    expect(state(downloads)).toEqual(['a1 incomplete']);
    first.event({ type: HttpEventType.DownloadProgress, loaded: 2 });
    expect(downloads.activity()).toEqual({ step: 'loading', area: 'a1', doneBytes: 2, bytes: 13 });
    first.flush(one.blob);
    await eventually(() => expect(downloads.activity()).toMatchObject({ doneBytes: 3 }));
    await sendImage(two);
    await done;

    const images = [one, two].map(({ name }) => `downloads/images/${name}`);
    expect(names(files)).toEqual([info, stored, ...images].sort());
    expect(files.files.get(stored)).toBe(JSON.stringify(pack));
    expect(JSON.parse(String(files.files.get(info)))).toEqual({
      version: 1,
      downloaded_at: '2026-12-31T12:00:00.000Z',
      pack: `pack-${time}.json`,
      pack_bytes: sizeOf(pack),
      contents: pack.contents,
    });
    expect(state(downloads)).toEqual(['a1 complete']);
    expect(downloads.activity()).toBeNull();
    expect(downloads.problem()).toBeNull();
    expect(downloads.totalBytes()).toBe(sizeOf(pack) + 13);
  });

  it('does not ask if no image is missing', async () => {
    const opened = await openLoaded();
    await download(opened, packOf({ area: 'a1' }));
    expect(state(opened.downloads)).toEqual(['a1 complete']);
    await download(opened, withImages([one], { area: 'a2' }), [one]);
    vi.setSystemTime(NOW.getTime() + 1);
    // Another download has the image.
    await download(opened, withImages([one], { area: 'a3' }));
    expect(state(opened.downloads)).toEqual(['a3 complete', 'a1 complete', 'a2 complete']);
  });

  it('stores nothing if the climber cancels before the images', async () => {
    const { downloads, files, step, request, sendPack } = await openLoaded();
    let done = downloads.start('a1');
    const pack = await request('packs/a1');
    downloads.cancel();
    await done;
    expect(pack.cancelled).toBe(true);
    done = downloads.start('a1');
    await sendPack('a1', withImages([one]));
    await step('asking');
    downloads.cancel();
    await done;
    expect(names(files)).toEqual([]);
    expect(downloads.list()).toEqual([]);
    expect(downloads.problem()).toBeNull();
  });

  it('keeps what is stored if the climber cancels later, and continues', async () => {
    const { downloads, files, step, request, sendPack, sendImage } = await openLoaded();
    const pack = withImages([one, two]);
    let done = downloads.start('a1');
    await sendPack('a1', pack);
    await step('asking');
    downloads.confirm();
    await sendImage(one);
    const second = await request(`images/${two.name}`);
    downloads.cancel();
    await done;
    expect(second.cancelled).toBe(true);
    expect(state(downloads)).toEqual(['a1 incomplete']);
    expect(missing(downloads)).toEqual(fakeMissing({ photos: 1, bytes: 10 }));

    done = downloads.start('a1');
    await sendPack('a1', pack);
    await step('asking');
    expect(downloads.activity()).toMatchObject({ isUpdate: true, photos: 1, bytes: 10 });
    downloads.confirm();
    await sendImage(two);
    await done;
    expect(state(downloads)).toEqual(['a1 complete']);
    // One info file, one pack and two images.
    expect(names(files)).toHaveLength(4);
  });

  it('changes nothing if the climber cancels an update', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    const before = names(files);
    const { downloads, step, sendPack } = await openLoaded(files);
    const done = downloads.start('a1');
    await sendPack('a1', withImages([one, two]));
    await step('asking');
    expect(downloads.activity()).toMatchObject({ isUpdate: true, photos: 1, bytes: 10 });
    downloads.cancel();
    await done;
    expect(names(files)).toEqual(before);
    expect(downloads.list().map(date)).toEqual(['2026-12-30T12:00:00.000Z']);
    expect(state(downloads)).toEqual(['a1 complete']);
  });

  it('changes nothing if the climber cancels while the pack is written', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}));
    const before = names(files);
    const { downloads, sendPack } = await openLoaded(files);
    const write = files.writeText;
    files.writeText = async (path, text) => {
      await write(path, text);
      if (path.includes('pack-')) downloads.cancel();
    };
    const done = downloads.start('a1');
    await sendPack('a1', packOf({ name: 'New' }));
    await done;
    expect(names(files)).toEqual(before);
    expect(downloads.list()[0].info?.contents.name).toBe('Area a1');
    expect(problem(downloads)).toBeUndefined();
  });

  it('can be cancelled while it waits for the files', async () => {
    const files = new FakeDeviceFiles();
    const list = files.list;
    let goOn: () => void = () => undefined;
    const waiting = new Promise<void>((resolve) => (goOn = resolve));
    files.list = async (folder) => {
      await waiting;
      return list(folder);
    };
    const opened = open(files);
    const { downloads } = opened;
    const loading = downloads.load();
    expect(downloads.listState()).toBe('reading');
    const done = downloads.start('a1');
    expect(downloads.activity()?.step).toBe('checking');
    downloads.cancel();
    await done;
    expect(downloads.activity()).toBeNull();
    expect(problem(downloads)).toBeUndefined();

    // The next one works, and nothing was asked for the first one.
    goOn();
    await loading;
    expect(downloads.listState()).toBe('read');
    await download(opened, packOf({}));
    expect(state(downloads)).toEqual(['a1 complete']);
  });

  it('says if the list of downloads can not be read', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}));
    const before = names(files);
    files.list = async () => Promise.reject(new Error('no permission'));
    const { downloads } = await openLoaded(files);
    expect(downloads.listState()).toBe('failed');
    expect(downloads.list()).toEqual([]);
    expect(names(files)).toEqual(before);
  });

  it('has the new ID of an area as soon as its download has it', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({ area: 'old' }));
    const { downloads, step, request, sendPack } = await openLoaded(files);
    const done = downloads.start('old');
    await sendPack('old', withImages([one], { area: 'new' }));
    await step('asking');
    expect(downloads.activity()?.area).toBe('old');
    expect(downloads.currentId('old')).toBe('old');
    downloads.confirm();
    const loading = await request(`images/${one.name}`);
    expect(state(downloads)).toEqual(['new incomplete']);
    expect(downloads.activity()?.area).toBe('new');
    expect(downloads.currentId('old')).toBe('new');
    loading.error(new ProgressEvent('error'));
    await done;
    expect(downloads.problem()).toEqual({ area: 'new', text: "Can't reach the server" });
  });

  it('lists an incomplete download after a new start, and loads nothing', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one, two]), { images: [two] });
    const { downloads } = await openLoaded(files);
    expect(state(downloads)).toEqual(['a1 incomplete']);
    expect(missing(downloads)).toEqual(fakeMissing({ photos: 1, bytes: 3 }));
    expect(downloads.activity()).toBeNull();
  });

  it('updates without a question if there is no new image', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    const opened = await openLoaded(files);
    await download(opened, withImages([one], { name: 'New' }));
    expect(opened.downloads.list().map(date)).toEqual(['2026-12-31T12:00:00.000Z']);
    expect(opened.downloads.list()[0].info?.contents.name).toBe('New');
    const time = NOW.getTime();
    expect(names(files)).toEqual([
      `downloads/a1/info-${time}.json`,
      `downloads/a1/pack-${time}.json`,
      `downloads/images/${one.name}`,
    ]);
  });

  it('removes an image that the update does not have any more', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    const opened = await openLoaded(files);
    await download(opened, withImages([two]), [two]);
    expect(names(files).filter((name) => name.includes('images'))).toEqual([
      `downloads/images/${two.name}`,
    ]);
  });

  it('answers from the old pack if an update fails', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}, { 'area a1': 'old' }));
    const before = names(files);
    const { downloads, request, sendPack } = await openLoaded(files);
    const body = async () => (await downloads.answer({ kind: 'area', id: 'a1' }))?.body;
    let done = downloads.start('a1');
    (await request('packs/a1')).flush('', { status: 500, statusText: 'x' });
    await done;
    expect(problem(downloads)).toBe('The server has a problem');
    expect(await body()).toBe('old');

    for (const broken of ['pack', 'info']) {
      files.failing = (path) => path.includes(`${broken}-${NOW.getTime()}`);
      done = downloads.start('a1');
      await sendPack('a1', packOf({}, { 'area a1': 'new' }));
      await done;
      expect(problem(downloads)).toBe('Could not save the download. The storage may be full.');
      expect(await body()).toBe('old');
      files.failing = () => false;
    }
    await (await openLoaded(files)).downloads.answer({ kind: 'area', id: 'a1' });
    expect(names(files)).toEqual(before);
  });

  it('answers from the new pack if an update stops before its first image', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}, { 'area a1': 'old' }));
    const { downloads, step, request, sendPack } = await openLoaded(files);
    await downloads.answer({ kind: 'area', id: 'a1' });
    const done = downloads.start('a1');
    const { contents } = withImages([one]);
    await sendPack('a1', { contents, answers: { 'area a1': 'new' } });
    await step('asking');
    downloads.confirm();
    (await request(`images/${one.name}`)).error(new ProgressEvent('error'));
    await done;
    expect(problem(downloads)).toBe("Can't reach the server");
    expect(state(downloads)).toEqual(['a1 incomplete']);
    expect((await downloads.answer({ kind: 'area', id: 'a1' }))?.body).toBe('new');
  });

  it('uses the old pack if the app ended before the new info file', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}, { 'area a1': 'old' }));
    const before = names(files);
    files.files.set(`downloads/a1/pack-${NOW.getTime()}.json`, 'new');
    files.files.set(`downloads/a1/info-${NOW.getTime()}.json.part`, '{"vers');
    const { downloads } = await openLoaded(files);
    expect((await downloads.answer({ kind: 'area', id: 'a1' }))?.body).toBe('old');
    expect(names(files)).toEqual(before);
  });

  it('uses the new pack if the app ended after the new info file', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}, { 'area a1': 'old' }));
    put(files, packOf({}, { 'area a1': 'new' }), { time: NOW.getTime() });
    const { downloads } = await openLoaded(files);
    expect((await downloads.answer({ kind: 'area', id: 'a1' }))?.body).toBe('new');
    expect(names(files)).toEqual([
      `downloads/a1/info-${NOW.getTime()}.json`,
      `downloads/a1/pack-${NOW.getTime()}.json`,
    ]);
  });

  it('gives an update the higher number, also if the clock is behind', async () => {
    const files = new FakeDeviceFiles();
    const time = NOW.getTime() + 5 * DAY;
    put(files, packOf({ name: 'Old' }), { time });
    const opened = await openLoaded(files);
    await download(opened, packOf({ name: 'New' }));
    expect(names(files)).toEqual([
      `downloads/a1/info-${time + 1}.json`,
      `downloads/a1/pack-${time + 1}.json`,
    ]);
    const [{ info }] = (await openLoaded(files)).downloads.list();
    expect(info?.contents.name).toBe('New');
    expect(info?.downloaded_at).toBe('2026-12-31T12:00:00.000Z');
  });

  it.each([
    ['500', (request: TestRequest) => request.flush(null, { status: 500, statusText: 'x' })],
    ['404', (request: TestRequest) => request.flush(null, { status: 404, statusText: 'x' })],
    ['another size', (request: TestRequest) => request.flush(new Blob(['four']))],
    ['another content', (request: TestRequest) => request.flush(new Blob(['eno']))],
  ])('skips an image with %s', async (_, answer) => {
    const { downloads, files, step, request, sendPack, sendImage } = await openLoaded();
    const done = downloads.start('a1');
    await sendPack('a1', withImages([one, two, three]));
    await step('asking');
    downloads.confirm();
    answer(await request(`images/${one.name}`));
    await sendImage(two);
    await sendImage(three);
    await done;
    expect(downloads.problem()).toBeNull();
    expect(missing(downloads)).toEqual(fakeMissing({ photos: 1, bytes: 3 }));
    expect(files.files.has(`downloads/images/${three.name}`)).toBe(true);
  });

  it('stops if the connection is lost', async () => {
    const { downloads, step, request, sendPack, sendImage, http } = await openLoaded();
    const done = downloads.start('a1');
    await sendPack('a1', withImages([one, two, three]));
    await step('asking');
    downloads.confirm();
    await sendImage(one);
    (await request(`images/${two.name}`)).error(new ProgressEvent('error'));
    await done;
    expect(problem(downloads)).toBe("Can't reach the server");
    expect(missing(downloads)).toEqual(fakeMissing({ photos: 2, bytes: 15 }));
    http.expectNone(`${URL}/images/${three.name}`);
  });

  it.each([
    [0, "Can't reach the server"],
    [404, 'The server does not have this area any more'],
    [422, 'This area is too large to download. Choose an area in it.'],
    [500, 'The server has a problem'],
  ])('says what is wrong if the pack gives %i', async (status, text) => {
    const { downloads, files, request } = await openLoaded();
    const done = downloads.start('a1');
    const pack = await request('packs/a1');
    if (status) pack.flush('', { status, statusText: 'x' });
    else pack.error(new ProgressEvent('error'));
    await done;
    expect(downloads.problem()).toEqual({ area: 'a1', text });
    expect(names(files)).toEqual([]);
    // The next tap removes the message.
    const next = downloads.start('a1');
    expect(downloads.problem()).toBeNull();
    downloads.cancel();
    await next;
  });

  it.each([
    [
      JSON.stringify(packOf({ format: 2 })),
      'This version of the app is too old for this area. Update the app.',
    ],
    ['<html>', 'The download arrived damaged. Try again.'],
  ])('never stores a pack that it can not read (%#)', async (text, expected) => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}));
    const before = names(files);
    const { downloads, request } = await openLoaded(files);
    const done = downloads.start('a1');
    (await request('packs/a1')).flush(text);
    await done;
    expect(problem(downloads)).toBe(expected);
    expect(names(files)).toEqual(before);
    expect(state(downloads)).toEqual(['a1 complete']);
  });

  it('says that the reader did not load, and does not blame the packs', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}, { 'area a1': 'old' }));
    TestBed.resetTestingModule();
    let isBroken = true;
    TestBed.configureTestingModule({
      providers: [
        ...SERVER_PROVIDERS,
        ...provideDownloads(files),
        {
          provide: PACK_READER_LOADER,
          useValue: async () => {
            if (isBroken) throw new Error('no memory');
            return fakePackPackage();
          },
        },
      ],
    });
    const downloads = TestBed.inject(Downloads);
    await downloads.load();
    expect(await downloads.answer({ kind: 'area', id: 'a1' })).toBeUndefined();
    expect(state(downloads)).toEqual(['a1 complete']);
    const done = downloads.start('a1');
    const http = TestBed.inject(HttpTestingController);
    (await eventually(() => http.expectOne(`${URL}/packs/a1`))).flush(JSON.stringify(packOf({})));
    await done;
    expect(problem(downloads)).toBe('A part of the app did not load. Start the app again.');
    isBroken = false;
    expect((await downloads.answer({ kind: 'area', id: 'a1' }))?.body).toBe('old');
  });

  it('says that an image can not be saved, and keeps the rest', async () => {
    const { downloads, files, step, sendPack, sendImage } = await openLoaded();
    const done = downloads.start('a1');
    await sendPack('a1', withImages([one, two]));
    await step('asking');
    downloads.confirm();
    await sendImage(one);
    files.failing = (path) => path.includes(two.name);
    await sendImage(two);
    await done;
    expect(problem(downloads)).toBe('Could not save the download. The storage may be full.');
    expect(state(downloads)).toEqual(['a1 incomplete']);
  });

  it('keeps an image that another download needs', async () => {
    const files = new FakeDeviceFiles();
    const [first, second] = [withImages([one, two]), withImages([two], { area: 'a2' })];
    put(files, first, { images: [one, two] });
    put(files, second);
    const { downloads } = await openLoaded(files);
    const sizes = [first, second].map(sizeOf);
    expect(downloads.totalBytes()).toBe(sizes[0] + sizes[1] + 13);
    await downloads.remove('a1');
    expect(state(downloads)).toEqual(['a2 complete']);
    expect(downloads.totalBytes()).toBe(sizes[1] + 10);
    expect(names(files).filter((name) => !name.startsWith('downloads/a2/'))).toEqual([
      `downloads/images/${two.name}`,
    ]);
    await downloads.remove('a2');
    expect(names(files)).toEqual([]);
  });

  it.each([
    ['damaged', '{"version": 1, "down'],
    ['empty', 'null'],
    ['without its lists', '{"version": 1, "downloaded_at": "", "pack": "", "contents": {}}'],
  ])('keeps all files if the only info file is %s, and an update repairs it', async (_, text) => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    const info = names(files).find((name) => name.includes('info')) ?? '';
    files.files.set(info, text);
    files.files.set('downloads/images/unknown.jpg', two.blob);
    const before = names(files);
    const opened = await openLoaded(files);
    expect(opened.downloads.list()).toEqual([
      {
        area: 'a1',
        info: undefined,
        state: 'unreadable',
        missing: fakeMissing(),
        mapCount: null,
      },
    ]);
    expect(names(files)).toEqual(before);

    await download(opened, withImages([one]));
    expect(state(opened.downloads)).toEqual(['a1 complete']);
    expect(names(files)).toHaveLength(3);
  });

  it.each([
    ['version', { version: 2 }],
    ['format', { contents: fakeContents({ format: 2 }) }],
  ])('can not read a download with another %s, and an update repairs it', async (_, change) => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}), { change });
    const before = names(files);
    const opened = await openLoaded(files);
    expect(state(opened.downloads)).toEqual(['a1 unreadable']);
    expect(await opened.downloads.answer({ kind: 'area', id: 'a1' })).toBeUndefined();
    expect(names(files)).toEqual(before);
    await download(opened, packOf({}));
    expect(state(opened.downloads)).toEqual(['a1 complete']);
    expect(names(files)).toHaveLength(2);
  });

  it('keeps all images if a download is deleted while another one is unreadable', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    put(files, withImages([two], { area: 'a2' }), { images: [two], change: { version: 2 } });
    const { downloads } = await openLoaded(files);
    await downloads.remove('a1');
    expect(state(downloads)).toEqual(['a2 unreadable']);
    const left = names(files);
    expect(left.filter((name) => name.startsWith('downloads/a1'))).toEqual([]);
    expect(left.filter((name) => name.includes('images'))).toHaveLength(2);
    // Nobody misses the images after the last one is gone too.
    await downloads.remove('a2');
    expect(names(files)).toEqual([]);
  });

  it('uses the older info file if the newest one is damaged, and removes nothing', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({ name: 'Old' }));
    files.files.set(`downloads/a1/info-${NOW.getTime()}.json`, 'x');
    files.files.set(`downloads/a1/pack-${NOW.getTime()}.json`, 'x');
    const before = names(files);
    const { downloads } = await openLoaded(files);
    expect(downloads.list()[0].info?.contents.name).toBe('Old');
    expect(state(downloads)).toEqual(['a1 complete']);
    expect(names(files)).toEqual(before);
  });

  it('removes what nothing names, but not while a download runs', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    const needed = names(files);
    const unneeded = [
      'downloads/a1/pack-1.json',
      'downloads/a2/pack-1.json',
      'downloads/a3/info-1.json.part',
      `downloads/images/${two.name}`,
      `downloads/images/${three.name}.part`,
      'downloads/x.txt',
    ];
    for (const path of unneeded) files.files.set(path, 'x');
    const { downloads, step, sendPack } = await openLoaded(files);
    expect(names(files)).toEqual(needed);
    expect(state(downloads)).toEqual(['a1 complete']);

    const done = downloads.start('a1');
    for (const path of unneeded) files.files.set(path, 'x');
    await sendPack('a1', withImages([one, three]));
    await step('asking');
    expect(names(files)).toHaveLength(needed.length + unneeded.length);
    downloads.cancel();
    await done;
    expect(names(files)).toEqual(needed);
  });

  it('removes nothing if a folder can not be listed', async () => {
    const files = new FakeDeviceFiles();
    put(files, withImages([one]), { images: [one] });
    const before = names(files);
    const list = files.list;
    for (const broken of ['downloads', 'downloads/a1', 'downloads/images', 'downloads/maps']) {
      files.list = (folder) =>
        folder === broken ? Promise.reject(new Error('no plugin')) : list(folder);
      const { downloads } = await openLoaded(files);
      files.list = list;
      await downloads.remove('a9');
      expect(names(files)).toEqual(before);
    }
  });

  it('stores the pack under its current ID, and removes the folder of the old one', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({ area: 'old' }));
    const { downloads, sendPack } = await openLoaded(files);
    const done = downloads.start('OLD');
    await sendPack('OLD', packOf({ area: 'a1', ids: ['a1', 'old'] }));
    await done;
    expect(state(downloads)).toEqual(['a1 complete']);
    expect(names(files).every((name) => name.startsWith('downloads/a1/'))).toBe(true);
  });

  it('does nothing for a second area while one is loading', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({ area: 'a2' }));
    const { downloads, http, request } = await openLoaded(files);
    const done = downloads.start('a1');
    await request('packs/a1');
    await downloads.start('a3');
    await downloads.remove('a2');
    http.expectNone(`${URL}/packs/a3`);
    expect(state(downloads)).toEqual(['a2 complete']);
    expect(downloads.activity()?.area).toBe('a1');
    downloads.cancel();
    await done;
  });

  it('waits with a download until the files are read and cleaned up', async () => {
    const files = new FakeDeviceFiles();
    files.files.set('downloads/a1/pack-1.json', 'x');
    const { downloads, http, sendPack } = open(files);
    const done = downloads.start('a1');
    await new Promise((resolve) => setTimeout(resolve, 5));
    http.expectNone(`${URL}/packs/a1`);
    await downloads.load();
    expect(names(files)).toEqual([]);
    await sendPack('a1', packOf({}));
    await done;
    expect(state(downloads)).toEqual(['a1 complete']);
  });

  it('says if a download can not be deleted', async () => {
    const files = new FakeDeviceFiles();
    put(files, packOf({}));
    const { downloads } = await openLoaded(files);
    files.failing = () => true;
    await downloads.remove('a1');
    expect(problem(downloads)).toBe('Could not delete the download. Try again.');
    expect(state(downloads)).toEqual(['a1 complete']);
  });

  // ---------- Maps ----------

  it('loads the map before the photos, and shares it with other downloads', async () => {
    const opened = await openLoaded();
    const { downloads, files, http, request, step, sendPack, sendImage } = opened;
    const { images } = withImages([one, two]).contents;
    const pack = withMaps([oldMap], { images });
    const done = downloads.start('a1');
    await sendPack('a1', pack);
    await step('asking');
    expect(downloads.activity()).toMatchObject({ photos: 2, maps: 1, bytes: 7 + 13 });
    downloads.confirm();
    await request(`maps/${oldMap.name}`).then((map) => {
      http.expectNone(`${URL}/images/${one.name}`);
      map.event({ type: HttpEventType.DownloadProgress, loaded: 4 });
      expect(downloads.activity()).toMatchObject({ doneBytes: 4, bytes: 20 });
      map.flush(oldMap.blob);
    });
    await sendImage(one);
    await sendImage(two);
    await done;
    expect(state(downloads)).toEqual(['a1 complete']);
    expect(downloads.list()[0].mapCount).toBe(1);
    expect(downloads.maps()).toEqual([oldMap.name]);
    expect(await (await downloads.openMap(oldMap.name)).text()).toBe('old map');
    expect(downloads.totalBytes()).toBe(sizeOf(pack) + 20);

    // No question, because the map is there.
    const second = withMaps([oldMap], { area: 'a2' });
    await download(opened, second);
    expect(state(downloads).sort()).toEqual(['a1 complete', 'a2 complete']);
    expect(mapNames(files)).toEqual([oldMap.name]);
    // It counts once.
    expect(downloads.totalBytes()).toBe(sizeOf(pack) + sizeOf(second) + 20);
  });

  it.each([
    ['404', (request: TestRequest) => request.flush(null, { status: 404, statusText: 'x' })],
    ['another size', (request: TestRequest) => request.flush(new Blob(['longer map']))],
    ['another content', (request: TestRequest) => request.flush(new Blob(['pam dlo']))],
  ])('skips a map with %s, and loads the photos', async (_, answer) => {
    const { downloads, files, request, step, sendPack, sendImage } = await openLoaded();
    const done = downloads.start('a1');
    await sendPack('a1', withMaps([oldMap], { images: withImages([one]).contents.images }));
    await step('asking');
    downloads.confirm();
    answer(await request(`maps/${oldMap.name}`));
    await sendImage(one);
    await done;
    expect(downloads.problem()).toBeNull();
    expect(state(downloads)).toEqual(['a1 incomplete']);
    expect(missing(downloads)).toEqual(fakeMissing({ maps: 1, bytes: 7 }));
    expect(files.files.has(`downloads/images/${one.name}`)).toBe(true);
    expect(mapNames(files)).toEqual([]);
  });

  it('changes nothing if the climber declines a newer map', async () => {
    const files = new FakeDeviceFiles();
    put(files, withMaps([oldMap]), { maps: [oldMap] });
    const before = names(files);
    const { downloads, step, sendPack } = await openLoaded(files);
    const done = downloads.start('a1');
    await sendPack('a1', withMaps([newMap]));
    await step('asking');
    expect(downloads.activity()).toMatchObject({ isUpdate: true, photos: 0, maps: 1, bytes: 9 });
    downloads.cancel();
    await done;
    expect(names(files)).toEqual(before);
    expect(state(downloads)).toEqual(['a1 complete']);
    expect(downloads.maps()).toEqual([oldMap.name]);
  });

  it.each(['the network ends', 'the climber cancels'])(
    'keeps the old map until the new one is complete, if %s',
    async (reason) => {
      const files = new FakeDeviceFiles();
      put(files, withMaps([oldMap]), { maps: [oldMap] });
      const first = await openLoaded(files);
      const done = first.downloads.start('a1');
      await first.sendPack('a1', withMaps([newMap]));
      await first.step('asking');
      first.downloads.confirm();
      const loading = await first.request(`maps/${newMap.name}`);
      if (reason === 'the network ends') loading.error(new ProgressEvent('error'));
      else first.downloads.cancel();
      await done;
      const expectOldMap = ({ downloads }: typeof first) => {
        expect(state(downloads)).toEqual(['a1 incomplete']);
        expect(missing(downloads)).toEqual(fakeMissing({ maps: 1, hasOlderMaps: true, bytes: 9 }));
        expect(downloads.maps()).toEqual([oldMap.name]);
        expect(mapNames(files)).toEqual([oldMap.name]);
        expect(downloads.totalBytes()).toBe(sizeOf(withMaps([newMap])) + 9);
      };
      expectOldMap(first);

      // Also after the next start, with a part of the new file.
      files.files.set(`downloads/maps/${newMap.name}.part`, 'x');
      const second = await openLoaded(files);
      expectOldMap(second);
      await download(second, withMaps([newMap]), [newMap]);
      expect(state(second.downloads)).toEqual(['a1 complete']);
      expect(second.downloads.maps()).toEqual([newMap.name]);
      expect(mapNames(files)).toEqual([newMap.name]);
    },
  );

  it('uses the newest map for all downloads of a region', async () => {
    const files = new FakeDeviceFiles();
    const [first, second] = [withMaps([oldMap]), withMaps([oldMap], { area: 'a2' })];
    put(files, first, { maps: [oldMap] });
    put(files, second);
    put(files, withMaps([otherMap], { area: 'b' }), { maps: [otherMap] });
    const opened = await openLoaded(files);
    const { downloads } = opened;
    await download(opened, withMaps([newMap]), [newMap]);
    expect(state(downloads).sort()).toEqual(['a1 complete', 'a2 complete', 'b complete']);
    expect(mapNames(files)).toEqual([newMap.name, otherMap.name]);

    // The other one still needs a map of this region, and only its size is known now.
    await downloads.remove('a1');
    await downloads.remove('b');
    expect(state(downloads)).toEqual(['a2 complete']);
    expect(mapNames(files)).toEqual([newMap.name]);
    expect(downloads.totalBytes()).toBe(sizeOf(second) + 7);
    expect(state((await openLoaded(files)).downloads)).toEqual(['a2 complete']);
    await (await openLoaded(files)).downloads.remove('a2');
    expect(names(files)).toEqual([]);
  });

  it('keeps all maps while a download can not be read', async () => {
    const files = new FakeDeviceFiles();
    put(files, withMaps([newMap]), { maps: [oldMap, newMap] });
    put(files, packOf({ area: 'a2' }), { change: { version: 2 } });
    const { downloads } = await openLoaded(files);
    expect(mapNames(files)).toEqual([oldMap.name, newMap.name]);
    expect(downloads.maps()).toEqual([newMap.name]);
    await downloads.remove('a2');
    expect(mapNames(files)).toEqual([newMap.name]);
  });

  it('reads a download from before the maps, and an update gives it one', async () => {
    const files = new FakeDeviceFiles();
    const { contents } = withoutMaps();
    put(files, { contents, answers: { 'area a1': 'old' } });
    expect(names(files).some((name) => String(files.files.get(name)).includes('crags'))).toBe(
      false,
    );
    const opened = await openLoaded(files);
    const { downloads } = opened;
    expect(state(downloads)).toEqual(['a1 complete']);
    expect(downloads.list()[0].mapCount).toBeNull();
    expect(missing(downloads)).toEqual(fakeMissing());
    expect((await downloads.answer({ kind: 'area', id: 'a1' }))?.body).toBe('old');
    await download(opened, withMaps([oldMap]), [oldMap]);
    expect(downloads.list()[0].mapCount).toBe(1);
  });

  it('is complete without a map if there is none for the area', async () => {
    const opened = await openLoaded();
    await download(opened, withMaps([]));
    expect(state(opened.downloads)).toEqual(['a1 complete']);
    expect(opened.downloads.list()[0].mapCount).toBe(0);
    // The pack is older than the maps.
    await download(opened, packOf({ maps: null }));
    expect(state(opened.downloads)).toEqual(['a1 complete']);
    expect(opened.downloads.list()[0].mapCount).toBeNull();
  });

  describe('search', () => {
    const LONG = { ...NO_QUESTION, q: 'long' };
    const hours = (count: number) => NOW.getTime() - count * 60 * 60 * 1000;
    const date = (count: number) => new Date(hours(count)).toISOString();

    /** Three downloads: a1 is the newest one. */
    const three = (files = new FakeDeviceFiles()) => {
      ['a1', 'a2', 'a3'].forEach((area, place) =>
        put(files, packOf({ area, ids: [area, `${area}-c`] }), { time: hours(place + 1) }),
      );
      return files;
    };

    /** A start of the app, whose packages are made up. */
    async function openSearch(files = three(), isLoaded = async () => undefined) {
      TestBed.resetTestingModule();
      const searches = new FakePackSearches();
      TestBed.configureTestingModule({
        providers: [
          ...SERVER_PROVIDERS,
          ...provideDownloads(files),
          {
            provide: PACK_READER_LOADER,
            useValue: async () => {
              await isLoaded();
              return fakePackPackage(undefined, searches);
            },
          },
        ],
      });
      const downloads = TestBed.inject(Downloads);
      await downloads.load();
      files.read.length = 0;
      const search = async (question: SearchQuestion = LONG): Promise<SearchedDownloads> => {
        const found = await downloads.search(question);
        if (!found) throw new Error('no downloads');
        return found;
      };
      return { downloads, files, searches, search };
    }

    it('makes the index once, with the newest pack first', async () => {
      const { downloads, files, searches, search } = await openSearch();
      const found = await search();
      expect(files.read).toEqual([1, 2, 3].map((n) => `downloads/a${n}/pack-${hours(n)}.json`));
      expect(found).toEqual({
        answer: JSON.parse(searches.text ?? ''),
        downloadedAt: date(3),
        areas: ['a1', 'a2', 'a3'],
        isComplete: false,
        unreadable: [],
        hasFailed: false,
      });
      expect(downloads.search({ ...LONG, q: 'a&b' })).toEqual(found);
      expect(searches.answer.mock.lastCall).toEqual(['q=a%26b']);
      expect(files.read).toHaveLength(3);
    });

    it('says if the limit is completely in a download', async () => {
      const { search } = await openSearch();
      await search();
      expect(await search({ ...LONG, in: 'a2-c' })).toMatchObject({
        isComplete: true,
        downloadedAt: date(2),
        areas: ['a1', 'a2', 'a3'],
      });
      // An area above, which no download has completely.
      expect(await search({ ...LONG, in: 'top' })).toMatchObject({
        isComplete: false,
        downloadedAt: date(3),
      });
    });

    it('makes a new index after a download was deleted', async () => {
      const { downloads, searches, search } = await openSearch();
      await search();
      await downloads.remove('a3');
      expect(searches.free).toHaveBeenCalledOnce();
      expect(await search()).toMatchObject({ areas: ['a1', 'a2'], downloadedAt: date(2) });
      expect(searches.create).toHaveBeenCalledTimes(2);
      await downloads.remove('a1');
      await downloads.remove('a2');
      expect(downloads.search(LONG)).toBeNull();
    });

    it('is not repeated if only other files change', async () => {
      const { downloads, search } = await openSearch();
      await search();
      const searched = computed(() => downloads.search(LONG));
      const [before, list] = [searched(), downloads.list()];
      // Cleans up, and keeps all three.
      await downloads.remove('a9');
      expect(downloads.list()).not.toBe(list);
      expect(searched()).toBe(before);
    });

    it('makes a new index after a download was updated', async () => {
      const { downloads, searches, search } = await openSearch();
      await search();
      const done = downloads.start('a3');
      const http = TestBed.inject(HttpTestingController);
      const request = await eventually(() => http.expectOne(`${URL}/packs/a3`));
      request.flush(JSON.stringify(packOf({ area: 'a3' })));
      await done;
      expect(searches.free).toHaveBeenCalledOnce();
      expect((await search()).areas).toEqual(['a3', 'a1', 'a2']);
    });

    it('searches the others if a pack is damaged, and names it', async () => {
      vi.spyOn(console, 'error').mockImplementation(() => undefined);
      const files = three();
      files.files.set(`downloads/a2/pack-${hours(2)}.json`, '<html>');
      const { downloads, searches, search } = await openSearch(files);
      const found = await search();
      expect(found).toMatchObject({ areas: ['a1', 'a3'], unreadable: ['Area a2'] });
      expect(found.answer).not.toBeNull();
      expect(state(downloads)).toEqual(['a1 complete', 'a3 complete', 'a2 unreadable']);
      // The index stays, and no pack is read again.
      files.read.length = 0;
      expect(downloads.search(LONG)).toEqual(found);
      expect(files.read).toEqual([]);
      expect(searches.create).toHaveBeenCalledOnce();
      // Its area is not complete without its pack.
      expect(await search({ ...LONG, in: 'a2' })).toMatchObject({ isComplete: false });
    });

    it('names a download without a name, and one with another format', async () => {
      vi.spyOn(console, 'error').mockImplementation(() => undefined);
      const files = new FakeDeviceFiles();
      put(files, packOf({ area: 'a1', format: 2 }));
      files.files.set('downloads/a2/info-1.json', '<html>');
      const { search } = await openSearch(files);
      expect(await search()).toEqual({
        answer: null,
        downloadedAt: null,
        areas: [],
        isComplete: false,
        unreadable: ['Area a1', null],
        hasFailed: false,
      });
    });

    it('uses the new pack if a download is updated while its pack is read', async () => {
      const files = three();
      const { downloads, search } = await openSearch(files);
      const readText = files.readText;
      let isUpdated = false;
      files.readText = async (path) => {
        if (path.includes('/a1/') && !isUpdated) {
          isUpdated = true;
          await downloads.remove('a1');
        }
        return readText(path);
      };
      expect(await search()).toMatchObject({ areas: ['a2', 'a3'], unreadable: [] });
      expect(state(downloads)).toEqual(['a2 complete', 'a3 complete']);
    });

    it('fails without blaming the packs if the package does not load', async () => {
      vi.spyOn(console, 'error').mockImplementation(() => undefined);
      const { downloads, search } = await openSearch(three(), () =>
        Promise.reject(new Error('no memory')),
      );
      expect(await search()).toMatchObject({ hasFailed: true, answer: null, areas: [] });
      expect(state(downloads)).toEqual(['a1 complete', 'a2 complete', 'a3 complete']);
    });

    it('fails if the list of downloads can not be read, or does not come', async () => {
      vi.spyOn(console, 'error').mockImplementation(() => undefined);
      const broken = new FakeDeviceFiles();
      broken.list = () => Promise.reject(new Error('no access'));
      const { search } = await openSearch(broken);
      expect(await search()).toMatchObject({ hasFailed: true, areas: [] });

      vi.useFakeTimers();
      try {
        const files = three();
        files.list = () => new Promise(() => undefined);
        TestBed.resetTestingModule();
        TestBed.configureTestingModule({
          providers: [...SERVER_PROVIDERS, ...provideDownloads(files)],
        });
        const downloads = TestBed.inject(Downloads);
        void downloads.load();
        const found = downloads.search(LONG);
        expect(found).toBeInstanceOf(Promise);
        await vi.advanceTimersByTimeAsync(3000);
        expect(await found).toMatchObject({ hasFailed: true, areas: [] });
      } finally {
        vi.useRealTimers();
      }
    });

    it('finds nothing outside of the app, and without downloads', async () => {
      expect((await openSearch(new FakeDeviceFiles(false))).downloads.search(LONG)).toBeNull();
      expect((await openSearch(new FakeDeviceFiles())).downloads.search(LONG)).toBeNull();
    });
  });

  it('never uses the files outside of the app', async () => {
    const files = new FakeDeviceFiles(false);
    files.list = () => Promise.reject(new Error('no plugin'));
    files.address = () => Promise.reject(new Error('no plugin'));
    const { downloads } = await openLoaded(files);
    await downloads.start('a1');
    await downloads.remove('a1');
    expect(downloads.answer({ kind: 'area', id: 'a1' })).toBeUndefined();
    expect(downloads.isAvailable).toBe(false);
    expect(console.error).not.toHaveBeenCalled();
  });
});
