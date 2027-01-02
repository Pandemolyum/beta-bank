import { newestMaps, readMapName } from './map-name';

const DIGITS = '0123456789abcdef'.repeat(4);
const TIME = '20270101040000';

describe('The name of a map file', () => {
  it('has the region and the time', () => {
    expect(readMapName(`red-river-gorge_${TIME}_${DIGITS}.pmtiles`)).toEqual({
      region: 'red-river-gorge',
      time: TIME,
      digits: DIGITS,
    });
  });

  it.each([
    '',
    'x.pmtiles',
    `${TIME}_${DIGITS}.pmtiles`,
    `_${TIME}_${DIGITS}.pmtiles`,
    `X_${TIME}_${DIGITS}.pmtiles`,
    `../x_${TIME}_${DIGITS}.pmtiles`,
    `x_${TIME.slice(1)}_${DIGITS}.pmtiles`,
    `x_${TIME}_${DIGITS.slice(1)}.pmtiles`,
    `x_${TIME}_${DIGITS}.pmtiles.part`,
  ])('is no other text (%s)', (name) => {
    expect(readMapName(name)).toBeUndefined();
  });

  it('says which map of a region is the newest', () => {
    const name = (region: string, time: string) => `${region}_${time}_${DIGITS}.pmtiles`;
    const [old, newer] = [name('a', TIME), name('a', '20270301040000')];
    const other = name('a-b', TIME);
    expect([...newestMaps([newer, other, old, 'x.pmtiles'])]).toEqual([
      ['a-b', other],
      ['a', newer],
    ]);
    expect([...newestMaps([])]).toEqual([]);
  });
});
