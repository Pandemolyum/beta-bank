import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Page, expect } from '@playwright/test';
import type { AreaAnswer, AreasAnswer, ClimbAnswer, PhotoAnswer } from '../src/app/core/api-types';

function load<T>(name: string): T {
  return JSON.parse(readFileSync(join(__dirname, `../../fixtures/api/${name}.json`), 'utf8'));
}

const areas = load<AreasAnswer>('areas');
const [region, longWall, crag] = ['region', 'long-wall', 'crag'].map((n) => load<AreaAnswer>(n));
const climb = load<ClimbAnswer>('climb');
const photo = load<PhotoAnswer>('photo');
export { climb, crag, photo };

export const PHOTO_PATH = `/v1/photos/${encodeURIComponent(photo.photo.file)}`;

/** The answers of the made-up server by their path. */
export const ANSWERS = new Map<string, unknown>([
  ['/v1/areas', areas],
  ...[region, longWall, crag].map((a): [string, unknown] => [`/v1/areas/${a.area.id}`, a]),
  [`/v1/routes/${climb.route.id}`, climb],
  [PHOTO_PATH, photo],
]);

/** In place of every photo. The page gives it the right shape. */
const IMAGE =
  '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30">' +
  '<rect width="40" height="30" fill="#7a8a80"/></svg>';

/**
 * Returns the paths that the page asked for, and the whole addresses of images. No request reaches
 * Wikimedia. `failing` says which images can't be loaded.
 */
export async function serve(
  page: Page,
  answers = ANSWERS,
  failing: (url: string) => boolean = () => false,
): Promise<string[]> {
  const asked: string[] = [];
  await page.unrouteAll();
  await page.route('http://127.0.0.1:3000/**', async (route) => {
    const path = new URL(route.request().url()).pathname;
    asked.push(path);
    const answer = answers.get(path);
    await route.fulfill({
      status: answer ? 200 : 404,
      json: answer ?? { error: 'not found' },
      headers: { 'access-control-allow-origin': '*' },
    });
  });
  await page.route(/^https?:\/\/([^/]+\.)?wikimedia\.org\//, async (route) => {
    const url = route.request().url();
    asked.push(url);
    if (failing(url)) return route.abort();
    return route.fulfill({
      contentType: 'image/svg+xml',
      body: IMAGE,
      headers: { 'access-control-allow-origin': '*' },
    });
  });
  return asked;
}

export const heading = (page: Page) => page.getByRole('heading', { level: 1 });
export const rowLink = (page: Page, name: string) =>
  page.locator('a.row').filter({ has: page.getByText(name, { exact: true }) });

/** From the start area down to a climb. */
export const WAY = ['Long Wall', 'Made-up Wall', 'Long'];

export async function start(page: Page): Promise<void> {
  await page.goto('/');
  await expect(heading(page)).toHaveText('Red River Gorge');
}

/** Taps these entries, one after the other. */
export async function walk(page: Page, names: string[]): Promise<void> {
  for (const name of names) {
    await rowLink(page, name).click();
    await expect(heading(page)).toHaveText(name);
  }
}

/** Everything to tap that is less than 44 pixels high, with its height. */
export function tooLow(page: Page) {
  return page
    .locator('a, button, label')
    .evaluateAll((all) =>
      all
        .map((element) => [element.textContent, element.getBoundingClientRect().height] as const)
        .filter(([, height]) => height < 44),
    );
}
