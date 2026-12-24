// Starts and stops the development database, and runs commands that use it.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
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

function createContainer() {
  const packageJson = JSON.parse(readFileSync(join(appDir, 'package.json'), 'utf8'));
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
    packageJson.config.postgisImage,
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

/** Runs a command from the root of the repository, and ends with its exit code. */
function run([command, ...args]) {
  if (!command) fail('run needs a command');
  const address = `postgres://postgres:${PASSWORD}@127.0.0.1:5432/${DATABASE}`;
  const result = spawnSync(command, args, {
    cwd: repoDir,
    stdio: 'inherit',
    env: { ...process.env, DATABASE_URL: process.env.DATABASE_URL ?? address },
  });
  if (result.error) fail(`can't run ${command}: ${result.error.message}`);
  process.exit(result.status ?? 1);
}

const [action, ...rest] = process.argv.slice(2);
if (action === 'start') await start();
else if (action === 'stop') process.exit(docker(['stop', NAME]).status ?? 1);
else if (action === 'run') run(rest);
else fail('usage: node scripts/db.mjs start | stop | run <command>');
