// Builds crates/beta-core and crates/beta-pack into app/src/wasm/, or only the packages that are
// named. The only place that calls wasm-pack.
import { spawnSync } from 'node:child_process';
import { copyFileSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const appDir = join(import.meta.dirname, '..');
const repoDir = join(appDir, '..');

/**
 * The app loads the first one at its start, and the second one only for a downloaded area. The
 * second one contains the first, so it is built for size. `z` is smaller than `s`, but slower.
 */
const PACKAGES = [
  { name: 'beta-core', settings: {} },
  {
    name: 'beta-pack',
    settings: {
      CARGO_PROFILE_RELEASE_OPT_LEVEL: 's',
      CARGO_PROFILE_RELEASE_LTO: 'true',
      CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '1',
    },
  },
];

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

/** Returns the line to print at the end. */
function buildPackage({ name, settings }, commit) {
  // Absolute, because wasm-pack resolves a relative path from the crate folder.
  const outDir = join(appDir, 'src', 'wasm', name);
  const build = spawnSync(
    'wasm-pack',
    ['build', join(repoDir, 'crates', name), '--target', 'web', '--out-dir', outDir],
    { stdio: 'inherit', env: { ...process.env, ...settings, BETA_COMMIT: commit } },
  );
  if (build.status !== 0) fail(`wasm-pack failed for ${name}`);

  // The grade tables are inside both .wasm files, and their license requires its notice in every
  // copy. angular.json puts both packages in the web build, which is also what the Android app
  // contains. The notice of beta-core is there once and covers both, because it is the same text.
  copyFileSync(
    join(repoDir, 'crates', 'beta-core', 'data', 'sandbag', 'LICENSE'),
    join(outDir, 'sandbag-LICENSE.txt'),
  );
  const file = `${name.replace('-', '_')}_bg.wasm`;
  const { size } = statSync(join(outDir, file));
  return `build-wasm: ${file} is ${(size / 1024).toFixed(1)} KB (commit ${commit})`;
}

const names = process.argv.slice(2);
const unknown = names.find((name) => !PACKAGES.some((item) => item.name === name));
if (unknown) fail(`there is no package "${unknown}"`);
const packages = PACKAGES.filter(({ name }) => names.length === 0 || names.includes(name));

checkWasmPack();
const commit = currentCommit();
const lines = packages.map((item) => buildPackage(item, commit));
console.log(lines.join('\n'));
