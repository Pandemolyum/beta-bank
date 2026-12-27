// Checks the lists in fixtures/expected/ in the WASM build. The Rust tests check
// the same lists natively, so a difference between the two builds fails a test.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { before, test } from 'node:test';
import init, {
  GradeReading,
  LengthReading,
  lineDistance,
  showGrade,
  TopoLine,
} from '../src/wasm/beta-core/beta_core.js';

const read = (path) => readFileSync(new URL(path, import.meta.url));

function entries(name) {
  const list = JSON.parse(read(`../../fixtures/expected/${name}.json`));
  assert.ok(list.length > 0);
  return list;
}

/** Calls `check` with the object and frees it, also if the check fails. */
function withObject(object, message, check) {
  assert.ok(object, `unreadable: ${message}`);
  try {
    check(object);
  } finally {
    object.free();
  }
}

before(async () => {
  // Pass the bytes, because the generated loader can't fetch a file in Node.
  await init({ module_or_path: read('../src/wasm/beta-core/beta_core_bg.wasm') });
});

test('grades give the expected results', () => {
  for (const entry of entries('grades')) {
    const message = JSON.stringify(entry);
    const grade = GradeReading.read(entry.system, entry.text);
    if (entry.unreadable) {
      assert.equal(grade, undefined, message);
      continue;
    }
    withObject(grade, message, () => {
      assert.equal(grade.uncertain, entry.uncertain, message);
      for (const [system, range] of Object.entries(entry.convert)) {
        assert.deepEqual(grade.convertTo(system), range ?? undefined, `to ${system}: ${message}`);
      }
    });
  }
});

test('lengths give the expected results', () => {
  for (const entry of entries('lengths')) {
    const message = JSON.stringify(entry);
    const length = LengthReading.read(entry.text);
    if (entry.unreadable) {
      assert.equal(length, undefined, message);
      continue;
    }
    withObject(length, message, () => {
      assert.ok(Math.abs(length.metres - entry.metres) < 0.000001, `${length.metres}: ${message}`);
      assert.equal(length.unitStated, entry.unit_stated, message);
      for (const [unit, value] of Object.entries(entry.convert)) {
        assert.equal(length.convertTo(unit), value ?? undefined, `to ${unit}: ${message}`);
      }
    });
  }
});

test('showGrade gives a converted, a named and a recorded grade', () => {
  for (const [system, text, expected] of [
    ['yds', '5.9', { system: 'french', converted: ['5b', '5c'], isNamed: false }],
    ['yds', '3rd', { system: undefined, converted: undefined, isNamed: true }],
    ['french', '7a+', { system: undefined, converted: undefined, isNamed: false }],
  ]) {
    withObject(showGrade(system, text, 'french'), text, (shown) => {
      const { system, converted, isNamed } = shown;
      assert.deepEqual({ system, converted, isNamed }, expected, text);
    });
  }
});

test('topo lines give the expected results and are written back unchanged', () => {
  for (const entry of entries('topo-lines')) {
    const message = JSON.stringify(entry);
    const line = TopoLine.parse(entry.text);
    if (entry.unreadable) {
      assert.equal(line, undefined, message);
      continue;
    }
    withObject(line, message, () => {
      assert.equal(line.encode(), entry.text);
      // Reading the points after encode() shows that the object is still usable.
      const points = Array.from({ length: line.pointCount }, (_, i) => ({
        x: line.x(i),
        y: line.y(i),
        marker: line.marker(i),
        dotted: line.dottedAfter(i),
      }));
      assert.deepEqual(points, entry.points, message);
    });
  }
});

test('distances to a line give the expected results', () => {
  for (const { points, at, size, distance } of entries('line-distances')) {
    const message = JSON.stringify({ points, at, size, distance });
    const found = lineDistance(new Float64Array(points.flat()), ...at, ...size);
    if (distance === null) assert.equal(found, undefined, message);
    else assert.ok(Math.abs(found - distance) < 0.000001, `${found}: ${message}`);
  }
});

test('an odd number of values gives no distance', () => {
  assert.equal(lineDistance(new Float64Array([0.1, 0.2, 0.3]), 0, 0, 1, 1), undefined);
});

test('unknown systems return undefined', () => {
  assert.equal(GradeReading.read('british', '5.9'), undefined);
  withObject(GradeReading.read('yds', '5.9'), '5.9', (grade) => {
    assert.equal(grade.convertTo('british'), undefined);
  });
});

test('an unknown unit returns undefined', () => {
  withObject(LengthReading.read('30'), '30', (length) => {
    assert.equal(length.convertTo('yd'), undefined);
  });
});

test('invalid point numbers return undefined', () => {
  withObject(TopoLine.parse('0.1,0.2B:'), '0.1,0.2B:', (line) => {
    for (const index of [1, -1]) {
      assert.equal(line.x(index), undefined);
      assert.equal(line.y(index), undefined);
      assert.equal(line.marker(index), undefined);
      assert.equal(line.dottedAfter(index), undefined);
    }
  });
});
