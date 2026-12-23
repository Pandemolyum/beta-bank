// Builds crates/beta-core into app/src/wasm/beta-core. The only place that calls wasm-pack.
import { spawnSync } from 'node:child_process';
import { copyFileSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const appDir = join(import.meta.dirname, '..');
const repoDir = join(appDir, '..');
// Absolute, because wasm-pack resolves a relative path from the crate folder.
const outDir = join(appDir, 'src', 'wasm', 'beta-core');

function fail(message) {
  console.error(`build-wasm: ${message}`);
  process.exit(1);
}

/** Returns the command's trimmed output, or null if it can't run or fails. */
function capture(command, args) {
  const result = spawnSync(command, args, { cwd: repoDir, encoding: 'utf8' });
  return result.status === 0 ? result.stdout.trim() : null;
}

function checkWasmPack() {
  const packageJson = JSON.parse(readFileSync(join(appDir, 'package.json'), 'utf8'));
  const wanted = packageJson.config.wasmPackVersion;
  const found = capture('wasm-pack', ['--version']);
  if (found !== `wasm-pack ${wanted}`) {
    fail(
      `needs wasm-pack ${wanted}, found ${found ?? 'none'}. Install it with:\n` +
        `  cargo install wasm-pack --version ${wanted} --locked`,
    );
  }
}

function currentCommit() {
  const commit = capture('git', ['rev-parse', '--short=12', 'HEAD']);
  const changes = capture('git', ['status', '--porcelain', '--untracked-files=no']);
  if (!commit || changes === null) return 'unknown';
  return changes ? `${commit}-dirty` : commit;
}

checkWasmPack();

const commit = currentCommit();
const build = spawnSync(
  'wasm-pack',
  ['build', join(repoDir, 'crates', 'beta-core'), '--target', 'web', '--out-dir', outDir],
  { stdio: 'inherit', env: { ...process.env, BETA_COMMIT: commit } },
);
if (build.status !== 0) fail('wasm-pack failed');

// The grade tables are inside the .wasm file, and their license requires its notice in every copy.
// angular.json puts both files in the web build, which is also what the Android app contains.
copyFileSync(
  join(repoDir, 'crates', 'beta-core', 'data', 'sandbag', 'LICENSE'),
  join(outDir, 'sandbag-LICENSE.txt'),
);

const { size } = statSync(join(outDir, 'beta_core_bg.wasm'));
console.log(`build-wasm: beta_core_bg.wasm is ${(size / 1024).toFixed(1)} KB (commit ${commit})`);
