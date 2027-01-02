import { Location } from '@angular/common';
import { HttpTestingController } from '@angular/common/http/testing';
import { Component } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter, withComponentInputBinding } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import mapAnswerFile from '../../../../fixtures/api/map.json';
import type { CragEntry, MapAnswer } from '../core/api-types';
import { MapTiles } from '../map/map-tiles';
import type { View } from '../map/map-view';
import {
  CONVERSION_PROVIDERS,
  FakeDownloads,
  FakeMapView,
  SERVER_PROVIDERS,
  choose,
  clean,
  fakeCrag,
  fakeDownload,
  fakeMap,
  mapName,
  provideBrowserParts,
  texts,
} from '../testing';
import { MapPage } from './map';

const answer: MapAnswer = mapAnswerFile;
const [other, madeUpWall, farWall] = answer.crags;
/** "Long Wall" contains only "Made-up Wall", and the region all three. */
const LONG_WALL = '00000000-0000-0000-0000-000000000001';
const REGION = '00000000-0000-0000-0000-000000000005';
const OFFLINE = "Can't reach the server. The map shows only your downloads.";
const NEEDS_NETWORK = 'This map needs a network. Download this area to use it offline.';
const NO_MAP = 'There is no map for this area yet.';

@Component({ template: '<h1>Elsewhere</h1>' })
class Elsewhere {}

async function open({
  area,
  downloads = new FakeDownloads(false),
  view = new FakeMapView(),
  state,
}: {
  area?: string;
  downloads?: FakeDownloads;
  view?: FakeMapView;
  state?: object;
} = {}) {
  provideBrowserParts();
  const routes = [
    { path: 'map', component: MapPage },
    { path: 'areas/:id', component: Elsewhere },
  ];
  TestBed.configureTestingModule({
    providers: [
      provideRouter(routes, withComponentInputBinding()),
      ...SERVER_PROVIDERS,
      ...CONVERSION_PROVIDERS,
      downloads.provider,
      view.provider,
    ],
  });
  const harness = await RouterTestingHarness.create();
  const router = TestBed.inject(Router);
  await router.navigateByUrl(area ? `/map?area=${area}` : '/map', { state });
  await settle();
  const page = harness.routeNativeElement as HTMLElement;
  const http = TestBed.inject(HttpTestingController);
  const request = () => http.expectOne('http://127.0.0.1:3000/v1/map');
  /** The promise of the map, and what follows. `whenStable` would wait for the server. */
  async function settle() {
    for (let turn = 0; turn < 4; turn++) {
      TestBed.tick();
      await new Promise((resolve) => setTimeout(resolve));
    }
  }
  const reply = async (change: Partial<MapAnswer> = {}) => {
    request().flush({ ...answer, ...change });
    await settle();
  };
  const fail = async () => {
    request().error(new ProgressEvent('error'));
    await settle();
  };
  const notes = () => texts(page.querySelectorAll('.note')).slice(0, -1);
  return { page, view, downloads, http, reply, fail, settle, notes, router, harness };
}

/** In the app, with a download of an area that has these crags. */
function inApp(...list: Parameters<typeof fakeDownload>[]): FakeDownloads {
  const downloads = new FakeDownloads();
  downloads.list.set(list.map((parts) => fakeDownload(...parts)));
  return downloads;
}

const withCrags = (area: string, crags: readonly CragEntry[], ids = [area]) => ({
  area,
  name: 'Kentucky',
  ids,
  crags,
  maps: [fakeMap(mapName('red-river-gorge'))],
});

const names = (crags: unknown) => (crags as readonly CragEntry[]).map(({ name }) => name);

