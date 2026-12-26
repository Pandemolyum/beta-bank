import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Page } from '@playwright/test';
import type { AreaAnswer, AreasAnswer, ClimbAnswer } from '../src/app/core/api-types';

function load<T>(name: string): T {
  return JSON.parse(readFileSync(join(__dirname, `../../fixtures/api/${name}.json`), 'utf8'));
}

const areas = load<AreasAnswer>('areas');
const [region, longWall, crag] = ['region', 'long-wall', 'crag'].map((n) => load<AreaAnswer>(n));
const climb = load<ClimbAnswer>('climb');
export { climb, crag };

/** The answers of the made-up server by their path. */
export const ANSWERS = new Map<string, unknown>([
  ['/v1/areas', areas],
  ...[region, longWall, crag].map((a): [string, unknown] => [`/v1/areas/${a.area.id}`, a]),
  [`/v1/routes/${climb.route.id}`, climb],
]);

/** Returns the paths that the page asked for. */
export async function serve(page: Page, answers = ANSWERS): Promise<string[]> {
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
  return asked;
}

export const heading = (page: Page) => page.getByRole('heading', { level: 1 });
export const rowLink = (page: Page, name: string) =>
  page.locator('a.row').filter({ has: page.getByText(name, { exact: true }) });
