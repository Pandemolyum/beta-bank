// Calls the generated WASM package directly, without Angular or a browser.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { before, test } from 'node:test';
import init, { buildCommit, coreVersion, gradeSteps } from '../src/wasm/beta-core/beta_core.js';

const read = (path) => readFileSync(new URL(path, import.meta.url));

before(async () => {
  // Pass the bytes, because the generated loader can't fetch a file in Node.
  await init({ module_or_path: read('../src/wasm/beta-core/beta_core_bg.wasm') });
});

test('coreVersion returns the workspace version', () => {
  const cargoToml = read('../../Cargo.toml').toString();
  assert.equal(coreVersion(), cargoToml.match(/^version = "(.+)"$/m)[1]);
});

test('gradeSteps gives the grades of a system from easy to hard', () => {
  const steps = gradeSteps('yds');
  assert.equal(steps[0], '5.0');
  assert.ok(steps.indexOf('5.10a') > steps.indexOf('5.9'));
  assert.ok(gradeSteps('font').includes('6A+'));
  assert.deepEqual(gradeSteps('saxon'), []);
});

test('buildCommit returns the commit', () => {
  assert.notEqual(buildCommit(), '');
  // A local build may have no git. A CI build always does.
  if (process.env.CI) assert.notEqual(buildCommit(), 'unknown');
});