describe('MapPage', () => {
  beforeEach(() => vi.spyOn(console, 'error').mockImplementation(() => undefined));
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  // ---------- The first view ----------

  it.each([
    ['is a crag', madeUpWall.id, [madeUpWall.name]],
    ['contains crags', LONG_WALL, [madeUpWall.name]],
    ['has its ID in capital letters', LONG_WALL.toUpperCase(), [madeUpWall.name]],
    ['contains all of them', REGION, [other.name, madeUpWall.name, farWall.name]],
  ])('starts with the crags of an area that %s', async (_, area, expected) => {
    const { page, view, reply, notes } = await open({ area });
    expect(page.querySelector('h1')?.textContent).toBe('Map');
    expect(clean(page.querySelector('[role="status"]'))).toBe('Loading…');
    expect(view.drawn).toHaveLength(0);
    await reply();
    expect(names(view.options.start)).toEqual(expected);
    expect(names(view.crags)).toHaveLength(3);
    expect(notes()).toEqual([]);
    expect(view.options.label).toBe('Map of the crags. All crags are also in the lists of areas.');
  });

  it('shows all crags for an area without any, and without an area', async () => {
    const none = await open({ area: 'elsewhere' });
    await none.reply();
    expect(names(none.view.options.start)).toHaveLength(3);
    expect(none.notes()).toEqual(['This area has no crags on the map.']);
    TestBed.resetTestingModule();
    const { view, reply, notes } = await open();
    await reply();
    expect(names(view.options.start)).toHaveLength(3);
    expect(notes()).toEqual([]);
  });

  it('starts at once with a download, also a larger one, and the view does not jump', async () => {
    const crags = [fakeCrag('a1', { above: ['k'] }), fakeCrag('b1', { above: ['x', 'k'] })];
    const downloads = inApp([withCrags('k', crags, ['k', 'x', 'a1', 'b1'])]);
    downloads.maps.set([mapName('red-river-gorge')]);
    const { view, reply, notes } = await open({ area: 'x', downloads });
    expect(names(view.options.start)).toEqual(['Crag b1']);
    expect(names(view.crags)).toEqual(['Crag a1', 'Crag b1']);
    await reply({ crags: [...answer.crags, fakeCrag('c1', { above: ['x'] })] });
    expect(view.drawn).toHaveLength(1);
    expect(view.remove).not.toHaveBeenCalled();
    expect(names(view.crags)).toHaveLength(6);
    // The server has new files.
    expect(view.reloadTiles).toHaveBeenCalled();
    expect(notes()).toEqual([]);
  });

  it('shows the downloads if the server does not answer', async () => {
    const downloads = inApp([withCrags('k', [fakeCrag('a1')])]);
    const { page, view, fail, notes } = await open({ area: 'elsewhere', downloads });
    expect(view.drawn).toHaveLength(0);
    await fail();
    expect(names(view.options.start)).toEqual(['Crag a1']);
    expect(notes()).toEqual([NEEDS_NETWORK, OFFLINE]);
    expect(page.querySelector('app-attribution')?.textContent).toContain('OpenStreetMap');
  });

  it('has the usual error without downloads, and tries again', async () => {
    const { page, view, fail, reply, settle } = await open({
      area: LONG_WALL,
      downloads: new FakeDownloads(),
    });
    await fail();
    expect(texts(page.querySelectorAll('h1'))).toEqual(["Can't reach the server"]);
    expect(view.drawn).toHaveLength(0);
    page.querySelector('button')?.click();
    await settle();
    expect(texts(page.querySelectorAll('h1'))).toEqual(['Map']);
    await reply();
    expect(names(view.options.start)).toEqual([madeUpWall.name]);
  });

  it('waits for the list of downloads only in the app, and only 3 seconds', async () => {
    const browser = new FakeDownloads(false);
    browser.listState.set('reading');
    const first = await open({ area: LONG_WALL, downloads: browser });
    await first.reply();
    expect(first.view.drawn).toHaveLength(1);

    TestBed.resetTestingModule();
    const downloads = new FakeDownloads();
    downloads.listState.set('reading');
    let giveUp: () => void = () => undefined;
    const original = globalThis.setTimeout;
    const timers = vi.spyOn(globalThis, 'setTimeout').mockImplementation(((
      run: () => void,
      delay?: number,
    ) => {
      if (delay !== 3000) return original(run, delay);
      giveUp = run;
      return 0;
    }) as typeof setTimeout);
    const second = await open({ area: LONG_WALL, downloads });
    timers.mockRestore();
    await second.reply();
    expect(second.view.drawn).toHaveLength(0);
    giveUp();
    await second.settle();
    expect(second.view.drawn).toHaveLength(1);
  });

  // ---------- The messages ----------

  const onMap = { crags: [{ ...madeUpWall, above: ['k'] }], maps: answer.maps };
  it.each([
    ['is in no download', inApp(), {}, [NEEDS_NETWORK]],
    ['is in a download with a map', inApp([withCrags('k', onMap.crags)]), {}, []],
    [
      'is in a download from before the maps',
      inApp([{ area: 'k', name: 'Kentucky', crags: undefined, maps: undefined }]),
      {},
      ['Your download of Kentucky has no map yet. Update it.'],
    ],
    ['has no map file', inApp(), { maps: [] }, [NO_MAP]],
    ['has no map file, in a browser', new FakeDownloads(false), { maps: [] }, [NO_MAP]],
    [
      'has no map file in its download either',
      inApp([{ ...withCrags('k', onMap.crags), maps: [] }]),
      { maps: [] },
      [NO_MAP],
    ],
    ['is shown in a browser', new FakeDownloads(false), {}, []],
  ])('says what is missing if the area %s', async (_, downloads, change, expected) => {
    const { reply, notes } = await open({ area: 'k', downloads });
    await reply({ ...onMap, ...change });
    expect(notes()).toEqual(expected);
  });

  it.each(['at the start', 'later'])(
    'says if the phone can not draw the map (%s)',
    async (when) => {
      const view = new FakeMapView();
      view.isBroken = when === 'at the start';
      const { page, reply, settle } = await open({ area: LONG_WALL, view });
      await reply();
      if (when === 'later') {
        view.options.failed('not drawn');
        await settle();
      }
      expect(clean(page.querySelector('[role="alert"]'))).toBe("This device can't show the map.");
      expect(page.querySelector('.stage')).toBeNull();
    },
  );

  it('says why there is no position, until there is one', async () => {
    const { page, view, reply, settle } = await open({ area: LONG_WALL });
    await reply();
    const note = async () => {
      await settle();
      return clean(page.querySelector('[role="alert"]'));
    };
    view.options.failed('not allowed');
    expect(await note()).toBe(
      'Beta Bank may not use your location. You can allow it in the settings of your phone.',
    );
    view.options.failed('no position');
    expect(await note()).toBe(
      'Your position is not known yet. Check that the location of your phone is on, and that Beta Bank may use the precise location.',
    );
    // The map is still there.
    expect(page.querySelector('.stage')).not.toBeNull();
    view.options.located();
    expect(await note()).toBe('');
  });

  // ---------- The crags ----------

  it('lists the crags near a tap', async () => {
    const { page, view, reply, settle } = await open({ area: REGION });
    await reply();
    const tap = async (...ids: string[]) => {
      view.options.chosen(ids);
      await settle();
      return texts(page.querySelectorAll('app-crag-row .row-name'));
    };
    const live = page.querySelector('[aria-live="polite"]');
    expect(await tap(madeUpWall.id)).toEqual(['Made-up Wall']);
    expect(live?.querySelectorAll('li')).toHaveLength(1);
    expect(await tap(farWall.id, other.id)).toEqual(['Other Wall', 'Far Wall']);
    expect(await tap()).toEqual([]);
  });

  // ---------- The back button ----------

  const saved: View = { latitude: 37.6, longitude: -83.6, zoom: 13.5 };

  it('starts with the view from before', async () => {
    const { view, reply } = await open({ area: LONG_WALL, state: { view: saved } });
    await reply();
    expect(view.options.start).toEqual(saved);
  });

  it('keeps the view in the history, and never in the address', async () => {
    const { view, reply } = await open({
      area: LONG_WALL,
      state: { view: { latitude: 'x' }, more: 1 },
    });
    await reply();
    expect(names(view.options.start)).toEqual([madeUpWall.name]);
    view.options.moved(saved);
    const location = TestBed.inject(Location);
    expect(location.getState()).toMatchObject({ view: saved, more: 1 });
    expect(location.path()).toBe(`/map?area=${LONG_WALL}`);
  });

  // ---------- The map itself ----------

  it('has the date of the oldest map that is drawn', async () => {
    const downloads = inApp();
    downloads.maps.set([mapName('gorge', '20270301')]);
    const { page, reply } = await open({ area: LONG_WALL, downloads });
    const [gorge, lana] = [mapName('gorge', '20261201'), mapName('lana', '20270101')];
    // That of the gorge on the server is older, but the one on the phone is drawn.
    await reply({ maps: [fakeMap(gorge), fakeMap(lana)] });
    expect(clean(page.querySelector('.credit'))).toBe(
      '© OpenStreetMap contributors, Protomaps, ESA WorldCover. 1 Jan 2027',
    );
    const links = [...page.querySelectorAll('p.small a')].map((link) => link.textContent?.trim());
    expect(links.slice(0, 5)).toEqual([
      '© OpenStreetMap contributors',
      'ODbL',
      'Protomaps',
      'ESA WorldCover',
      'CC BY 4.0',
    ]);
    // The text that ESA asks for, and that the data was changed.
    expect(clean(page.querySelector('p.small'))).toContain(
      '© ESA WorldCover project 2020 / Contains modified Copernicus Sentinel data (2020) processed by ESA WorldCover consortium, simplified by Protomaps',
    );
  });

  it.each([
    [null, 'm'],
    ['m', 'm'],
    ['ft', 'ft'],
  ] as const)('has a scale in the chosen unit (%s)', async (lengthUnit, unit) => {
    const opened = await open({ area: LONG_WALL });
    await choose({ lengthUnit });
    await opened.reply();
    expect(opened.view.options.unit).toBe(unit);
  });

  it('loads the tiles and the crags again when the network is back', async () => {
    const downloads = inApp([withCrags('k', [fakeCrag('a1', { above: ['k'] })])]);
    const { view, fail, reply, settle, notes } = await open({ area: 'k', downloads });
    await fail();
    expect(notes()).toEqual([OFFLINE]);
    view.reloadTiles.mockClear();
    const use = vi.spyOn(TestBed.inject(MapTiles), 'use');
    window.dispatchEvent(new Event('online'));
    // First the files, so that a broken one is tried again.
    expect(use).toHaveBeenCalledOnce();
    expect(use).toHaveBeenCalledBefore(view.reloadTiles);
    await settle();
    expect(view.reloadTiles).toHaveBeenCalled();
    await reply();
    expect(notes()).toEqual([]);
    expect(names(view.crags)).toHaveLength(4);
    expect(view.drawn).toHaveLength(1);
  });

  it('closes the map and its files when the climber leaves', async () => {
    const { view, reply, router, settle } = await open({ area: LONG_WALL });
    const clear = vi.spyOn(TestBed.inject(MapTiles), 'clear');
    await reply();
    await router.navigateByUrl('/areas/a1');
    await settle();
    expect(view.remove).toHaveBeenCalledOnce();
    expect(clear).toHaveBeenCalledOnce();
    view.reloadTiles.mockClear();
    window.dispatchEvent(new Event('online'));
    expect(view.reloadTiles).not.toHaveBeenCalled();
  });
});
