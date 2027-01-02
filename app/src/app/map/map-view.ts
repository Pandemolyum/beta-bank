import { DOCUMENT, InjectionToken, inject } from '@angular/core';
import type {
  GeoJSONSource,
  LngLat,
  Map as LibraryMap,
  Point,
  VectorTileSource,
} from 'maplibre-gl';
import type { Crag } from './map-data';
import { BASE, CRAGS, GROUP_LAYER, POINT_LAYER, mapStyle } from './map-style';
import { MapTiles } from './map-tiles';

export interface View {
  readonly latitude: number;
  readonly longitude: number;
  readonly zoom: number;
}

export interface MapViewOptions {
  readonly container: HTMLElement;
  /** A place, or the crags that must be on the screen. */
  readonly start: View | readonly Crag[];
  readonly unit: 'm' | 'ft';
  /** For screen readers. */
  readonly label: string;
  /** The IDs of the crags near a tap. Empty if there are none. */
  readonly chosen: (ids: readonly string[]) => void;
  /** Not called while the map follows the climber, or is still centred on their position. */
  readonly moved: (view: View) => void;
  readonly failed: (problem: MapProblem) => void;
  /** The position of the climber is known. Nobody gets the position itself. */
  readonly located: () => void;
}

export type MapProblem = 'not drawn' | 'not allowed' | 'no position';

export interface MapViewApi {
  setCrags(crags: readonly Crag[]): void;
  /** Loads the tiles again, because there are new files or a network. */
  reloadTiles(): void;
  remove(): void;
}

/** Loads MapLibre and draws the map. Fails if it can't. Tests provide a fake one. */
export const MAP_VIEW = new InjectionToken<(options: MapViewOptions) => Promise<MapViewApi>>(
  'MAP_VIEW',
  {
    providedIn: 'root',
    factory: () => {
      const document = inject(DOCUMENT);
      const tiles = inject(MapTiles);
      // Starts now, while the page waits for the crags. `createMapView` reports an error.
      void import('maplibre-gl').catch(() => undefined);
      return (options) => createMapView(document, tiles, options);
    },
  },
);

const PROTOCOL = 'beta';
const TILES = `${PROTOCOL}://{z}/{x}/{y}`;
const MAX_ZOOM = 18;
/** The first view is not closer. */
const MAX_START_ZOOM = 15;
/** Between the crags and the edges in the first view, in pixels. */
const START_PADDING = 40;
/** How exactly a finger can hit a point, in pixels. */
const NEAR = 22;
/** Without a view of the sky, there is no position after this. */
const POSITION_MS = 30_000;
/** A view whose centre is at most so many metres from the position would give it away. */
const AT_POSITION_METRES = 20;
/** In the error of the browser: the climber does not allow it. */
const PERMISSION_DENIED = 1;
/** MapLibre restores a lost context by itself, but not always. */
const RESTORE_MS = 5000;

async function createMapView(
  document: Document,
  tiles: MapTiles,
  options: MapViewOptions,
): Promise<MapViewApi> {
  const address = (file: string) => new URL(`map/${file}`, document.baseURI).href;
  const [library] = await Promise.all([
    import('maplibre-gl'),
    loadStyles(document, address('maplibre-gl.css')),
  ]);
  library.setWorkerUrl(address('maplibre-gl-worker.mjs'));
  serveTiles(library, tiles);

  const { container, start } = options;
  const map = new library.Map({
    container,
    style: mapStyle(TILES, address('light')),
    ...camera(start),
    locale: { 'Map.Title': options.label },
    maxZoom: MAX_ZOOM,
    // The page draws it, with the date of the data.
    attributionControl: false,
    // North is always up.
    dragRotate: false,
    pitchWithRotate: false,
    touchPitch: false,
  });
  map.touchZoomRotate.disableRotation();
  map.keyboard.disableRotation();
  map.addControl(new library.NavigationControl({ showCompass: false }), 'top-right');
  const showsPosition = addPosition(library, map, options);
  const unit = options.unit === 'ft' ? 'imperial' : 'metric';
  map.addControl(new library.ScaleControl({ unit }), 'bottom-left');

  let crags: readonly Crag[] = [];
  // Before the style is loaded, there is no source yet.
  const showCrags = () => map.getSource<GeoJSONSource>(CRAGS)?.setData(features(crags));
  map.on('style.load', showCrags);

  map.on('click', ({ point }) => void tap(map, point, options.chosen));
  map.on('moveend', (event) => {
    const center = map.getCenter();
    // The view would be the position of the climber, which the app never stores. With reduced
    // motion, the button moves the map before it tells the position.
    if ('geolocateSource' in event || showsPosition(center)) return;
    options.moved({ latitude: center.lat, longitude: center.lng, zoom: map.getZoom() });
  });
  let restoring: ReturnType<typeof setTimeout> | undefined;
  map.on('webglcontextlost', () => {
    restoring = setTimeout(() => options.failed('not drawn'), RESTORE_MS);
  });
  map.on('webglcontextrestored', () => clearTimeout(restoring));
  const report = () => {
    if (describe(map, container)) map.off('idle', report);
  };
  map.on('idle', report);

  return {
    setCrags: (newCrags) => {
      crags = newCrags;
      showCrags();
    },
    reloadTiles: () => void map.getSource<VectorTileSource>(BASE)?.setTiles([TILES]),
    remove: () => {
      clearTimeout(restoring);
      map.remove();
    },
  };
}

/**
 * MapLibre keeps this function after the map is removed, so it must not hold a map or a page. It
 * replaces the one of an earlier map.
 */
