import { Locator, Page, expect, test } from '@playwright/test';
import { asApp, storedFiles } from './device';
import {
  COPIES,
  WAY,
  heading,
  photo,
  region,
  rowLink,
  scrollPosition,
  serve,
  start,
  stop,
  tooLow,
  walk,
} from './server';

const AREA = 'Red River Gorge';
const NOT_DOWNLOADED = "Can't reach the server. This page is not in your downloads.";

const button = (page: Page | Locator, name: string) =>
  page.getByRole('button', { name, exact: true });
const note = (page: Page) => page.locator('app-download-note');

/** Downloads the made-up area from its page. */
async function download(page: Page): Promise<void> {
  await button(page, 'Download this area').click();
  await expect(
    page.getByText('Map and 2 photos, less than 0.1 MB. Nothing is saved yet.'),
  ).toBeVisible();
  await button(page, 'Download').click();
  await expect(page.getByRole('link', { name: 'This area is in your downloads' })).toBeVisible();
}

async function openDownloads(page: Page): Promise<void> {
  await page.locator('header').getByRole('link', { name: 'Downloads' }).click();
  await expect(heading(page)).toHaveText('Downloads');
}

/** An app with the made-up area on the phone. It started again without a network. */
async function openOffline(page: Page): Promise<string[]> {
  await asApp(page);
  await serve(page);
  await start(page);
  await download(page);
  const asked = await stop(page);
  await page.goto('/');
  await expect(heading(page)).toHaveText("Can't reach the server");
  return asked;
}

const isVisible = (image: Locator) =>
  image.evaluate((element: HTMLImageElement) => element.decode().then(() => element.naturalWidth));

test('a downloaded area works without a network, down to a photo', async ({ page }) => {
  const asked = await openOffline(page);
  await expect(page.getByRole('heading', { name: 'Your downloads' })).toBeVisible();
  await expect(rowLink(page, AREA)).toBeVisible();
  await expect(page.locator('app-attribution')).toContainText('© OpenStreetMap contributors');

  await openDownloads(page);
  await expect(rowLink(page, AREA)).toContainText('7 climbs');
  await expect(rowLink(page, AREA)).toContainText('Complete');
  // The start asks for the areas, and nothing else may ask.
  asked.length = 0;
  for (const name of [AREA, ...WAY]) {
    await rowLink(page, name).click();
    await expect(heading(page)).toHaveText(name);
    await expect(note(page)).toContainText(/^\s*From your download of \d+ \w{3} \d{4}/);
    await expect(page.locator('app-attribution')).toContainText('© OpenStreetMap contributors');
  }
  await expect(page.getByRole('region', { name: 'Warnings' }).getByRole('listitem')).toHaveCount(5);
  await expect(page.locator('app-photo-credit')).toHaveCount(2);
  const previews = page.locator('app-photo-preview img');
  await expect(previews).toHaveCount(2);
  for (const preview of await previews.all()) {
    await preview.scrollIntoViewIfNeeded();
    expect(await isVisible(preview)).toBeGreaterThan(0);
  }

  await page.getByRole('link', { name: 'Photo with 2 climbs' }).click();
  await expect(heading(page)).toHaveText(photo.photo.file);
  expect(await isVisible(page.locator('.stage img'))).toBe(40);
  await expect(page.locator('app-photo-lines .line')).toHaveCount(2);
  await expect(page.locator('app-photo-credit')).toContainText('Nobody & Sons');
  await expect(note(page)).toContainText('From your download of');
  expect(asked).toEqual([]);
});

test('going back leads to the old position in a list from a download', async ({ page }) => {
  await openOffline(page);
  await page.setViewportSize({ width: 400, height: 300 });
  await walk(page, [AREA, ...WAY.slice(0, 2)]);
  const position = () => scrollPosition(page);
  await expect.poll(position).toBe(0);
  const link = rowLink(page, 'Long');
  await link.scrollIntoViewIfNeeded();
  const before = await position();
  expect(before).toBeGreaterThan(0);
  await link.click();
  await expect(heading(page)).toHaveText('Long');
  await expect.poll(position).toBe(0);
  await page.goBack();
  await expect(heading(page)).toHaveText('Made-up Wall');
  await expect.poll(position).toBe(before);
});

test('an area above is not in a download', async ({ page }) => {
  await openOffline(page);
  await walk(page, [AREA]);
  await page.getByRole('navigation').getByRole('link', { name: 'Kentucky' }).click();
  await expect(heading(page)).toHaveText(NOT_DOWNLOADED);
  const link = page.locator('main').getByRole('link', { name: 'Your downloads' });
  await expect(link).toHaveAttribute('href', '/downloads');

  // The made-up server has no such area, but it answers.
  await serve(page);
  await button(page, 'Try again').click();
  await expect(heading(page)).toHaveText('No area found at this address');
});

