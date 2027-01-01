import { Page, expect, test } from '@playwright/test';
import { asApp } from './device';
import { heading, mapLink, rowLink, serve, start, stop, tooLow, walk } from './server';

const stage = (page: Page) => page.locator('.map');
const canvas = (page: Page) => page.locator('canvas.maplibregl-canvas');
const LABEL = 'Map of the crags. All crags are also in the lists of areas.';

/** The map has drawn tiles and points, and nothing moves any more. */
async function expectDrawn(page: Page): Promise<void> {
  for (const name of ['data-tiles', 'data-points']) {
    await expect(stage(page)).toHaveAttribute(name, /^[1-9]\d*$/);
  }
}

/** The view that the page remembers for the back button. */
const view = (page: Page) =>
  page.evaluate(() => (history.state as { view?: Record<string, number> } | null)?.view);

/** From "Long Wall", because "Far Wall" is outside of the small map file. */
async function openMap(page: Page): Promise<void> {
  await start(page);
  await walk(page, ['Long Wall']);
  await mapLink(page).click();
  await expect(heading(page)).toHaveText('Map');
}

async function tapMiddle(page: Page): Promise<void> {
  const box = await canvas(page).boundingBox();
  if (!box) throw new Error('no map');
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
}

test('leads from an area to its map, and from a point to the crag', async ({ page }) => {
  const problems: string[] = [];
  page.on('console', (message) => {
    if (['error', 'warning'].includes(message.type())) problems.push(message.text());
  });
  const asked = await serve(page);
  await openMap(page);
  await expectDrawn(page);
  await expect(canvas(page)).toHaveAttribute('aria-label', LABEL);
  await expect(page.locator('.credit')).toHaveText(
    '© OpenStreetMap contributors, Protomaps, ESA WorldCover. 1 Jan 2027',
  );
  await tapMiddle(page);
  await expect(page.locator('app-crag-row')).toHaveCount(1);
  await expect(rowLink(page, 'Made-up Wall')).toContainText('5 climbs');
  await rowLink(page, 'Made-up Wall').click();
  await expect(heading(page)).toHaveText('Made-up Wall');
  expect(asked.filter((path) => path === '/v1/map')).toHaveLength(1);
  // WebGL on the processor is slow, and Chromium says so.
  expect(problems.filter((text) => !/GPU stall|GL Driver/.test(text))).toEqual([]);
});

test('going back leads to the same view of the map', async ({ page }) => {
  await serve(page);
  await openMap(page);
  await expectDrawn(page);
  const box = await canvas(page).boundingBox();
  if (!box) throw new Error('no map');
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  // A bit to the side, so that the point is still on the screen.
  await page.mouse.move(x, y + 60);
  await page.mouse.down();
  await page.mouse.move(x + 50, y + 90, { steps: 5 });
  // Without this, the map would go on for a moment.
  await page.waitForTimeout(200);
  await page.mouse.up();
  await expect.poll(() => view(page)).toBeTruthy();
  const before = await view(page);
  await page.mouse.click(x + 50, y + 30);
  await rowLink(page, 'Made-up Wall').click();
  await expect(heading(page)).toHaveText('Made-up Wall');
  await page.goBack();
  await expect(heading(page)).toHaveText('Map');
  await expectDrawn(page);
  expect(await view(page)).toEqual(before);
  // Also after the next movement, which starts from there.
  await page.getByRole('button', { name: 'Zoom in' }).click();
  await expect
    .poll(async () => (await view(page))?.['zoom'])
    .toBeGreaterThan(before?.['zoom'] ?? 99);
  const after = await view(page);
  expect(after?.['latitude']).toBeCloseTo(before?.['latitude'] ?? 0, 4);
  expect(after?.['longitude']).toBeCloseTo(before?.['longitude'] ?? 0, 4);
  expect(new URL(page.url()).search).toMatch(/^\?area=[0-9a-f-]+$/);
});

test('a download has its map without a network', async ({ page }) => {
  await asApp(page);
  await serve(page);
  await start(page);
  await page.getByRole('button', { name: 'Download this area' }).click();
  await page.getByRole('button', { name: 'Download', exact: true }).click();
  await expect(page.getByRole('link', { name: 'This area is in your downloads' })).toBeVisible();
  const asked = await stop(page);
  await page.goto('/');
  await rowLink(page, 'Red River Gorge').click();
  await walk(page, ['Long Wall']);
  asked.length = 0;
  await mapLink(page).click();
  await expectDrawn(page);
  await expect(page.getByText('The map shows only your downloads.')).toContainText(
    "Can't reach the server.",
  );
  await tapMiddle(page);
  await expect(page.locator('app-crag-row')).toContainText('From your download of');
  // It asks for the other crags, and never for a tile.
  expect(new Set(asked.map((url) => new URL(url).pathname))).toEqual(new Set(['/v1/map']));
});

test('the page asks only the app and our server', async ({ page }) => {
  const addresses = new Set<string>();
  page.on('request', (request) => addresses.add(new URL(request.url()).origin));
  await serve(page);
  await openMap(page);
  await expectDrawn(page);
  await page.getByRole('button', { name: 'Zoom out' }).click();
  await page.waitForLoadState('networkidle');
  const app = new URL(page.url()).origin;
  // Parts of the page itself, such as the symbols that MapLibre makes.
  const others = [...addresses].filter((origin) => origin !== 'null');
  expect(new Set(others)).toEqual(new Set([app, 'http://127.0.0.1:3000']));
});

test('the map fits into a small window', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await serve(page);
  await openMap(page);
  await expectDrawn(page);
  await tapMiddle(page);
  await expect(page.locator('app-crag-row')).toHaveCount(1);
  const box = await canvas(page).boundingBox();
  expect(box?.height).toBeGreaterThanOrEqual(240);
  expect(await tooLow(page)).toEqual([]);
  const narrow = await page
    .locator('.maplibregl-ctrl button')
    .evaluateAll((all) => all.filter((button) => button.getBoundingClientRect().width < 44).length);
  expect(narrow).toBe(0);
  // All of the attribution is on the map, and nothing is above it.
  const credit = page.locator('.credit');
  const parts = await credit.evaluate((element) => {
    const text = document.createRange();
    text.selectNodeContents(element);
    const [inside, outside] = [text, element.parentElement ?? element].map((part) => {
      const { left, top, right, bottom } = part.getBoundingClientRect();
      return { left, top, right, bottom };
    });
    const scale = element.parentElement?.querySelector('.maplibregl-ctrl-scale');
    return { inside, outside, scale: scale?.getBoundingClientRect().bottom ?? 0 };
  });
  expect(parts.inside.left).toBeGreaterThanOrEqual(parts.outside.left);
  expect(parts.inside.right).toBeLessThanOrEqual(parts.outside.right);
  expect(parts.inside.bottom).toBeLessThanOrEqual(parts.outside.bottom);
  expect(parts.scale).toBeLessThanOrEqual(parts.inside.top + 1);
});
