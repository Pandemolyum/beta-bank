// Calls the generated WASM package directly, without Angular or a browser.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { before, test } from 'node:test';
import init, { buildCommit, coreVersion } from '../src/wasm/beta-core/beta_core.js';

const read = (path) => readFileSync(new URL(path, import.meta.url));

before(async () => {
  // Pass the bytes, because the generated loader can't fetch a file in Node.
  await init({ module_or_path: read('../src/wasm/beta-core/beta_core_bg.wasm') });
});

test('coreVersion returns the workspace version', () => {
  const cargoToml = read('../../Cargo.toml').toString();
  assert.equal(coreVersion(), cargoToml.match(/^version = "(.+)"$/m)[1]);
});

test('buildCommit returns the commit', () => {
  assert.notEqual(buildCommit(), '');
  // A local build may have no git. A CI build always does.
  if (process.env.CI) assert.notEqual(buildCommit(), 'unknown');
});
