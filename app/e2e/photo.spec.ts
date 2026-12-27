import { Page, expect, test } from '@playwright/test';
import type { PhotoAnswer, PhotoLine } from '../src/app/core/api-types';
import {
  ANSWERS,
  PHOTO_PATH,
  WAY,
  climb,
  heading,
  photo,
  rowLink,
  serve,
  start,
  tooLow,
  walk,
} from './server';

// A phone. The photo has 412 × 309 pixels there, so its smallest image is wide enough.
test.use({ viewport: { width: 412, height: 860 }, deviceScaleFactor: 2, hasTouch: true });

const LONG = climb.route.id;
const RIGHT = photo.photo.lines[1].climb.id;

/** Positions on the photo, from 0 to 1. */
const ONLY_LONG = [0.3, 0.75] as const;
const SHARED = [0.5, 0.3] as const;
const EMPTY = [0.05, 0.1] as const;

/** Each test starts at "/", because the test server has no page at "/photo". */
async function openViewer(page: Page): Promise<void> {
  await start(page);
  await walk(page, WAY);
  await page.getByRole('link', { name: 'Photo with 2 climbs' }).click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(heading(page)).toHaveText(photo.photo.file);
  await expect(page.locator('.layer img')).toBeVisible();
}

/** Where a position of the photo is on the screen. */
async function onScreen(page: Page, [x, y]: readonly [number, number]) {
  const box = await page.locator('.layer').boundingBox();
  if (!box) throw new Error('the photo is not on the screen');
  return { x: box.x + x * box.width, y: box.y + y * box.height };
}

async function tap(page: Page, position: readonly [number, number]): Promise<void> {
  const { x, y } = await onScreen(page, position);
  await page.touchscreen.tap(x, y);
}

type Touch = readonly { readonly x: number; readonly y: number }[];

/** Moves the fingers from one position to another in ten steps. */
async function gesture(page: Page, from: Touch, to: Touch, whileDown?: () => Promise<void>) {
  const session = await page.context().newCDPSession(page);
  const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', touches: Touch) =>
    session.send('Input.dispatchTouchEvent', {
      type,
      touchPoints: touches.map(({ x, y }, id) => ({ x, y, id })),
    });
  await send('touchStart', from);
  for (let step = 1; step <= 10; step++) {
    const between = (a: number, b: number) => a + ((b - a) * step) / 10;
    const now = from.map(({ x, y }, i) => ({ x: between(x, to[i].x), y: between(y, to[i].y) }));
    await send('touchMove', now);
  }
  await whileDown?.();
  await send('touchEnd', []);
  await session.detach();
}

/** Spreads two fingers around a position of the photo until it is 4 times as large. */
async function zoomIn(
  page: Page,
  position: readonly [number, number],
  whileDown?: () => Promise<void>,
) {
  const { x, y } = await onScreen(page, position);
  const around = (gap: number) => [
    { x: x - gap / 2, y },
    { x: x + gap / 2, y },
  ];
  await gesture(page, around(30), around(120), whileDown);
}

const scale = async (page: Page) => {
  const box = await page.locator('.layer').boundingBox();
  return (box?.width ?? 0) / 412;
};
const expectScale = (page: Page, expected: number) =>
  expect.poll(() => scale(page)).toBeCloseTo(expected, 1);

/** The names in the list of the viewer. */
const names = (page: Page) => page.getByRole('dialog').locator('.row-name');
const expectHighlighted = (page: Page, ids: string[]) =>
  expect
    .poll(() =>
      page
        .getByRole('dialog')
        .locator('g.chosen')
        .evaluateAll((lines) => lines.map((line) => line.getAttribute('data-climb')).sort()),
    )
    .toEqual([...ids].sort());