function serveTiles({ addProtocol }: typeof import('maplibre-gl'), tiles: MapTiles): void {
  addProtocol(PROTOCOL, async ({ url }, { signal }) => {
    const [zoom, x, y] = url.slice(`${PROTOCOL}://`.length).split('/').map(Number);
    // An empty tile draws nothing.
    return { data: (await tiles.tile(zoom, x, y, signal)) ?? new ArrayBuffer(0) };
  });
}

/**
 * The button that shows the position and lets the map follow it. Returns if a view with this centre
 * would give the position away. When the map is removed, the button stops asking for the position.
 */
function addPosition(
  { GeolocateControl, LngLat }: typeof import('maplibre-gl'),
  map: LibraryMap,
  { failed, located }: MapViewOptions,
): (center: LngLat) => boolean {
  let isOn = false;
  /** The last one. It stays in this function. */
  let position: LngLat | undefined;
  const add = () => {
    const button = new GeolocateControl({
      positionOptions: { enableHighAccuracy: true, timeout: POSITION_MS },
      trackUserLocation: true,
    });
    button.on('trackuserlocationstart', () => (isOn = true));
    // Also after the climber has moved the map.
    button.on('trackuserlocationend', () => (isOn = false));
    button.on('geolocate', ({ coords }) => {
      position = new LngLat(coords.longitude, coords.latitude);
      located();
    });
    button.on('error', ({ code }: { code: number }) => {
      if (code !== PERMISSION_DENIED) return failed('no position');
      // It has switched itself off for good, but the climber can still allow it.
      isOn = false;
      map.removeControl(button);
      add();
      failed('not allowed');
    });
    map.addControl(button, 'top-right');
  };
  add();
  // Also after the climber has switched the button off: the map does not move then.
  return (center) =>
    position !== undefined && (isOn || center.distanceTo(position) <= AT_POSITION_METRES);
}

function camera(start: MapViewOptions['start']) {
  if ('zoom' in start) {
    return { center: [start.longitude, start.latitude] as [number, number], zoom: start.zoom };
  }
  const places = start.map(({ place }) => place);
  if (!places.length) return {};
  const [longitudes, latitudes] = [
    places.map(({ longitude }) => longitude),
    places.map(({ latitude }) => latitude),
  ];
  const bounds: [number, number, number, number] = [
    Math.min(...longitudes),
    Math.min(...latitudes),
    Math.max(...longitudes),
    Math.max(...latitudes),
  ];
  return { bounds, fitBoundsOptions: { padding: START_PADDING, maxZoom: MAX_START_ZOOM } };
}

function features(crags: readonly Crag[]) {
  return {
    type: 'FeatureCollection' as const,
    features: crags.map(({ id, name, place }) => ({
      type: 'Feature' as const,
      geometry: {
        type: 'Point' as const,
        coordinates: [place.longitude, place.latitude],
      },
      properties: { id, name: name ?? 'Unnamed area' },
    })),
  };
}

/** Chooses the crags near the tap. If a group is the nearest, the map zooms in on it. */
async function tap(map: LibraryMap, at: Point, chosen: MapViewOptions['chosen']): Promise<void> {
  const box: [[number, number], [number, number]] = [
    [at.x - NEAR, at.y - NEAR],
    [at.x + NEAR, at.y + NEAR],
  ];
  const found = map
    .queryRenderedFeatures(box, { layers: [POINT_LAYER, GROUP_LAYER] })
    .flatMap(({ geometry, properties }) => {
      if (geometry.type !== 'Point') return [];
      const [longitude, latitude] = geometry.coordinates;
      const center: [number, number] = [longitude, latitude];
      return [{ center, properties, distance: map.project(center).dist(at) }];
    })
    .filter(({ distance }) => distance <= NEAR)
    .sort((a, b) => a.distance - b.distance);
  const group: unknown = found[0]?.properties['cluster_id'];
  if (typeof group === 'number') {
    const source = map.getSource<GeoJSONSource>(CRAGS);
    const zoom = await source?.getClusterExpansionZoom(group);
    map.easeTo({ center: found[0].center, zoom });
    return;
  }
  const ids = found.flatMap(({ properties }) =>
    properties['id'] ? [String(properties['id'])] : [],
  );
  chosen([...new Set(ids)]);
}

/**
 * For the browser tests, which can't compare pictures, because fonts differ. Returns if the map has
 * drawn tiles and points: then it is not called again, because it looks at the whole screen.
 */
function describe(map: LibraryMap, container: HTMLElement): boolean {
  const own = [POINT_LAYER, GROUP_LAYER];
  const base = map.getStyle().layers.filter((layer) => 'source' in layer && layer.source === BASE);
  const count = (layers: string[]) => map.queryRenderedFeatures({ layers }).length;
  const [tiles, points] = [count(base.map(({ id }) => id)), count(own)];
  container.dataset['tiles'] = String(tiles);
  container.dataset['points'] = String(points);
  return tiles > 0 && points > 0;
}

/** The CSS of MapLibre is too large for a component, and only the map needs it. */
function loadStyles(document: Document, address: string): Promise<void> {
  if (document.querySelector(`link[href="${address}"]`)) return Promise.resolve();
  const link = document.createElement('link');
  link.rel = 'stylesheet';
  link.href = address;
  return new Promise((resolve, reject) => {
    link.onload = () => resolve();
    link.onerror = () => {
      link.remove();
      reject(new Error(`${address} did not load`));
    };
    document.head.append(link);
  });
}
