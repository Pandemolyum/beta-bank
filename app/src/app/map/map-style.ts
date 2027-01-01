import { layers, namedFlavor } from '@protomaps/basemaps';

type Layer = ReturnType<typeof layers>[number];

/** The source with the tiles. */
export const BASE = 'base';
/** The source with our crags. */
export const CRAGS = 'crags';

/** The most detailed tiles. The map enlarges them. */
const MAX_TILE_ZOOM = 15;
/** From the next zoom on, each crag has its own point. */
const MAX_GROUP_ZOOM = 14;
/** Crags that are at most so many pixels apart are one circle. */
const GROUP_RADIUS = 40;

/** One crag, and a group of them. */
export const POINT_LAYER = 'crag-points';
export const GROUP_LAYER = 'crag-groups';

const CLIFF_COLOR = '#6b4f3a';
// The paths of the original style are hard to see.
const PATH_COLOR = '#8a3b12';
const CLOSED_PATH_COLOR = '#8c8c8c';
const PARKING_COLOR = '#1f4e9c';
const CRAG_COLOR = '#14213d';
const FONT = ['Noto Sans Medium'];

/** So wide at zoom 12 and at zoom 16. */
const width = (from: number, to: number): ['interpolate', ['linear'], ['zoom'], ...number[]] => [
  'interpolate',
  ['linear'],
  ['zoom'],
  ...[12, from, 16, to],
];

/** What the style leaves out, or shows too weakly for someone on foot. */
const LINES = [
  {
    id: 'cliffs',
    type: 'line',
    source: BASE,
    'source-layer': 'earth',
    minzoom: 12,
    filter: ['==', ['get', 'kind'], 'cliff'],
    paint: { 'line-color': CLIFF_COLOR, 'line-width': width(0.8, 2.5) },
  },
  {
    id: 'footpaths',
    type: 'line',
    source: BASE,
    'source-layer': 'roads',
    minzoom: 12,
    filter: ['==', ['get', 'kind'], 'path'],
    paint: {
      'line-color': [
        'match',
        ['coalesce', ['get', 'access'], ''],
        ['no', 'private'],
        CLOSED_PATH_COLOR,
        PATH_COLOR,
      ],
      'line-width': width(1, 2.2),
      'line-dasharray': [2, 1.5],
    },
  },
] as unknown as readonly Layer[];

/** The symbols have none for parking. */
const PARKING = {
  id: 'parking',
  type: 'symbol',
  source: BASE,
  'source-layer': 'pois',
  minzoom: 14,
  filter: ['==', ['get', 'kind'], 'parking'],
  layout: { 'text-field': 'P', 'text-font': FONT, 'text-size': 13 },
  paint: { 'text-color': PARKING_COLOR, 'text-halo-color': '#ffffff', 'text-halo-width': 2 },
} as unknown as Layer;

const isGroup = ['has', 'point_count'];
const circle = (radius: number) => ({
  'circle-color': CRAG_COLOR,
  'circle-radius': radius,
  'circle-stroke-color': '#ffffff',
  'circle-stroke-width': 2,
});

const CRAG_LAYERS = [
  { id: POINT_LAYER, type: 'circle', source: CRAGS, filter: ['!', isGroup], paint: circle(8) },
  { id: GROUP_LAYER, type: 'circle', source: CRAGS, filter: isGroup, paint: circle(14) },
  {
    id: 'crag-counts',
    type: 'symbol',
    source: CRAGS,
    filter: isGroup,
    layout: {
      'text-field': ['get', 'point_count_abbreviated'],
      'text-font': FONT,
      'text-size': 13,
      'text-allow-overlap': true,
    },
    paint: { 'text-color': '#ffffff' },
  },
  {
    id: 'crag-names',
    type: 'symbol',
    source: CRAGS,
    filter: ['!', isGroup],
    layout: {
      'text-field': ['get', 'name'],
      'text-font': FONT,
      'text-size': 13,
      'text-anchor': 'top',
      'text-offset': [0, 0.9],
    },
    paint: { 'text-color': '#000000', 'text-halo-color': '#ffffff', 'text-halo-width': 2 },
  },
] as unknown as readonly Layer[];

/**
 * The light style of Protomaps, with our lines and crags. `tiles` is the address of a tile, and
 * `sprite` that of the symbols. There are no fonts: the map uses those of the phone.
 */
export function mapStyle(tiles: string, sprite: string) {
  const base = layers(BASE, namedFlavor('light'), { lang: 'en' });
  const names = base.findIndex(({ type }) => type === 'symbol');
  return {
    version: 8 as const,
    sprite,
    sources: {
      [BASE]: { type: 'vector' as const, tiles: [tiles], minzoom: 0, maxzoom: MAX_TILE_ZOOM },
      [CRAGS]: {
        type: 'geojson' as const,
        data: { type: 'FeatureCollection' as const, features: [] },
        cluster: true,
        clusterRadius: GROUP_RADIUS,
        clusterMaxZoom: MAX_GROUP_ZOOM,
      },
    },
    layers: [...base.slice(0, names), ...LINES, ...base.slice(names), PARKING, ...CRAG_LAYERS],
  };
}
