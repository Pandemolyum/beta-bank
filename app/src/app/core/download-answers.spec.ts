import { HttpTestingController } from '@angular/common/http/testing';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import {
  FakeDeviceFiles,
  FakePack,
  SERVER_PROVIDERS,
  fakeContents,
  provideDownloads,
  putDownload,
} from '../testing';
import { downloadedAtOf } from './download-answers';
import { Downloads } from './downloads';
import { Server, answerOf } from './server';

const URL = 'http://127.0.0.1:3000/v1';
const OLD = '2026-01-01T00:00:00.000Z';
const NEW = '2026-02-01T00:00:00.000Z';

/** An area with a climb, a photo and an old ID of the climb. */
const pack = (name: string, area = 'a1'): FakePack => ({
  contents: fakeContents({ area, ids: [area, 'c1', 'c1-old', 'other'], photos: ['A b.jpg'] }),
  answers: {
    [`area ${area}`]: { name },
    'route c1': { name: `climb of ${name}` },
    'route C1': { name: `climb of ${name}` },
    'route c1-old': { name: `climb of ${name}` },
    'photo A b.jpg': { name: `photo of ${name}`, url: 'images/x.jpg' },
  },
});

function open(files: FakeDeviceFiles) {
  TestBed.configureTestingModule({ providers: [...SERVER_PROVIDERS, ...provideDownloads(files)] });
  const downloads = TestBed.inject(Downloads);
  const http = TestBed.inject(HttpTestingController);
  /** What a new page does. */
  const ask = (what: 'area' | 'climb' | 'photo', id: string) => {
    const resource = TestBed.runInInjectionContext(() => TestBed.inject(Server)[what](signal(id)));
    const [answer, date] = [answerOf<unknown>(resource), downloadedAtOf(resource)];
    TestBed.tick();
    return { resource, answer, date };
  };
  const settled = async ({ resource }: ReturnType<typeof ask>) => {
    await vi.waitFor(() => expect(resource.isLoading()).toBe(false), { interval: 1 });
  };
  return { downloads, http, ask, settled };
}

describe('answerFromDownload', () => {
  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
  });

  afterEach(() => {
    TestBed.inject(HttpTestingController).verify();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it.each([
    ['area', 'a1', { name: 'One' }],
    ['climb', 'c1', { name: 'climb of One' }],
    ['climb', 'c1-old', { name: 'climb of One' }],
    ['climb', 'C1', { name: 'climb of One' }],
    ['photo', 'A b.jpg', { name: 'photo of One', url: '/files/downloads/images/x.jpg' }],
  ] as const)('answers for the %s %s without a request', async (what, id, expected) => {
    const files = new FakeDeviceFiles();
    putDownload(files, pack('One'), OLD);
    const { downloads, ask, settled } = open(files);
    // The first page asks before the downloads are read.
    const asked = ask(what, id);
    await downloads.load();
    await settled(asked);
    expect(asked.answer()).toEqual(expected);
    expect(asked.date()).toBe(OLD);
  });

  it('asks the server for an area above, and for the ID of a climb as an area', async () => {
    const files = new FakeDeviceFiles();
    putDownload(files, pack('One'), OLD);
    const { downloads, http, ask, settled } = open(files);
    await downloads.load();
    for (const id of ['above', 'c1']) {
      const asked = ask('area', id);
      const request = await vi.waitFor(() => http.expectOne(`${URL}/areas/${id}`), { interval: 1 });
      request.flush({ name: 'from the server' });
      await settled(asked);
      expect(asked.answer()).toEqual({ name: 'from the server' });
      expect(asked.date()).toBeNull();
    }
  });

  it('takes the newest of two downloads that have the climb', async () => {
    const files = new FakeDeviceFiles();
    putDownload(files, pack('New', 'a2'), NEW);
    putDownload(files, pack('Old'), OLD);
    const { downloads, ask, settled } = open(files);
    await downloads.load();
    const asked = ask('climb', 'c1');
    await settled(asked);
    expect(asked.answer()).toEqual({ name: 'climb of New' });
    expect(asked.date()).toBe(NEW);
  });

  it('takes the other one if the newest can not be read', async () => {
    const files = new FakeDeviceFiles();
    putDownload(files, pack('New', 'a2'), NEW);
    putDownload(files, pack('Old'), OLD);
    files.files.set(`downloads/a2/pack-${Date.parse(NEW)}.json`, '<html>');
    const { downloads, ask, settled } = open(files);
    await downloads.load();
    expect(downloads.list().map(({ state }) => state)).toEqual(['complete', 'complete']);
    const asked = ask('climb', 'c1');
    await settled(asked);
    expect(asked.answer()).toEqual({ name: 'climb of Old' });
    expect(asked.date()).toBe(OLD);
    expect(downloads.list().map(({ area, state }) => `${area} ${state}`)).toEqual([
      'a1 complete',
      'a2 unreadable',
    ]);
  });

  it('answers at once if the pack is in memory', async () => {
    const files = new FakeDeviceFiles();
    putDownload(files, pack('One'), OLD);
    const { downloads, ask, settled } = open(files);
    await downloads.load();
    await settled(ask('area', 'a1'));
    expect(downloads.answer({ kind: 'route', id: 'c1' })).toEqual({
      body: { name: 'climb of One' },
      downloadedAt: OLD,
    });
    // Nothing is read twice, and `keepAnswers` has nothing: a deleted download is gone.
    expect(files.read.filter((path) => path.includes('pack'))).toHaveLength(1);
    await downloads.remove('a1');
    ask('area', 'a1');
    TestBed.inject(HttpTestingController).expectOne(`${URL}/areas/a1`);
  });

  it('asks the server after 3 seconds if the downloads are not known', async () => {
    vi.useFakeTimers();
    const files = new FakeDeviceFiles();
    files.list = () => new Promise(() => undefined);
    const { downloads, http, ask } = open(files);
    void downloads.load();
    ask('area', 'a1');
    await vi.advanceTimersByTimeAsync(2999);
    http.expectNone(`${URL}/areas/a1`);
    await vi.advanceTimersByTimeAsync(1);
    http.expectOne(`${URL}/areas/a1`);
  });

  it('answers from the new pack if the old one is replaced while it is read', async () => {
    const files = new FakeDeviceFiles();
    putDownload(files, pack('Old'), OLD);
    const { downloads, http } = open(files);
    await downloads.load();
    // The file is gone when the page wants to read it.
    let goOn: () => void = () => undefined;
    const readText = files.readText;
    files.readText = async (path) => {
      await new Promise<void>((resolve) => (goOn = resolve));
      files.readText = readText;
      return readText(path);
    };
    const answer = downloads.answer({ kind: 'area', id: 'a1' });
    const done = downloads.start('a1');
    const request = await vi.waitFor(() => http.expectOne(`${URL}/packs/a1`), { interval: 1 });
    request.flush(JSON.stringify(pack('New')));
    await done;
    goOn();
    expect((await answer)?.body).toEqual({ name: 'New' });
    expect(downloads.list()[0].state).toBe('complete');
  });

  it('never uses the plugin outside of the app', () => {
    const files = new FakeDeviceFiles(false);
    const { http, ask } = open(files);
    ask('area', 'a1');
    http.expectOne(`${URL}/areas/a1`);
  });
});
