import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { mapLink, rowLink, serve, start, walk } from './server';

const cargoToml = readFileSync(join(__dirname, '../../Cargo.toml'), 'utf8');
const workspaceVersion = cargoToml.match(/^version = "(.+)"$/m)?.[1] ?? 'no version in Cargo.toml';

test('shows the beta-core version and commit', async ({ page }) => {
  await page.goto('/');

  await expect(page.getByTestId('core-version')).toHaveText(workspaceVersion);
  // Not compared with git, because the build may be older than the latest commit.
  const commit = page.getByTestId('core-commit');
  await expect(commit).not.toBeEmpty();
  if (process.env['CI']) await expect(commit).not.toHaveText('unknown');
  await expect(page.getByTestId('core-error')).toHaveCount(0);
});

test('shows an error instead of a blank screen when the .wasm file is blocked', async ({
  page,
}) => {
  await page.route('**/*.wasm', (route) => route.abort());
  await page.goto('/');

  await expect(page.getByTestId('core-error')).not.toBeEmpty();
  await expect(page.getByTestId('core-version')).toHaveCount(0);
});

test('the reader of downloads is in the build, but the start does not load it', async ({
  page,
  request,
}) => {
  const loaded: string[] = [];
  page.on('request', (request) => loaded.push(new URL(request.url()).pathname));
  await page.goto('/');
  await expect(page.getByTestId('core-version')).not.toBeEmpty();
  await page.waitForLoadState('networkidle');
  expect(loaded.filter((path) => path.endsWith('.wasm'))).toEqual(['/wasm/beta_core_bg.wasm']);
  // Neither its worker, nor its CSS file.
  expect(loaded.filter((path) => path.startsWith('/map/'))).toEqual([]);
  for (const name of ['beta_core_bg.wasm', 'beta_pack_bg.wasm']) {
    const response = await request.get(`/wasm/${name}`);
    expect(response.ok()).toBe(true);
    expect((await response.body()).subarray(0, 4)).toEqual(Buffer.from('\0asm'));
  }
});

test('a search without downloads does not load their reader', async ({ page }) => {
  const loaded: string[] = [];
  page.on('request', (request) => loaded.push(new URL(request.url()).pathname));
  await serve(page);
  await start(page);
  await page.locator('header').getByRole('link', { name: 'Search' }).click();
  await page.getByRole('searchbox').fill('long');
  await expect(rowLink(page, 'Long Wall')).toBeVisible();
  await page.waitForLoadState('networkidle');
  expect(loaded.filter((path) => path.endsWith('.wasm'))).toEqual(['/wasm/beta_core_bg.wasm']);
});

test('the map library is loaded only for the map', async ({ page }) => {
  const scripts: string[] = [];
  page.on('response', async (response) => {
    if (!response.url().endsWith('.js')) return;
    const text = await response.text().catch(() => '');
    if (text.includes('maplibregl-canvas')) scripts.push(new URL(response.url()).pathname);
  });
  await serve(page);
  await start(page);
  await walk(page, ['Long Wall']);
  await page.waitForLoadState('networkidle');
  expect(scripts).toEqual([]);
  await mapLink(page).click();
  await expect.poll(() => scripts.length).toBe(1);
});

test('the web build contains the licenses of files that it copies', async ({ request }) => {
  for (const [address, owner] of [
    ['/wasm/sandbag-LICENSE.txt', 'Copyright (c) 2022 OpenBeta'],
    ['/map/symbols-LICENSE.txt', 'Copyright (c) 2017 Mapzen'],
    ['/map/maplibre-gl/LICENSE.txt', 'Copyright (c) 2023, MapLibre contributors'],
  ] as const) {
    const response = await request.get(address);

    expect(response.ok()).toBe(true);
    expect(await response.text()).toContain(owner);
  }
});
