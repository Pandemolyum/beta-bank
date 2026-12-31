import { Location } from '@angular/common';
import { HttpTestingController } from '@angular/common/http/testing';
import { Component } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { Title } from '@angular/platform-browser';
import { Router, provideRouter, withComponentInputBinding } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import photoFile from '../../../../fixtures/api/photo.json';
import { Photo, PhotoAnswer } from '../core/api-types';
import { BETA_CORE_LOADER, BetaCoreApi } from '../core/beta-core';
import {
  CONVERSION_PROVIDERS,
  SERVER_PROVIDERS,
  fakeBetaCore,
  loadBetaCore,
  provideBrowserParts,
  texts,
  visibleText,
} from '../testing';
import { IMAGE_LOADER, PhotoPage } from './photo';

const answer: PhotoAnswer = photoFile;
const [long, right] = answer.photo.lines;
const [LONG, RIGHT] = [long.climb.id, right.climb.id];
const ADDRESS = '/photo?file=Made-up%20Wall.jpg';

@Component({ template: '' })
class Empty {}

interface Options {
  address?: string;
  photo?: Partial<Photo>;
  /** The distance of a tap to the line of "Long", and to that of "Right". */
  distances?: [number, number];
  /** An address with "3840px" fails, for example. */
  failing?: string;
  isCoreLoaded?: boolean;
  state?: Record<string, unknown>;
}

async function open(options: Options = {}) {
  const { address = ADDRESS, photo = {}, distances = [0, 0], isCoreLoaded = true } = options;
  const resize = provideBrowserParts();
  const lineDistance = vi.fn<BetaCoreApi['lineDistance']>((points) =>
    points[0] === long.points[0].x ? distances[0] : distances[1],
  );
  const loadImage = vi.fn(async (url: string) => {
    if (options.failing && url.includes(options.failing)) throw new Error('not loaded');
  });
  TestBed.configureTestingModule({
    providers: [
      provideRouter(
        [
          { path: 'photo', component: PhotoPage },
          { path: '**', component: Empty },
        ],
        withComponentInputBinding(),
      ),
      ...SERVER_PROVIDERS,
      ...CONVERSION_PROVIDERS,
      { provide: BETA_CORE_LOADER, useValue: async () => fakeBetaCore(undefined, lineDistance) },
      { provide: IMAGE_LOADER, useValue: loadImage },
    ],
  });
  if (isCoreLoaded) await loadBetaCore();
  const harness = await RouterTestingHarness.create();
  document.body.append(harness.fixture.nativeElement);
  await TestBed.inject(Router).navigateByUrl(address, { state: options.state });
  TestBed.tick();
  const http = TestBed.inject(HttpTestingController);
  http
    .expectOne('http://127.0.0.1:3000/v1/photos/Made-up%20Wall.jpg')
    .flush({ ...answer, photo: { ...answer.photo, ...photo } });
  const stable = () => harness.fixture.whenStable();
  await stable();
  const page = harness.routeNativeElement as HTMLElement;
  return { page, stable, resize, loadImage, lineDistance };
}

type Opened = Awaited<ReturnType<typeof open>>;

function pointer(page: HTMLElement, type: string, x: number, y: number, pointerId = 1) {
  const event = new PointerEvent(type, { clientX: x, clientY: y, pointerId, bubbles: true });
  page.querySelector('.stage')?.dispatchEvent(event);
}

async function tap({ page, stable }: Opened, x = 200, y = 150) {
  pointer(page, 'pointerdown', x, y);
  pointer(page, 'pointermove', x + 3, y);
  pointer(page, 'pointerup', x + 3, y);
  await stable();
}

const rows = (page: HTMLElement) => texts(page.querySelectorAll('.row-name'));
const highlighted = (page: HTMLElement) =>
  [...page.querySelectorAll('.chosen')].map((line) => line.getAttribute('data-climb'));
const button = (page: HTMLElement, name: string) =>
  [...page.querySelectorAll('button')].find(
    (button) => (button.getAttribute('aria-label') ?? button.textContent?.trim()) === name,
  );
const layer = (page: HTMLElement) =>
  page.querySelector<HTMLElement>('.layer')?.style.transform ?? '';
const url = () => TestBed.inject(Router).url;

