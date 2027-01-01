import { BASE, CRAGS, GROUP_LAYER, POINT_LAYER, mapStyle } from './map-style';

const style = mapStyle('beta://{z}/{x}/{y}', 'http://localhost/map/light');
const layer = (id: string) => style.layers.find((layer) => layer.id === id);
const place = (id: string) => style.layers.findIndex((layer) => layer.id === id);

describe('The style of the map', () => {
  it('has lines for cliffs and footpaths, below the names', () => {
    const names = style.layers.findIndex(({ type }) => type === 'symbol');
    for (const [id, source, kind] of [
      ['cliffs', 'earth', 'cliff'],
      ['footpaths', 'roads', 'path'],
    ]) {
      expect(layer(id)).toMatchObject({
        type: 'line',
        minzoom: 12,
        'source-layer': source,
        filter: ['==', ['get', 'kind'], kind],
      });
      expect(place(id)).toBeLessThan(names);
    }
    expect(layer('parking')).toMatchObject({ minzoom: 14, layout: { 'text-field': 'P' } });
  });

  it('has the crags above all others, as groups up to zoom 14', () => {
    const own = style.layers.filter((layer) => 'source' in layer && layer.source === CRAGS);
    expect(own).toHaveLength(4);
    expect(style.layers.slice(-4)).toEqual(own);
    expect([POINT_LAYER, GROUP_LAYER].map((id) => layer(id)?.type)).toEqual(['circle', 'circle']);
    expect(style.sources[CRAGS]).toMatchObject({
      cluster: true,
      clusterRadius: 40,
      clusterMaxZoom: 14,
    });
  });

  it('has each layer once, and no address of another server', () => {
    const ids = style.layers.map(({ id }) => id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(style.sources[BASE].maxzoom).toBe(15);
    expect('glyphs' in style).toBe(false);
    const addresses = JSON.stringify(style).match(/\w+:\/\/[^"]*/g);
    expect(addresses).toEqual(['http://localhost/map/light', 'beta://{z}/{x}/{y}']);
  });
});
