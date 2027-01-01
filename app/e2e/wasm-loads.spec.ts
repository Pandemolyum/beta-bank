import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';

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
  for (const name of ['beta_core_bg.wasm', 'beta_pack_bg.wasm']) {
    const response = await request.get(`/wasm/${name}`);
    expect(response.ok()).toBe(true);
    expect((await response.body()).subarray(0, 4)).toEqual(Buffer.from('\0asm'));
  }
});

test('the web build contains the license of the grade tables', async ({ request }) => {
  const response = await request.get('/wasm/sandbag-LICENSE.txt');

  expect(response.ok()).toBe(true);
  expect(await response.text()).toContain('Copyright (c) 2022 OpenBeta');
});
