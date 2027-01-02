import { expect, test } from '@playwright/test';
import { asApp } from './device';
import {
  ANSWERS,
  WAY,
  climb,
  crag,
  heading,
  rowLink,
  scrollPosition,
  serve,
  start,
  tooLow,
  walk,
} from './server';

test('a climber walks from the start to a climb', async ({ page }) => {
  await serve(page);
  await start(page);
  const above = ['USA', 'Kentucky'];
  let last = 'Red River Gorge';
  for (const name of WAY) {
    await expect(page.getByRole('navigation').getByRole('link')).toHaveText(above);
    await expect(page.locator('app-attribution')).toContainText('© OpenStreetMap contributors');
    await rowLink(page, name).click();
    await expect(heading(page)).toHaveText(name);
    await expect(page).toHaveTitle(`${name} · Beta Bank`);
    above.push(last);
    last = name;
  }
  await expect(page.getByRole('navigation').getByRole('link')).toHaveText(above);
  await expect(page.locator('app-attribution')).toContainText('© OpenStreetMap contributors');
  await expect(page.getByRole('region', { name: 'Warnings' }).getByRole('listitem')).toHaveCount(5);

  // The start replaced itself, so four steps back lead out of the app.
  for (const name of ['Made-up Wall', 'Long Wall', 'Red River Gorge']) {
    await page.goBack();
    await expect(heading(page)).toHaveText(name);
  }
  await page.goBack();
  expect(page.url()).toBe('about:blank');
});

test('going back leads to the old position in a long list', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 800 });
  const [first] = crag.area.routes;
  const routes = Array.from({ length: 60 }, (_, number) => {
    const isLinked = number === 40;
    return {
      ...first,
      id: isLinked ? climb.route.id : `${first.id}-${number}`,
      name: `Climb ${number}`,
      wall_order: number,
    };
  });
  const path = `/v1/areas/${crag.area.id}`;
  const answers = new Map(ANSWERS).set(path, { ...crag, area: { ...crag.area, routes } });
  const asked = await serve(page, answers);
  await start(page);
  await walk(page, WAY.slice(0, 2));
  const position = () => scrollPosition(page);
  // A new page starts at the top.
  expect(await position()).toBe(0);

  const link = rowLink(page, 'Climb 40');
  await link.scrollIntoViewIfNeeded();
  const before = await position();
  expect(before).toBeGreaterThan(0);
  await link.click();
  await expect(heading(page)).toHaveText('Long');
  await expect.poll(position).toBe(0);
  await page.goBack();
  await expect(heading(page)).toHaveText('Made-up Wall');
  await expect.poll(position).toBe(before);
  // It stays there, also after the heading has the focus.
  await expect(heading(page)).toBeFocused();
  expect(await position()).toBe(before);
  expect(asked.filter((other) => other === path)).toHaveLength(1);
});

test('a long grade leaves space for the name and the warnings', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 800 });
  const [first] = crag.area.routes;
  const text = '6b+ (7a if you avoid the big hold on the left at the start)';
  const grade = { system: 'french', text, is_readable: false, uncertain: false };
  const area = { ...crag.area, routes: [{ ...first, grade }] };
  const path = `/v1/areas/${crag.area.id}`;
  await serve(page, new Map(ANSWERS).set(path, { ...crag, area }));
  await start(page);
  await walk(page, WAY.slice(0, 2));
  const row = rowLink(page, String(first.name));
  const nameBox = await row.locator('.row-text').boundingBox();
  expect(nameBox?.width).toBeGreaterThan(100);
});

test('trying again works after the server has started', async ({ page }) => {
  await page.route('http://127.0.0.1:3000/**', (route) => route.abort());
  await page.goto('/');
  await expect(heading(page)).toHaveText("Can't reach the server");
  await serve(page);
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(heading(page)).toHaveText('Red River Gorge');
});

test('the keyboard is enough to reach a climb', async ({ page }) => {
  await serve(page);
  await start(page);
  for (const name of WAY) {
    await expect(heading(page)).toBeFocused();
    const link = rowLink(page, name);
    // From the heading, Tab goes through the links in their order.
    for (let steps = 0; steps < 10; steps++) {
      await page.keyboard.press('Tab');
      if (await link.evaluate((element) => element === document.activeElement)) break;
    }
    await expect(link).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(heading(page)).toHaveText(name);
  }
  await expect(heading(page)).toBeFocused();
});

test('the pages work without beta-core', async ({ page }) => {
  await serve(page);
  await page.route('**/*.wasm', (route) => route.abort());
  await page.goto('/');
  await expect(page.getByTestId('core-error')).not.toBeEmpty();
  await expect(heading(page)).toHaveText('Red River Gorge');
});

test('the header fits into a narrow window', async ({ page }) => {
  // With the link to the downloads too.
  await asApp(page);
  await page.setViewportSize({ width: 320, height: 568 });
  await serve(page);
  await start(page);
  const header = page.locator('header');
  await expect(header.getByRole('link')).toHaveText([
    'Beta Bank',
    'Search',
    'Downloads',
    'Settings',
  ]);
  for (const link of await header.getByRole('link').all()) {
    const box = await link.boundingBox();
    expect(box?.x).toBeGreaterThanOrEqual(0);
    expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(320);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
});

test('every link and button is at least 44 pixels high', async ({ page }) => {
  await serve(page);
  await start(page);
  expect(await tooLow(page)).toEqual([]);
  for (const name of WAY) {
    await walk(page, [name]);
    expect(await tooLow(page)).toEqual([]);
  }
});