test('a download goes on after the connection was lost', async ({ page }) => {
  await asApp(page);
  await serve(page);
  await start(page);
  const images: string[] = [];
  await page.route('http://127.0.0.1:3000/v1/images/**', async (route) => {
    images.push(route.request().url());
    await (images.length === 1 ? route.fallback() : route.abort());
  });
  await button(page, 'Download this area').click();
  await button(page, 'Download').click();
  await expect(page.getByRole('alert')).toHaveText("Can't reach the server");
  await expect(page.getByText('Download not complete: 1 photo is missing')).toBeVisible();
  expect(images).toHaveLength(2);

  // Still so after the app started again.
  const asked = await serve(page);
  await start(page);
  await expect(note(page)).toContainText('From your download of');
  await button(page, 'Continue').click();
  await expect(page.getByText('1 photo, less than 0.1 MB.')).toContainText(
    'The update is not saved yet.',
  );
  await button(page, 'Download').click();
  await expect(page.getByRole('link', { name: 'This area is in your downloads' })).toBeVisible();
  // Only the missing one.
  expect(asked.filter((path) => /^\/v1\/(images|maps)\//.test(path))).toHaveLength(1);
  expect((await storedFiles(page)).size).toBe(2 + COPIES.size + 1);
});

test('a download without its map says so, and then loads only the map', async ({ page }) => {
  await asApp(page);
  await serve(page);
  await start(page);
  await page.route('http://127.0.0.1:3000/v1/maps/**', (route) => route.fulfill({ status: 404 }));
  await button(page, 'Download this area').click();
  await button(page, 'Download').click();
  await expect(page.getByText('Download not complete: the map is missing')).toBeVisible();
  const asked = await serve(page);
  await button(page, 'Continue').click();
  await expect(page.getByText('Map, less than 0.1 MB. The update is not saved yet.')).toBeVisible();
  await button(page, 'Download').click();
  await expect(page.getByRole('link', { name: 'This area is in your downloads' })).toBeVisible();
  expect(asked.filter((path) => path.startsWith('/v1/images/'))).toEqual([]);
  expect(asked.filter((path) => path.startsWith('/v1/maps/'))).toHaveLength(1);
});

test('an update needs no question without new photos, and replaces the files', async ({ page }) => {
  await asApp(page);
  await serve(page);
  await start(page);
  await download(page);
  const before = [...(await storedFiles(page)).keys()];
  await openDownloads(page);
  await button(page, 'Update').click();
  const names = async () => [...(await storedFiles(page)).keys()];
  await expect.poll(async () => (await names()).some((name) => !before.includes(name))).toBe(true);
  await expect(button(page, 'Update')).toBeEnabled();
  const after = await names();
  expect(after).toHaveLength(before.length);
  // The images and the map are the same, and the info file and the pack are new.
  expect(after.filter((name) => before.includes(name))).toHaveLength(COPIES.size + 1);
  expect(after.filter((name) => name.endsWith('.part'))).toEqual([]);
});

test('a deleted download is gone, also after the app started again', async ({ page }) => {
  await asApp(page);
  const asked = await serve(page);
  await start(page);
  await download(page);
  await openDownloads(page);
  await button(page, 'Delete').click();
  await expect(page.getByText('Delete this download?')).toBeVisible();
  await button(page, 'Delete').click();
  await expect(page.getByText('Nothing is downloaded yet.')).toBeVisible();
  await expect(heading(page)).toBeFocused();
  // The photos go last, after the download has left the list.
  await expect.poll(async () => (await storedFiles(page)).size).toBe(0);

  asked.length = 0;
  await start(page);
  expect(asked).toContain(`/v1/areas/${region.area.id}`);
  await expect(note(page)).toHaveCount(0);
  await openDownloads(page);
  await expect(page.getByText('Nothing is downloaded yet.')).toBeVisible();
});

test('the page "Downloads" fits into a small window, and the keyboard is enough', async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await asApp(page);
  await serve(page);
  await start(page);
  await download(page);
  expect(await tooLow(page)).toEqual([]);
  await openDownloads(page);
  expect(await tooLow(page)).toEqual([]);
  const cut = () =>
    page
      .locator('body *')
      .evaluateAll((all) =>
        all
          .filter(({ scrollWidth, clientWidth }) => clientWidth && scrollWidth > clientWidth + 1)
          .map((element) => element.outerHTML.slice(0, 80)),
      );
  expect(await cut()).toEqual([]);

  /** Tab leads there from the heading, without a detour. */
  const press = async (target: Locator, steps: number) => {
    for (let step = 0; step < steps; step++) await page.keyboard.press('Tab');
    await expect(target).toBeFocused();
    await page.keyboard.press('Enter');
  };
  await expect(heading(page)).toBeFocused();
  await press(button(page, 'Delete'), 3);
  // The check does not wait, and the buttons are only now replaced.
  await expect(page.getByText('Delete this download?')).toBeVisible();
  expect(await tooLow(page)).toEqual([]);
  expect(await cut()).toEqual([]);
  // The tapped button is gone, so the focus is on the row, and Tab goes on from there.
  const row = page.locator('.rows > li');
  await expect(row).toBeFocused();
  await press(button(page, 'Keep'), 3);
  await expect(row).toBeFocused();
  await press(button(page, 'Delete'), 3);
  await expect(row).toBeFocused();
  await press(button(page, 'Delete'), 2);
  await expect(page.getByText('Nothing is downloaded yet.')).toBeVisible();
  await expect(heading(page)).toBeFocused();
});

test('a browser has no downloads', async ({ page }) => {
  await serve(page);
  await start(page);
  await expect(page.locator('header').getByRole('link')).toHaveText(['Beta Bank', 'Settings']);
  await expect(button(page, 'Download this area')).toHaveCount(0);
});