describe('PhotoPage', () => {
  it('shows the photo with its credit, all climbs, the markers and the attribution', async () => {
    const { page } = await open();
    expect(page.querySelector('dialog')?.open).toBe(true);
    const heading = page.querySelector('h1');
    expect(heading?.textContent).toBe('Made-up Wall.jpg');
    expect(document.activeElement).toBe(heading);
    expect(TestBed.inject(Title).getTitle()).toBe('Made-up Wall.jpg · Beta Bank');
    expect(page.querySelector('img')?.alt).toBe('Photo with 2 climbs');
    expect(rows(page)).toEqual(['Long', 'Right']);
    expect(highlighted(page)).toEqual([]);
    expect(button(page, 'All 2 climbs on this photo')).toBeUndefined();
    expect(page.querySelector('app-photo-credit')?.textContent).toContain('Nobody & Sons');
    expect(page.querySelector('app-attribution')?.textContent).toContain('OpenStreetMap');
    // The unknown marker has no name.
    expect(visibleText(page)).toContain(
      'Markers: B bolt, A anchor, P piton, S sling, U unfinished. Not confirmed',
    );
    expect(page.querySelector('app-mark.warning')?.textContent).not.toContain('newer');
  });

  it('says that a download has no image, with the credit and the climbs', async () => {
    const { page, loadImage } = await open({ photo: { images: [] } });
    expect(page.querySelector('.stage img')).toBeNull();
    expect(visibleText(page.querySelector('.not-loaded'))).toBe(
      'There is no image of this photo in your download.',
    );
    expect(page.querySelector('app-photo-credit')?.textContent).toContain('Nobody & Sons');
    expect(rows(page)).toEqual(['Long', 'Right']);
    expect(loadImage).not.toHaveBeenCalled();
  });

  it('starts with the climb of the address, and ignores climbs that are not on it', async () => {
    const { page } = await open({ address: `${ADDRESS}&climb=x,${RIGHT}` });
    expect(rows(page)).toEqual(['Right']);
    expect(highlighted(page)).toEqual([RIGHT]);
    expect(button(page, 'All 2 climbs on this photo')).toBeDefined();
  });

  it.each([
    [[3, 60], [LONG]],
    [
      [3, 11],
      [LONG, RIGHT],
    ],
    // Only 8 pixels more than the nearest one.
    [[3, 11.1], [LONG]],
    [[24, 60], [LONG]],
    [
      [20, 24],
      [LONG, RIGHT],
    ],
    // Not more than 24, also if it is almost as near.
    [[20, 24.1], [LONG]],
    [[24.1, 60], []],
  ] as [[number, number], string[]][])(
    'chooses what is near a tap (%j)',
    async (distances, expected) => {
      const opened = await open({ distances, address: `${ADDRESS}&climb=${RIGHT}` });
      await tap(opened);
      expect(highlighted(opened.page).sort()).toEqual([...expected].sort());
      const climb = expected.length ? `&climb=${expected.join(',')}` : '';
      expect(decodeURIComponent(url())).toBe(`/photo?file=Made-up Wall.jpg${climb}`);
      expect(rows(opened.page)).toHaveLength(expected.length || 2);
    },
  );

  it('measures in pixels of the screen, also after zooming', async () => {
    const opened = await open();
    await tap(opened, 100, 75);
    const [points, ...position] = opened.lineDistance.mock.calls[0];
    expect([...points.slice(0, 4)]).toEqual([0.2, 0.9, 0.4, 0.6]);
    expect(position).toEqual([103 / 400, 0.25, 400, 300]);

    button(opened.page, 'Zoom in')?.click();
    await opened.stable();
    opened.lineDistance.mockClear();
    // The middle of the stage is still the middle of the photo.
    await tap(opened, 197, 150);
    expect(opened.lineDistance.mock.calls[0].slice(1)).toEqual([0.5, 0.5, 600, 450]);
  });

  it('chooses nothing with a drag, and follows the finger', async () => {
    const { page, stable, lineDistance } = await open();
    button(page, 'Zoom in')?.click();
    await stable();
    expect(layer(page)).toBe('translate(-100px, -75px) scale(1.5)');
    pointer(page, 'pointerdown', 100, 100);
    pointer(page, 'pointermove', 109, 100);
    pointer(page, 'pointermove', 100, 90);
    // Back at the start, but it moved.
    pointer(page, 'pointermove', 100, 100);
    pointer(page, 'pointermove', 120, 90);
    pointer(page, 'pointerup', 120, 90);
    await stable();
    expect(layer(page)).toBe('translate(-80px, -85px) scale(1.5)');
    expect(lineDistance).not.toHaveBeenCalled();
  });

  it('zooms with two fingers, and does not take that for a tap', async () => {
    const { page, stable, lineDistance } = await open();
    pointer(page, 'pointerdown', 180, 150, 1);
    pointer(page, 'pointerdown', 220, 150, 2);
    pointer(page, 'pointermove', 160, 150, 1);
    pointer(page, 'pointermove', 240, 150, 2);
    pointer(page, 'pointerup', 160, 150, 1);
    pointer(page, 'pointerup', 240, 150, 2);
    await stable();
    expect(layer(page)).toBe('translate(-200px, -150px) scale(2)');
    expect(lineDistance).not.toHaveBeenCalled();
  });

  it('keeps the place under the fingers, also if the photo was centred for a moment', async () => {
    // 400 × 100 pixels in a stage of 400 × 300.
    const { page, stable } = await open({ photo: { width: 4000, height: 1000 } });
    expect(layer(page)).toBe('translate(0px, 100px) scale(1)');
    // At the lower edge of the photo.
    pointer(page, 'pointerdown', 180, 200, 1);
    pointer(page, 'pointerdown', 220, 200, 2);
    // Twice as large, it is still less high than the stage.
    pointer(page, 'pointermove', 160, 200, 1);
    pointer(page, 'pointermove', 240, 200, 2);
    await stable();
    expect(layer(page)).toBe('translate(-200px, 50px) scale(2)');
    pointer(page, 'pointermove', 80, 200, 1);
    pointer(page, 'pointermove', 320, 200, 2);
    await stable();
    // 600 pixels high, with its lower edge at the bottom of the stage.
    expect(layer(page)).toBe('translate(-1000px, -300px) scale(6)');
    // One finger left: it goes on from here.
    pointer(page, 'pointerup', 80, 200, 1);
    pointer(page, 'pointermove', 300, 230, 2);
    pointer(page, 'pointerup', 300, 230, 2);
    await stable();
    expect(layer(page)).toBe('translate(-1020px, -270px) scale(6)');
  });

  it('moves with the arrow keys, and stops at the edge', async () => {
    const { page, stable } = await open();
    for (let i = 0; i < 2; i++) button(page, 'Zoom in')?.click();
    await stable();
    const press = async (key: string) => {
      const event = new KeyboardEvent('keydown', { key, cancelable: true });
      page.querySelector('.stage')?.dispatchEvent(event);
      await stable();
      return event.defaultPrevented;
    };
    expect(layer(page)).toBe('translate(-250px, -187.5px) scale(2.25)');
    expect(await press('ArrowRight')).toBe(true);
    expect(await press('ArrowDown')).toBe(true);
    expect(layer(page)).toBe('translate(-298px, -235.5px) scale(2.25)');
    expect(await press('ArrowLeft')).toBe(true);
    expect(await press('ArrowUp')).toBe(true);
    expect(layer(page)).toBe('translate(-250px, -187.5px) scale(2.25)');
    expect(await press('Tab')).toBe(false);
    for (let i = 0; i < 20; i++) await press('ArrowLeft');
    expect(layer(page)).toBe('translate(0px, -187.5px) scale(2.25)');
  });

  it('keeps the middle of the photo if the window changes', async () => {
    const { page, stable, resize } = await open();
    button(page, 'Zoom in')?.click();
    resize({ width: 800, height: 600 });
    await stable();
    expect(layer(page)).toBe('translate(-200px, -150px) scale(1.5)');
  });

  it('chooses one climb with its button, and all of them again', async () => {
    const { page, stable } = await open();
    button(page, 'Show Right')?.click();
    await stable();
    expect(rows(page)).toEqual(['Right']);
    expect(highlighted(page)).toEqual([RIGHT]);
    button(page, 'All 2 climbs on this photo')?.click();
    await stable();
    expect(rows(page)).toEqual(['Long', 'Right']);
    expect(decodeURIComponent(url())).toBe('/photo?file=Made-up Wall.jpg');
    // The button is gone, so the list has the focus.
    expect(document.activeElement).toBe(page.querySelector('ul.rows'));
  });

  it('marks each climb whose line may be wrong', async () => {
    const lines = [long, { ...right, is_older_than_photo: true }];
    const { page } = await open({ photo: { lines } });
    expect(visibleText(page.querySelector('.rest app-mark'))).toBe(
      'This photo is newer than some of its lines. They may be in the wrong place.',
    );
    const marks = [...page.querySelectorAll('li')].map((row) =>
      texts(row.querySelectorAll('.row-details > *')).includes('Line may be wrong'),
    );
    expect(marks).toEqual([false, true]);
  });

  it('has no line about markers without one', async () => {
    const points = long.points.map((point) => ({ ...point, marker: null }));
    const { page } = await open({ photo: { lines: [{ ...long, points }] } });
    expect(page.textContent).not.toContain('Markers');
  });

  it('loads a larger image only after a gesture, and keeps the old one until then', async () => {
    const { page, stable, loadImage } = await open();
    const width = () => page.querySelector('img')?.getAttribute('width');
    const shown = [];
    expect(loadImage).not.toHaveBeenCalled();
    pointer(page, 'pointerdown', 180, 150, 1);
    pointer(page, 'pointerdown', 220, 150, 2);
    pointer(page, 'pointermove', 100, 150, 1);
    pointer(page, 'pointermove', 300, 150, 2);
    await stable();
    // The stage has 400 pixels, and jsdom a pixel ratio of 1.
    expect(loadImage).not.toHaveBeenCalled();
    shown.push(width());
    pointer(page, 'pointerup', 100, 150, 1);
    pointer(page, 'pointerup', 300, 150, 2);
    await vi.waitFor(() => expect(width()).toBe('3840'));
    expect(shown).toEqual(['960']);
    expect(loadImage.mock.calls.map(([url]) => url)).toEqual([answer.photo.images[2].url]);
  });

  it('keeps the smaller image without a message if the larger one fails', async () => {
    const { page, stable, loadImage } = await open({ failing: '3840px' });
    for (let i = 0; i < 5; i++) button(page, 'Zoom in')?.click();
    await stable();
    expect(loadImage).toHaveBeenCalledOnce();
    expect(page.querySelector('img')?.getAttribute('width')).toBe('960');
    expect(page.textContent).not.toContain('could not be loaded');
  });

  it('says that no image can be loaded, and the list still works', async () => {
    const { page, stable } = await open();
    page.querySelector('img')?.dispatchEvent(new Event('error'));
    await stable();
    expect(page.querySelector('.stage')?.textContent).toContain('This photo could not be loaded.');
    expect(page.querySelector('img')).toBeNull();
    button(page, 'Show Long')?.click();
    await stable();
    expect(rows(page)).toEqual(['Long']);
  });

  it('has lines and a list without beta-core, and a tap does nothing', async () => {
    const opened = await open({ isCoreLoaded: false, address: `${ADDRESS}&climb=${LONG}` });
    await tap(opened);
    expect(highlighted(opened.page)).toEqual([LONG]);
    expect(opened.page.querySelectorAll('app-photo-lines .line')).toHaveLength(2);
    expect(rows(opened.page)).toEqual(['Long']);
  });

  it('goes back if there was a page before, and otherwise to the start', async () => {
    const { page, stable } = await open();
    const back = vi.spyOn(TestBed.inject(Location), 'back');
    button(page, 'Close')?.click();
    await stable();
    expect(url()).toBe('/');
    expect(back).not.toHaveBeenCalled();
  });

  it('goes back with Escape, also after a choice', async () => {
    const { page, stable } = await open({ state: { hasPageBefore: true } });
    button(page, 'Show Long')?.click();
    await stable();
    const back = vi.spyOn(TestBed.inject(Location), 'back').mockImplementation(() => undefined);
    const escape = new Event('cancel', { cancelable: true });
    page.querySelector('dialog')?.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(true);
    // The browser can close the dialog itself, but that is still one step back.
    page.querySelector('dialog')?.dispatchEvent(new Event('close'));
    expect(back).toHaveBeenCalledOnce();
  });

  it('says if there is no such photo', async () => {
    provideBrowserParts();
    TestBed.configureTestingModule({
      providers: [provideRouter([]), ...SERVER_PROVIDERS, ...CONVERSION_PROVIDERS],
    });
    const fixture = TestBed.createComponent(PhotoPage);
    fixture.componentRef.setInput('file', 'x');
    TestBed.tick();
    TestBed.inject(HttpTestingController)
      .expectOne('http://127.0.0.1:3000/v1/photos/x')
      .flush({ error: 'not found' }, { status: 404, statusText: 'Not Found' });
    await fixture.whenStable();
    const page = fixture.nativeElement as HTMLElement;
    expect(page.querySelector('h1')?.textContent).toBe('No photo found at this address');
    expect(button(page, 'Close')).toBeDefined();
    expect(button(page, 'Zoom in')).toBeUndefined();
  });
});
