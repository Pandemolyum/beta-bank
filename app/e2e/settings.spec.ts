import { Locator, Page, expect, test } from '@playwright/test';
import type { AreaAnswer } from '../src/app/core/api-types';
import { ANSWERS, climb, crag, heading, rowLink, serve } from './server';

/** Each test starts at "/", because the test server has no page at "/settings". */
async function openSettings(page: Page): Promise<void> {
  await page.getByRole('link', { name: 'Settings', exact: true }).click();
  await expect(heading(page)).toHaveText('Settings');
}

/** The name of a radio button can go on with a hint. */
const option = (page: Page, group: string, name: string) =>
  page.getByRole('group', { name: group }).getByRole('radio', { name: new RegExp(`^${name}`) });

async function start(page: Page): Promise<void> {
  await page.goto('/');
  await expect(heading(page)).toHaveText('Red River Gorge');
}

async function walk(page: Page, names: string[]): Promise<void> {
  for (const name of names) {
    await rowLink(page, name).click();
    await expect(heading(page)).toHaveText(name);
  }
}

/** The text on the screen, without the words for screen readers. */
function visible(locator: Locator): Promise<string[]> {
  return locator.evaluateAll((elements) =>
    elements.map((element) => {
      const copy = element.cloneNode(true) as Element;
      copy.querySelectorAll('.visually-hidden').forEach((hidden) => hidden.remove());
      return (copy.textContent ?? '').replace(/\s+/g, ' ').trim();
    }),
  );
}

const grade = (page: Page, name: string) => visible(rowLink(page, name).locator('.grade'));
const grades = (page: Page) => visible(page.locator('li:has(> .value)'));
const fact = (page: Page, label: string) =>
  page.locator('.fact').filter({ has: page.getByText(label, { exact: true }) });

/** The climb "Long" with French and feet. */
async function expectConvertedClimb(page: Page): Promise<void> {
  expect(await grades(page)).toEqual([
    '5.9 YDS ≈ 5b – 5c French, OpenStreetMap',
    '5.7 YDS ≈ 4b – 4c French, OpenBeta',
  ]);
  const length = fact(page, 'Length').locator('dd').first();
  await expect(length).toContainText('164 ft');
  await expect(length).toContainText('Not confirmed');
  await expect(length).toContainText('The source says "50".');
  const pitch = page.locator('.pitch').filter({ hasText: 'Pitch 2' });
  await expect(pitch).toContainText('98 ft');
  await expect(pitch).toContainText('The source says "30".');
}

test('chosen systems apply to the lists and the climbs, also after the app starts again', async ({
  page,
}) => {
  await serve(page);
  await start(page);
  await openSettings(page);
  await option(page, 'Grades of routes', 'French').check();
  await option(page, 'Lengths', 'Feet').check();
  await page.goBack();
  await expect(heading(page)).toHaveText('Red River Gorge');

  await walk(page, ['Long Wall', 'Made-up Wall']);
  expect(await grade(page, 'Left')).toEqual(['≈ 5b – 5c']);
  expect(await grade(page, 'Right')).toEqual(['≈ 5c – 6a']);
  expect(await grade(page, 'With a Point')).toEqual(['≈ 4a – 4b +']);
  expect(await grade(page, 'Long')).toEqual(['≈ 4b – 4c +']);
  expect(await grade(page, 'Nobody Graded This')).toEqual([]);
  await expect(page.locator('.converted')).toContainText('Converted to French (routes).');
  await walk(page, ['Long']);
  await expectConvertedClimb(page);

  await start(page);
  await walk(page, ['Long Wall', 'Made-up Wall', 'Long']);
  await expectConvertedClimb(page);
});

