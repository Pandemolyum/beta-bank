// Reads the pack in fixtures/api/ with the WASM package, and compares its answers with those of
// the server in the same folder.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { before, test } from 'node:test';
import init, { coreVersion, PackReader, PackSearch } from '../src/wasm/beta-pack/beta_pack.js';

const IMAGES = 'https://example.org/images/';

const read = (path) => readFileSync(new URL(path, import.meta.url));
const fixture = (name) => read(`../../fixtures/api/${name}.json`).toString();

before(async () => {
  // Pass the bytes, because the generated loader can't fetch a file in Node.
  await init({ module_or_path: read('../src/wasm/beta-pack/beta_pack_bg.wasm') });
});

/** Calls `check` with a reader and frees it, also if the check fails. */
function withReader(check) {
  const reader = PackReader.read(fixture('pack'), IMAGES);
  try {
    check(reader);
  } finally {
    reader.free();
  }
}

/** Takes the images out of every photo, and returns them by file. */
function takeImages(answer) {
  const photos = answer.photo ? [answer.photo] : (answer.area ?? answer.route).photos;
  const images = new Map(photos.map((photo) => [photo.file, photo.images]));
  for (const photo of photos) photo.images = [];
  return images;
}

test('the answers are those of the server, apart from the images', () => {
  const copies = new Map(JSON.parse(fixture('pack')).photos.map(({ file, copy }) => [file, copy]));
  assert.equal(copies.size, 2);
  withReader((reader) => {
    for (const [name, ask] of [
      ['region', ({ area }) => reader.area(area.id)],
      ['long-wall', ({ area }) => reader.area(area.id)],
      ['crag', ({ area }) => reader.area(area.id)],
      ['climb', ({ route }) => reader.route(route.id)],
      ['photo', ({ photo }) => reader.photo(photo.file)],
    ]) {
      const expected = JSON.parse(fixture(name));
      const text = ask(expected);
      assert.ok(text, `${name}: no answer`);
      const answer = JSON.parse(text);
      for (const [file, images] of takeImages(answer)) {
        const { name, width, height } = copies.get(file);
        assert.deepEqual(images, [{ width, height, url: IMAGES + name }]);
      }
      takeImages(expected);
      assert.deepEqual(answer, expected, name);
    }
  });
});

test('the contents name everything that the reader answers for', () => {
  const pack = JSON.parse(fixture('pack'));
  const { area } = JSON.parse(fixture('region'));
  withReader((reader) => {
    const contents = JSON.parse(reader.contents());
    assert.deepEqual(Object.keys(contents), [
      ...['format', 'license', 'attribution', 'area', 'name', 'climb_count', 'ids', 'photos'],
      ...['images', 'crags', 'maps'],
    ]);
    for (const key of ['format', 'license', 'attribution', 'area']) {
      assert.deepEqual(contents[key], pack[key], key);
    }
    assert.equal(contents.area, area.id);
    assert.equal(contents.name, 'Red River Gorge');
    assert.equal(contents.climb_count, 7);
    const ids = [...pack.inside, ...pack.old_ids].map(([id]) => id);
    assert.deepEqual(contents.ids, ids.sort());
    assert.deepEqual(contents.photos, ['Long, from below.jpg', 'Made-up Wall.jpg']);
    const copies = pack.photos.map(({ copy: { name, bytes } }) => ({ name, bytes }));
    assert.deepEqual(
      contents.images,
      copies.sort((a, b) => (a.name < b.name ? -1 : 1)),
    );
    for (const id of contents.ids) assert.ok(reader.area(id) ?? reader.route(id), id);
    for (const file of contents.photos) assert.ok(reader.photo(file), file);
  });
});

test('the contents have the crags and map files of the server', () => {
  const map = JSON.parse(fixture('map'));
  withReader((reader) => {
    const contents = JSON.parse(reader.contents());
    // All crags of the made-up data are in the region.
    assert.ok(map.crags.length > 1);
    assert.deepEqual(contents.crags, map.crags);
    assert.equal(map.maps.length, 1);
    assert.deepEqual(contents.maps, map.maps);
    for (const { id, above } of contents.crags) {
      assert.ok(reader.area(id), id);
      assert.ok(above.includes(contents.area), id);
    }
  });
  // A pack from before the maps.
  const older = JSON.parse(fixture('pack'));
  delete older.maps;
  const reader = PackReader.read(JSON.stringify(older), IMAGES);
  assert.equal(JSON.parse(reader.contents()).maps, null);
  reader.free();
});

test('there is no answer for what is not inside', () => {
  withReader((reader) => {
    // An area above is only partly in the pack.
    const [above] = JSON.parse(fixture('pack')).around[0];
    const { route } = JSON.parse(fixture('climb'));
    assert.equal(reader.area(above), undefined);
    assert.equal(reader.area(route.id), undefined);
    assert.equal(reader.route('x'), undefined);
    assert.equal(reader.photo('x.jpg'), undefined);
  });
});

test('a pack that is not understood is an error', () => {
  const newer = JSON.stringify({ ...JSON.parse(fixture('pack')), format: 2 });
  assert.throws(() => PackReader.read(newer, IMAGES), { message: 'other format: 2' });
  for (const damaged of ['', '<html>', fixture('pack').slice(0, -10)]) {
    assert.throws(() => PackReader.read(damaged, IMAGES), { message: /^damaged: / });
  }
});

test('a search finds a climb after its pack was freed', () => {
  const search = new PackSearch();
  withReader((reader) => search.add(reader));
  const ask = (question) => search.answer(new URLSearchParams(question).toString());
  const answer = JSON.parse(ask({ q: 'löng' }));
  assert.deepEqual(Object.keys(answer), ['license', 'attribution', 'search']);
  const [first] = answer.search.climbs.items;
  assert.equal(first.climb.name, 'Long');
  assert.ok(first.path.length > 0);
  assert.equal(answer.search.areas.items[0].area.name, 'Long Wall');
  // What can't be read is no empty result.
  for (const question of [
    { routes: 'yds:5.99:' },
    { in: 'x' },
    { types: 'sprot' },
    { q: 'x'.repeat(101) },
  ]) {
    assert.equal(ask(question), undefined);
  }
  search.free();
});

test('a search gives the answers of the server', () => {
  const search = new PackSearch();
  withReader((reader) => search.add(reader));
  for (const [name, question] of [
    ['search', { q: 'long' }],
    ['search-filter', { routes: 'yds:5.6:5.9' }],
  ]) {
    const answer = search.answer(new URLSearchParams(question).toString());
    assert.deepEqual(JSON.parse(answer), JSON.parse(fixture(name)), name);
  }
  search.free();
});

test('the package also has the exports of beta-core', () => {
  assert.match(coreVersion(), /^\d+\.\d+\.\d+$/);
});
