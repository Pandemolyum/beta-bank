// Starts and stops the development database, saves and restores it, and runs commands that
// use it.
import { spawnSync } from 'node:child_process';
import {
  closeSync,
  mkdirSync,
  openSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const NAME = 'beta-bank-db';
const DATABASE = 'beta_bank';
// Not a secret: the database holds public data and listens only on this computer.
const PASSWORD = 'local';
const START_SECONDS = 60;

const appDir = join(import.meta.dirname, '..');
const repoDir = join(appDir, '..');

function fail(message) {
  console.error(`db: ${message}`);
  process.exit(1);
}

function docker(args, stdio = 'inherit') {
  const result = spawnSync('docker', args, { stdio, encoding: 'utf8' });
  if (result.error) fail(`can't run docker: ${result.error.message}`);
  return result;
}

function containerExists() {
  const result = docker(['ps', '--all', '--format', '{{.Names}}'], 'pipe');
  if (result.status !== 0) fail(`docker does not answer:\n${result.stderr}`);
  return result.stdout.split('\n').includes(NAME);
}

/** The settings in `package.json`, such as the versions of the Docker images. */
function config() {
  return JSON.parse(readFileSync(join(appDir, 'package.json'), 'utf8')).config;
}

function createContainer() {
  return docker([
    'run',
    '--detach',
    ...['--name', NAME],
    ...['--memory', '512m'],
    ...['--publish', '127.0.0.1:5432:5432'],
    // Not /var/lib/postgresql/data: since PostgreSQL 18, that would lose the data with the container.
    ...['--volume', `${NAME}:/var/lib/postgresql`],
    ...['--env', `POSTGRES_PASSWORD=${PASSWORD}`],
    ...['--env', `POSTGRES_DB=${DATABASE}`],
    config().postgisImage,
  ]);
}

async function start() {
  const result = containerExists() ? docker(['start', NAME]) : createContainer();
  if (result.status !== 0) fail('the container did not start');

  // The address matters: while the image sets itself up, it answers only on its socket.
  const isReady = ['exec', NAME, 'pg_isready', '-h', '127.0.0.1', '-U', 'postgres', '-d', DATABASE];
  const end = Date.now() + START_SECONDS * 1000;
  while (docker(isReady, 'ignore').status !== 0) {
    if (Date.now() > end) {
      fail(`no answer after ${START_SECONDS} seconds. See: docker logs ${NAME}`);
    }
    await sleep(500);
  }
  console.log(`db: ${NAME} is ready`);
}

/** UTC, such as `20261231_150000`. */
function timeText() {
  return new Date().toISOString().slice(0, 19).replace('T', '_').replaceAll(/[-:]/g, '');
}

/** Saves the whole database in `backups/`. The file gets its name only once it is complete. */
function backup() {
  const folder = join(repoDir, 'backups');
  mkdirSync(folder, { recursive: true });
  const file = join(folder, `${DATABASE}-${timeText()}.dump`);
  const part = `${file}.part`;
  const output = openSync(part, 'w');
  const dump = ['exec', NAME, 'pg_dump', '-U', 'postgres', '-Fc', DATABASE];
  // Directly into the file: a shell could change the bytes.
  const result = spawnSync('docker', dump, { stdio: ['ignore', output, 'inherit'] });
  closeSync(output);
  if (result.status !== 0) {
    rmSync(part);
    fail(`no backup was made. Is the database running? Start it with: npm run db:start`);
  }
  renameSync(part, file);
  console.log(`db: saved ${file} (${(statSync(file).size / 1e6).toFixed(1)} MB)`);
}

/** Runs SQL and returns the finished process. Several statements are one transaction. */
function sql(database, statements) {
  const psql = ['psql', '-U', 'postgres', '-d', database, '-v', 'ON_ERROR_STOP=1', '-qtA'];
  const commands = statements.flatMap((statement) => ['-c', statement]);
  return docker(['exec', NAME, ...psql, '--single-transaction', ...commands], 'pipe');
}

/**
 * Restores a backup next to the current database, and then swaps the names. The old database
 * stays under a new name.
 */
function restore([path]) {
  if (!path) fail('usage: npm run db:restore -- <file>');
  const file = resolve(path);
  let input;
  try {
    input = openSync(file, 'r');
  } catch (error) {
    fail(`can't read ${file}: ${error.message}`);
  }
  const time = timeText();
  const restored = `${DATABASE}_restored_${time}`;
  const before = `${DATABASE}_before_${time}`;

  // Not in a transaction, because PostgreSQL does not allow that.
  const create = ['exec', NAME, 'createdb', '-U', 'postgres', '-T', 'template0', restored];
  if (docker(create).status !== 0) {
    fail('nothing was changed. Is the database running? Start it with: npm run db:start');
  }
  /** Deletes only the database that this command created. */
  const undo = (problem) => {
    docker(['exec', NAME, 'dropdb', '-U', 'postgres', restored]);
    fail(`${problem}\nThe current database is unchanged.`);
  };

  const options = ['-U', 'postgres', '-d', restored, '--exit-on-error', '--single-transaction'];
  const load = spawnSync('docker', ['exec', '-i', NAME, 'pg_restore', ...options], {
    stdio: [input, 'inherit', 'inherit'],
  });
  closeSync(input);
  if (load.status !== 0) undo(`${file} could not be restored`);

  const ids = sql(restored, ['SELECT count(*) FROM climbing_id']);
  const count = Number(ids.stdout);
  if (ids.status !== 0 || !(count > 0)) undo(`${file} has no climbs or areas`);

  const swap = sql('postgres', [
    `ALTER DATABASE ${DATABASE} RENAME TO ${before}`,
    `ALTER DATABASE ${restored} RENAME TO ${DATABASE}`,
  ]);
  if (swap.status !== 0) {
    const isUsed = swap.stderr.includes('is being accessed by other users');
    undo(
      isUsed
        ? `something is connected to ${DATABASE}. Stop the server and every other program that uses it, and try again`
        : swap.stderr.trim(),
    );
  }
  console.log(
    `db: restored ${file} with ${count} IDs.\n` +
      `The database from before is now ${before}. If you don't need it any more:\n` +
      `  docker exec ${NAME} dropdb -U postgres ${before}\n` +
      `Now run import:commons for each region: since the backup, a photo can have been deleted or\n` +
      `replaced on Commons. Then run import:map for each region: the backup can name a map file\n` +
      `that is not in data/maps/.`,
  );
}

/** Runs a command from the root of the repository, and ends with its exit code. */
function run([command, ...args]) {
  if (!command) fail('run needs a command');
  const address = `postgres://postgres:${PASSWORD}@127.0.0.1:5432/${DATABASE}`;
  const result = spawnSync(command, args, {
    cwd: repoDir,
    stdio: 'inherit',
    env: {
      ...process.env,
      DATABASE_URL: process.env.DATABASE_URL ?? address,
      // Not in target/, because `cargo clean` would delete it.
      BETA_PHOTOS: process.env.BETA_PHOTOS ?? join(repoDir, 'data', 'photos'),
      BETA_MAPS: process.env.BETA_MAPS ?? join(repoDir, 'data', 'maps'),
      BETA_PMTILES_IMAGE: process.env.BETA_PMTILES_IMAGE ?? config().pmtilesImage,
    },
  });
  if (result.error) fail(`can't run ${command}: ${result.error.message}`);
  process.exit(result.status ?? 1);
}

const [action, ...rest] = process.argv.slice(2);
if (action === 'start') await start();
else if (action === 'stop') process.exit(docker(['stop', NAME]).status ?? 1);
else if (action === 'backup') backup();
else if (action === 'restore') restore(rest);
else if (action === 'run') run(rest);
else fail('usage: node scripts/db.mjs start | stop | backup | restore <file> | run <command>');