test('going back from the settings shows the same climb with the new choice', async ({ page }) => {
  const asked = await serve(page);
  await start(page);
  await walk(page, ['Long Wall', 'Made-up Wall', 'Long']);
  expect(await grades(page)).toEqual(['5.9, OpenStreetMap', '5.7, OpenBeta']);
  await openSettings(page);
  await option(page, 'Grades of routes', 'UIAA').check();
  await page.goBack();
  await expect(heading(page)).toHaveText('Long');
  expect((await grades(page))[0]).toBe('5.9 YDS ≈ 5+ – 6 UIAA, OpenStreetMap');
  expect(asked.filter((path) => path === `/v1/routes/${climb.route.id}`)).toHaveLength(1);
});

test('without beta-core, each grade has the name of its system', async ({ page }) => {
  await serve(page);
  await start(page);
  await openSettings(page);
  await option(page, 'Grades of routes', 'French').check();
  await page.route('**/*.wasm', (route) => route.abort());
  await start(page);
  await walk(page, ['Long Wall', 'Made-up Wall']);
  expect(await grade(page, 'Left')).toEqual(['5.9 YDS']);
  await expect(page.locator('.converted')).toHaveCount(0);
  await openSettings(page);
  await expect(page.getByText("Values can't be converted now")).toBeVisible();
  await expect(option(page, 'Grades of routes', 'French')).toBeChecked();
});

test('a long range fits next to the name on a narrow screen', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 700 });
  const [first, ...others] = crag.area.routes;
  const hard = { system: 'yds', text: '5.11b', is_readable: true, uncertain: false };
  const area = { ...crag.area, routes: [{ ...first, grade: hard }, ...others] };
  const changed: AreaAnswer = { ...crag, area };
  await serve(page, new Map(ANSWERS).set(`/v1/areas/${crag.area.id}`, changed));
  await start(page);
  await openSettings(page);
  await option(page, 'Grades of routes', 'UIAA').check();
  await page.goBack();
  await walk(page, ['Long Wall', 'Made-up Wall']);

  const row = rowLink(page, String(first.name));
  expect(await visible(row.locator('.grade'))).toEqual(['≈ 7+/8- – 8-']);
  const name = await row.locator('.row-text').boundingBox();
  expect(name?.width).toBeGreaterThanOrEqual(120);
  // Nothing is cut off: no part of a row is wider than its box or outside of the row.
  const cutOff = await page.locator('a.row').evaluateAll((rows) =>
    rows.flatMap((row) => {
      const right = row.getBoundingClientRect().right;
      const parts = [row, ...row.querySelectorAll('.grade, .row-text, .next')];
      return parts
        .filter(
          (part) =>
            part.scrollWidth > part.clientWidth + 1 && getComputedStyle(part).display !== 'inline',
        )
        .concat(parts.filter((part) => part.getBoundingClientRect().right > right + 0.5))
        .map((part) => part.textContent);
    }),
  );
  expect(cutOff).toEqual([]);
  const pageWidth = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(pageWidth).toBeLessThanOrEqual(320);
});

test('the keyboard is enough to change the settings', async ({ page }) => {
  await serve(page);
  await start(page);
  await openSettings(page);
  await expect(heading(page)).toBeFocused();
  for (const [group, first, second] of [
    ['Grades of routes', 'As recorded', 'YDS'],
    ['Grades of boulders', 'As recorded', 'V scale'],
    ['Lengths', 'As recorded', 'Metres'],
  ]) {
    await page.keyboard.press('Tab');
    await expect(option(page, group, first)).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(option(page, group, second)).toBeFocused();
    await expect(option(page, group, second)).toBeChecked();
  }
});

test('every link, button and label is at least 44 pixels high', async ({ page }) => {
  await serve(page);
  await start(page);
  const tooLow = () =>
    page
      .locator('a, button, label')
      .evaluateAll((all) =>
        all
          .map((element) => [element.textContent, element.getBoundingClientRect().height] as const)
          .filter(([, height]) => height < 44),
      );
  await openSettings(page);
  expect(await tooLow()).toEqual([]);
  await option(page, 'Grades of routes', 'French').check();
  await page.goBack();
  await walk(page, ['Long Wall', 'Made-up Wall']);
  await expect(page.locator('.converted')).toBeVisible();
  expect(await tooLow()).toEqual([]);
});
