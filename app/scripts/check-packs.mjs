// Compares every answer from packs with the answer of the server, for all data in the database.
// Needs `npm run server`. Reads the packs with the WASM package, as the app will.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import init, { PackReader } from '../src/wasm/beta-pack/beta_pack.js';

const SERVER = process.env.BETA_SERVER ?? 'http://127.0.0.1:3000';
const IMAGES = 'images/';
const REQUESTS_AT_ONCE = 8;
const SHOWN_DIFFERENCES = 10;

function fail(message) {
  console.error(`check-packs: ${message}`);
  process.exit(1);
}

async function get(path) {
  let response;
  try {
    response = await fetch(SERVER + path);
  } catch {
    fail(`${SERVER} does not answer. Start it with: npm run server`);
  }
  return { status: response.status, text: await response.text(), headers: response.headers };
}

async function getJson(path) {
  const { status, text } = await get(path);
  if (status !== 200) fail(`${path} gives HTTP ${status}: ${text}`);
  return JSON.parse(text);
}

/** Without parsing, because `JSON.parse` turns `50.0` into `50`. No address has a `]`. */
const withoutImages = (text) => text.replaceAll(/"images":\[[^\]]*\]/g, '"images":[]');

const megabytes = (bytes) => `${(bytes / 1e6).toFixed(2)} MB`;

/** The place where two texts begin to differ. */
function difference(path, expected, found) {
  if (found === undefined) return `${path}: the reader has no answer`;
  let start = 0;
  while (start < expected.length && expected[start] === found[start]) start += 1;
  const part = (text) => text.slice(Math.max(0, start - 60), start + 60);
  return `${path}, from character ${start}:\n    server: ${part(expected)}\n    reader: ${part(found)}`;
}

/** The answers of the reader for everything inside, as functions by the address of the server. */
function questions(pack, reader) {
  const ask = {
    area: (id) => [`/v1/areas/${id}`, () => reader.area(id)],
    route: (id) => [`/v1/routes/${id}`, () => reader.route(id)],
  };
  const kinds = new Map(pack.inside);
  return [
    ...pack.inside.map(([id, kind]) => ask[kind](id)),
    ...pack.old_ids.map(([old, current]) => ask[kinds.get(current)](old)),
    ...pack.photos.map(({ file }) => [
      `/v1/photos/${encodeURIComponent(file)}`,
      () => reader.photo(file),
    ]),
  ];
}

/** Each photo must have its copy as its only image, or none without a copy. */
function wrongImages(pack, reader) {
  return pack.photos.flatMap(({ file, copy }) => {
    const images = JSON.parse(reader.photo(file) ?? '{}').photo?.images;
    const expected = copy
      ? [{ width: copy.width, height: copy.height, url: IMAGES + copy.name }]
      : [];
    const isRight = JSON.stringify(images) === JSON.stringify(expected);
    return isRight ? [] : [`${file}: the image is not the copy in the pack`];
  });
}

/** Returns the differences. */
async function check(id, name, memory) {
  const before = performance.now();
  const { status, text, headers } = await get(`/v1/packs/${id}`);
  if (status !== 200) return [`the pack of ${name} gives HTTP ${status}: ${text}`];
  const loaded = performance.now();
  const reader = PackReader.read(text, IMAGES);
  const read = performance.now();
  const pack = JSON.parse(text);
  const count = (wanted) => pack.inside.filter(([, kind]) => kind === wanted).length;

  const differences = wrongImages(pack, reader);
  const waiting = questions(pack, reader);
  const total = waiting.length;
  let readerTime = 0;
  const work = async () => {
    for (let next = waiting.pop(); next; next = waiting.pop()) {
      const [path, answer] = next;
      const expected = await get(path);
      const start = performance.now();
      const found = answer();
      readerTime += performance.now() - start;
      if (expected.status !== 200) {
        differences.push(`${path}: the server gives HTTP ${expected.status}`);
      } else if (found === undefined || withoutImages(found) !== withoutImages(expected.text)) {
        differences.push(
          difference(path, withoutImages(expected.text), found && withoutImages(found)),
        );
      }
    }
  };
  await Promise.all(Array.from({ length: REQUESTS_AT_ONCE }, work));

  const compressed = Number(headers.get('content-length'));
  const images = pack.photos.reduce((sum, { copy }) => sum + (copy?.bytes ?? 0), 0);
  const withoutCopy = pack.photos.filter(({ copy }) => !copy).map(({ file }) => file);
  console.log(
    [
      `${name} (${id})`,
      `  inside: ${count('area')} areas and ${count('route')} climbs, old IDs: ${pack.old_ids.length}`,
      `  photos: ${pack.photos.length}, with images of ${megabytes(images)}`,
      `  photos without a copy: ${withoutCopy.join(', ') || 'none'}`,
      `  size: ${megabytes(Buffer.byteLength(text))}, compressed ${megabytes(compressed)}`,
      `  loaded in ${(loaded - before).toFixed(0)} ms, read in ${(read - loaded).toFixed(0)} ms`,
      `  memory of the package: ${megabytes(memory.buffer.byteLength)}`,
      `  compared ${total} answers, ${(readerTime / total).toFixed(2)} ms each from the reader`,
      `  differences: ${differences.length}`,
    ].join('\n'),
  );
  reader.free();
  return differences;
}

const wasm = join(import.meta.dirname, '../src/wasm/beta-pack/beta_pack_bg.wasm');
const { memory } = await init({ module_or_path: readFileSync(wasm) });

let areas;
const [id] = process.argv.slice(2);
if (id) {
  const { area } = await getJson(`/v1/areas/${id}`);
  areas = [area];
} else {
  const { start } = await getJson('/v1/areas');
  if (!start) fail('the database has no areas. Run the imports first');
  areas = (await getJson(`/v1/areas/${start}`)).area.areas;
}
if (areas.length === 0) fail('there is no area below the start area');

const differences = [];
for (const area of areas) differences.push(...(await check(area.id, area.name, memory)));
for (const text of differences.slice(0, SHOWN_DIFFERENCES)) console.error(`\n${text}`);
if (differences.length > 0) fail(`${differences.length} answers differ`);
console.log('No difference.');