test('from a climb to its photo, and back', async ({ page }) => {
  await serve(page);
  await openViewer(page);
  await expectHighlighted(page, [LONG]);
  await expect(names(page)).toHaveText(['Long']);
  await expect(page.getByRole('dialog')).toContainText('by Nobody & Sons');
  await expect(page.locator('dialog app-attribution')).toContainText('OpenStreetMap');
  await page.goBack();
  await expect(heading(page)).toHaveText('Long');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('a tap chooses the climbs near it, or none', async ({ page }) => {
  await serve(page);
  await openViewer(page);
  await tap(page, SHARED);
  await expect(names(page)).toHaveText(['Long', 'Right']);
  await expectHighlighted(page, [LONG, RIGHT]);
  await tap(page, ONLY_LONG);
  await expect(names(page)).toHaveText(['Long']);
  await expectHighlighted(page, [LONG]);
  await tap(page, EMPTY);
  await expect(names(page)).toHaveText(['Long', 'Right']);
  await expectHighlighted(page, []);

  // The choices are no pages of their own.
  await page.goBack();
  await expect(heading(page)).toHaveText('Long');
});

test('going back from a climb shows the same choice', async ({ page }) => {
  await serve(page);
  await openViewer(page);
  await tap(page, SHARED);
  await expect(names(page)).toHaveText(['Long', 'Right']);
  await rowLink(page, 'Long').click();
  await expect(heading(page)).toHaveText('Long');
  await page.goBack();
  await expect(heading(page)).toHaveText(photo.photo.file);
  await expect(names(page)).toHaveText(['Long', 'Right']);
  await expectHighlighted(page, [LONG, RIGHT]);
  // Close still leads to the page before the photo.
  await page.getByRole('button', { name: 'Close' }).click();
  await expect(heading(page)).toHaveText('Long');
  await page.goBack();
  await expect(heading(page)).toHaveText('Made-up Wall');
});

test('a tap after zooming chooses the same climb', async ({ page }) => {
  await serve(page);
  await openViewer(page);
  await tap(page, EMPTY);
  await tap(page, ONLY_LONG);
  await expectHighlighted(page, [LONG]);
  await tap(page, EMPTY);
  await expect(names(page)).toHaveCount(2);

  const before = await onScreen(page, ONLY_LONG);
  await zoomIn(page, ONLY_LONG);
  await expectScale(page, 4);
  // The place between the fingers stayed there.
  const after = await onScreen(page, ONLY_LONG);
  expect(Math.hypot(after.x - before.x, after.y - before.y)).toBeLessThan(2);
  // The lines keep their width.
  const width = await page
    .locator('dialog .course')
    .first()
    .evaluate((path) => parseFloat(getComputedStyle(path).strokeWidth));
  expect(width * (await scale(page))).toBeCloseTo(2.5, 1);
  await expect(names(page)).toHaveCount(2);
  await tap(page, ONLY_LONG);
  await expect(names(page)).toHaveText(['Long']);
  await expectHighlighted(page, [LONG]);
});

test('a drag that starts on a line moves the photo and chooses nothing', async ({ page }) => {
  await serve(page);
  await openViewer(page);
  await tap(page, EMPTY);
  await zoomIn(page, [0.5, 0.5]);
  await expectScale(page, 4);
  const from = await onScreen(page, [0.45, 0.5]);
  const to = { x: from.x + 60, y: from.y - 40 };
  await gesture(page, [from], [to]);
  const moved = await onScreen(page, [0.45, 0.5]);
  // Without the first pixels, which could still have been a tap.
  expect(moved.x - from.x).toBeGreaterThan(45);
  expect(from.y - moved.y).toBeGreaterThan(30);
  // Also not a little later.
  await page.waitForTimeout(200);
  await expectHighlighted(page, []);
  await expect(names(page)).toHaveCount(2);
});

test('a larger image is loaded only after the gesture', async ({ page }) => {
  const asked = await serve(page);
  await openViewer(page);
  const images = () => asked.filter((url) => url.includes('px-Made-up_Wall.jpg'));
  const smallest = photo.photo.images[0].url;
  expect(new Set(images())).toEqual(new Set([smallest]));
  await zoomIn(page, [0.5, 0.5], async () => {
    await page.waitForTimeout(300);
    expect(new Set(images())).toEqual(new Set([smallest]));
  });
  await expect(page.locator('.layer img')).toHaveAttribute('src', photo.photo.images[2].url);
  expect(images()).not.toContain(photo.photo.images[1].url);
});

test('the keyboard is enough for everything in the viewer', async ({ page }) => {
  await serve(page);
  await openViewer(page);
  await expect(heading(page)).toBeFocused();
  const active = () =>
    page.evaluate(() => {
      const element = document.activeElement;
      if (!element || element === document.body) return '';
      const label = element.getAttribute('aria-label') ?? element.textContent ?? '';
      const isInside = !!element.closest('dialog');
      return `${isInside ? '' : 'OUTSIDE '}${label.replace(/\s+/g, ' ').trim()}`;
    });
  const tabTo = async (name: string) => {
    for (let steps = 0; steps < 25; steps++) {
      await page.keyboard.press('Tab');
      const now = await active();
      expect(now).not.toContain('OUTSIDE');
      if (now.startsWith(name)) return;
    }
    throw new Error(`Tab does not reach ${name}`);
  };
  await tabTo('All 2 climbs');
  await page.keyboard.press('Enter');
  await expect(names(page)).toHaveCount(2);
  await tabTo('Show Right');
  await page.keyboard.press('Enter');
  await expectHighlighted(page, [RIGHT]);
  await tabTo('Close');
  await tabTo('Zoom in');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await expectScale(page, 2.25);
  await tabTo('Photo.');
  const before = await onScreen(page, [0.5, 0.5]);
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await onScreen(page, [0.5, 0.5])).x).toBeCloseTo(before.x - 48, 0);
  await tabTo('Zoom out');
  await page.keyboard.press('Enter');
  await expectScale(page, 1.5);

  // From the row of a climb to its page, back, and out of the viewer.
  await tabTo('All 2 climbs');
  await page.keyboard.press('Enter');
  await tabTo('Long');
  await page.keyboard.press('Enter');
  await expect(heading(page)).toHaveText('Long');
  await page.goBack();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(heading(page)).toHaveText('Long');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('without any image, the page says so and the climbs can be opened', async ({ page }) => {
  await serve(page, ANSWERS, () => true);
  await start(page);
  await walk(page, WAY);
  const message = 'This photo could not be loaded.';
  const link = page.getByRole('link', { name: message }).first();
  await link.click();
  await expect(page.getByRole('dialog').getByText(message)).toBeVisible();
  await expect(page.locator('dialog app-photo-credit')).toBeVisible();
  await page.getByRole('button', { name: 'All 2 climbs on this photo' }).click();
  await expect(names(page)).toHaveText(['Long', 'Right']);
  await rowLink(page, 'Long').click();
  await expect(heading(page)).toHaveText('Long');
});

test('the smaller image stays if only the larger one fails', async ({ page }) => {
  const [smallest, , largest] = photo.photo.images;
  const asked = await serve(page, ANSWERS, (url) => url === largest.url);
  await openViewer(page);
  await zoomIn(page, [0.5, 0.5]);
  await expect.poll(() => asked).toContain(largest.url);
  await page.waitForTimeout(200);
  await expect(page.locator('.layer img')).toHaveAttribute('src', smallest.url);
  await expect(page.locator('.layer img')).toBeVisible();
  await expect(page.getByText('could not be loaded')).toHaveCount(0);
});

test('without beta-core, the lines are there and the list works', async ({ page }) => {
  await serve(page);
  await page.route('**/*.wasm', (route) => route.abort());
  await openViewer(page);
  await expect(page.locator('dialog g.line')).toHaveCount(2);
  await tap(page, EMPTY);
  await page.waitForTimeout(200);
  await expectHighlighted(page, [LONG]);
  await page.getByRole('button', { name: 'All 2 climbs on this photo' }).click();
  await page.getByRole('button', { name: 'Show Right' }).click();
  await expectHighlighted(page, [RIGHT]);
});

test('seven climbs fit into a small window', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  const [first] = photo.photo.lines;
  const lines = Array.from({ length: 7 }, (_, number): PhotoLine => {
    const name = `Climb ${number} with a name that is quite long`;
    return {
      ...first,
      climb: { ...first.climb, id: number ? `${LONG}-${number}` : LONG, name },
      tag: `wikimedia_commons:${number + 2}:path`,
      is_older_than_photo: true,
    };
  });
  const answer: PhotoAnswer = { ...photo, photo: { ...photo.photo, lines } };
  await serve(page, new Map(ANSWERS).set(PHOTO_PATH, answer));
  await openViewer(page);
  await page.getByRole('button', { name: 'All 7 climbs on this photo' }).click();
  await expect(names(page)).toHaveCount(7);
  const visible = await page.locator('dialog').evaluate((dialog) => {
    const box = (selector: string) => {
      const { top, bottom } = dialog.querySelector(selector)!.getBoundingClientRect();
      return { top, bottom };
    };
    return { stage: box('.stage'), credit: box('app-photo-credit'), rest: box('.rest') };
  });
  expect(visible.stage.bottom - visible.stage.top).toBeGreaterThanOrEqual(284);
  expect(visible.credit.top).toBeGreaterThanOrEqual(visible.stage.bottom);
  expect(visible.credit.bottom).toBeLessThanOrEqual(568);
  // The list is still there, and scrolls.
  expect(visible.rest.bottom - visible.rest.top).toBeGreaterThan(80);
  expect(visible.rest.bottom).toBeLessThanOrEqual(568);
  await rowLink(page, 'Climb 6 with a name that is quite long').scrollIntoViewIfNeeded();
  await expect(rowLink(page, 'Climb 6 with a name that is quite long')).toBeInViewport();

  // Nothing is wider than the window or its own box.
  const cutOff = await page.locator('dialog *').evaluateAll((all) =>
    all
      .filter(
        (element) => !element.closest('.stage, app-icon') && !element.closest('.visually-hidden'),
      )
      .filter(
        (element) =>
          element.getBoundingClientRect().right > innerWidth + 0.5 ||
          (element.scrollWidth > element.clientWidth + 1 &&
            getComputedStyle(element).display !== 'inline'),
      )
      .map((element) => element.outerHTML.slice(0, 80)),
  );
  expect(cutOff).toEqual([]);
  expect(await tooLow(page)).toEqual([]);
});
