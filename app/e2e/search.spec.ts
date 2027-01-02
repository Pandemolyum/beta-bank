import { Page, expect, test } from '@playwright/test';
import type { AreaAnswer, SearchAnswer } from '../src/app/core/api-types';
import { asApp, download } from './device';
import {
  ANSWERS,
  SEARCH_PATH,
  climb,
  heading,
  longWall,
  region,
  rowLink,
  scrollPosition,
  search,
  serve,
  start,
  stop,
  tooLow,
} from './server';

const AREA = 'Red River Gorge';
const OFFLINE = "Can't reach the server.";

const field = (page: Page) => page.getByRole('searchbox', { name: 'Name of a climb or an area' });
const everywhere = (page: Page) => page.locator('header').getByRole('link', { name: 'Search' });
const inThisArea = (page: Page) => page.getByRole('link', { name: 'Search in this area' });

/**
 * The made-up server with a search that finds 60 climbs, in the region if there is a limit. "Climb 40"
 * leads to the climb "Long".
 */
function withLongList(in_area: SearchAnswer['search']['in_area'] = null) {
  const [entry] = search.search.climbs.items;
  const items = Array.from({ length: 60 }, (_, number) => {
    const id = number === 40 ? climb.route.id : `${climb.route.id}-${number}`;
    return { ...entry, climb: entry.climb && { ...entry.climb, id, name: `Climb ${number}` } };
  });
  const climbs = { count: 60, items };
  const answer: SearchAnswer = { ...search, search: { ...search.search, in_area, climbs } };
  return new Map(ANSWERS).set(SEARCH_PATH, answer);
}

/** Starts again with the made-up area on the phone, and without a network. */
async function openOffline(page: Page): Promise<string[]> {
  await asApp(page);
  await serve(page);
  await start(page);
  await download(page);
  const asked = await stop(page);
  await page.goto('/');
  await expect(heading(page)).toHaveText("Can't reach the server");
  asked.length = 0;
  return asked;
}

test('going back leads to the same results at the same position', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 800 });
  const asked = await serve(page, withLongList());
  await start(page);
  await everywhere(page).click();
  await expect(heading(page)).toHaveText('Search');
  await field(page).pressSequentially('climb');
  const link = rowLink(page, 'Climb 40');
  await link.scrollIntoViewIfNeeded();
  await expect(page).toHaveURL('/search?q=climb');
  const before = await scrollPosition(page);
  expect(before).toBeGreaterThan(0);
  await link.click();
  await expect(heading(page)).toHaveText('Long');
  await expect.poll(() => scrollPosition(page)).toBe(0);

  await page.goBack();
  await expect(heading(page)).toHaveText('Search');
  await expect(field(page)).toHaveValue('climb');
  await expect.poll(() => scrollPosition(page)).toBe(before);
  await expect(link).toBeInViewport();
  expect(asked.filter((path) => path === SEARCH_PATH)).toHaveLength(1);
});

test('going back leads to the same position with open filters too', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 800 });
  await serve(page, withLongList());
  await start(page);
  await everywhere(page).click();
  await page.getByText('Filters').click();
  await page.getByLabel('Sport').check();
  const link = rowLink(page, 'Climb 40');
  await link.scrollIntoViewIfNeeded();
  const top = async () => Math.round((await link.boundingBox())?.y ?? -1);
  const before = await top();
  expect(before).toBeGreaterThan(0);
  await link.click();
  await expect(heading(page)).toHaveText('Long');

  await page.goBack();
  await expect(page.getByLabel('Sport')).toBeChecked();
  await expect(page.getByLabel('Sport')).toBeVisible();
  await expect.poll(top).toBe(before);
});

test('a change of a filter does not move the page', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 800 });
  const asked = await serve(page, withLongList());
  await start(page);
  await everywhere(page).click();
  await field(page).fill('climb');
  await expect(rowLink(page, 'Climb 40')).toBeAttached();
  await page.getByText('Filters').click();
  await rowLink(page, 'Climb 40').scrollIntoViewIfNeeded();
  const before = await scrollPosition(page);
  expect(before).toBeGreaterThan(0);
  // Without moving to the box, as a click of the test would.
  await page.getByLabel('Has a topo').evaluate((box: HTMLInputElement) => box.click());
  await expect(page).toHaveURL('/search?q=climb&topo=true');
  await expect.poll(() => asked.filter((path) => path === SEARCH_PATH).length).toBe(2);
  await expect(rowLink(page, 'Climb 40')).toBeAttached();
  expect(await scrollPosition(page)).toBe(before);
});

test('a downloaded crag is found without a network, also with a typo', async ({ page }) => {
  const asked = await openOffline(page);
  await everywhere(page).click();
  await field(page).fill('made up wal');
  const first = page.locator('app-search-results').first();
  await expect(first.locator('a.row').filter({ hasText: 'Made-up Wall' })).toBeVisible();
  await expect(page.locator('app-download-note')).toContainText(
    /^\s*From your download of \d+ \w{3} \d{4}/,
  );
  await expect(page.getByRole('heading', { level: 2 })).toHaveText([
    'In your downloads',
    'Outside your downloaded areas',
  ]);
  await expect(page.getByText(OFFLINE)).toBeVisible();
  await expect(page.locator('app-attribution')).toContainText('© OpenStreetMap contributors');

  await field(page).fill('nobody gradde');
  await expect(page.getByRole('heading', { name: 'Similar names (1)' })).toBeVisible();
  await rowLink(page, 'Nobody Graded This').click();
  await expect(heading(page)).toHaveText('Nobody Graded This');
  // The results are there again at once, with the server still missing.
  await page.goBack();
  await expect(field(page)).toHaveValue('nobody gradde');
  await expect(rowLink(page, 'Nobody Graded This')).toBeVisible();

  // The real rules for grades, with the climb that nobody graded.
  await field(page).fill('');
  await page.getByText('Filters').click();
  const routes = page.getByRole('group', { name: 'Routes' });
  await routes.getByLabel('from').selectOption('5.6');
  await routes.getByLabel('to').selectOption('5.9');
  await expect(page).toHaveURL('/search?routes=yds:5.6:5.9');
  await expect(page.getByRole('heading', { name: 'Climbs (3)' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Unclear grade or type (3)' })).toBeVisible();
  // Nothing but the search was asked.
  expect(asked.filter((url) => !new URL(url).pathname.startsWith(SEARCH_PATH))).toEqual([]);
});

test('a search in a downloaded area asks no server', async ({ page }) => {
  const asked = await openOffline(page);
  await rowLink(page, AREA).click();
  await inThisArea(page).click();
  await expect(page.getByText(`In ${AREA}`)).toBeVisible();
  await field(page).fill('made up wall');
  await expect(rowLink(page, 'Made-up Wall')).toBeVisible();
  await expect(page).toHaveURL(`/search?q=made%20up%20wall&in=${region.area.id}`);
  await expect(page.getByText('Outside your downloaded areas')).toHaveCount(0);
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Areas (1)');
  expect(asked).toEqual([]);
});

test('a search in an area above a download finds what is in the download', async ({ page }) => {
  const [usa, kentucky] = region.area.paths[0];
  const answer: AreaAnswer = {
    ...longWall,
    area: { ...longWall.area, id: kentucky.id, name: 'Kentucky', paths: [[usa]] },
  };
  await asApp(page);
  await serve(page, new Map(ANSWERS).set(`/v1/areas/${kentucky.id}`, answer));
  await start(page);
  await download(page);
  await page.getByRole('navigation').getByRole('link', { name: 'Kentucky' }).click();
  await expect(heading(page)).toHaveText('Kentucky');
  await stop(page);
  await inThisArea(page).click();
  await expect(page.getByText('In Kentucky')).toBeVisible();
  await field(page).fill('made-up wall');
  await expect(rowLink(page, 'Made-up Wall')).toBeVisible();
  await expect(page.getByText(OFFLINE)).toBeVisible();
});

test('the page fits into a narrow window, and everything is easy to hit', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  const { id, name } = region.area;
  await serve(page, withLongList({ id, name }));
  await start(page);
  await inThisArea(page).click();
  await field(page).fill('climb');
  await expect(rowLink(page, 'Climb 40')).toBeAttached();
  await page.getByText('Filters').click();
  await page.getByLabel('Deep water solo').check();
  await expect(page.getByRole('button', { name: 'Clear filters' })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
  expect(await tooLow(page)).toEqual([]);
  for (const other of await page.locator('summary, select, input[type="search"]').all()) {
    expect((await other.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  }
});

test('the keyboard is enough to search and to open a result', async ({ page }) => {
  await serve(page);
  await start(page);
  await everywhere(page).click();
  await expect(heading(page)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(field(page)).toBeFocused();
  await page.keyboard.type('long');
  const link = rowLink(page, 'Long Wall');
  await expect(link).toBeVisible();
  for (let steps = 0; steps < 10; steps++) {
    await page.keyboard.press('Tab');
    if (await link.evaluate((element) => element === document.activeElement)) break;
  }
  await expect(link).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(heading(page)).toHaveText('Long Wall');
});

test('the page asks only the app and the server', async ({ page, baseURL }) => {
  const origins = new Set<string>();
  page.on('request', (request) => origins.add(new URL(request.url()).origin));
  await serve(page);
  await start(page);
  await everywhere(page).click();
  await field(page).fill('long');
  await expect(rowLink(page, 'Long Wall')).toBeVisible();
  expect([...origins].sort()).toEqual(['http://127.0.0.1:3000', baseURL].sort());
});
