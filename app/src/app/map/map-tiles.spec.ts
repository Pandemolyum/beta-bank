import { HttpErrorResponse } from '@angular/common/http';
import { TestBed } from '@angular/core/testing';
import { Downloads } from '../core/downloads';
import { Server, isNoAnswer } from '../core/server';
import { fakeMap, mapName } from '../testing';
import type { MapSource } from './map-data';
import { MapTiles } from './map-tiles';

/** The place of the tile 8/0/0, in the corner of the world. */
const CORNER = { south: 84.5, west: -179.9, north: 85, east: -179 };
const ELSEWHERE = { south: 37.4, west: -84.05, north: 38.1, east: -83.3 };

/** The number of the tile 8/0/0. All tiles of the zooms before it have lower ones. */
const FIRST_OF_ZOOM_8 = (4 ** 8 - 1) / 3;

function varint(value: number): number[] {
  return value < 128 ? [value] : [(value % 128) + 128, ...varint(Math.floor(value / 128))];
}

/** A PMTiles file with the tile 0/0/0 and the tile 8/0/0, which both have this text. */
function pmtiles(text: string, { south, west, north, east } = CORNER): ArrayBuffer {
  const tile = new TextEncoder().encode(text);
  const directory = [
    2,
    // The numbers of the tiles, how often each repeats, their lengths, and their places.
    ...[...varint(0), ...varint(FIRST_OF_ZOOM_8)],
    ...[1, 1],
    ...[...varint(tile.length), ...varint(tile.length)],
    ...[1, 1],
  ];
  const START = 127;
  const file = new Uint8Array(START + directory.length + tile.length);
  const view = new DataView(file.buffer);
  file.set(new TextEncoder().encode('PMTiles'));
  file[7] = 3;
  view.setBigUint64(8, BigInt(START), true);
  view.setBigUint64(16, BigInt(directory.length), true);
  view.setBigUint64(56, BigInt(START + directory.length), true);
  // Nothing is compressed, vector tiles, and zoom 0 to 8.
  file.set([1, 1, 1, 1, 0, 8], 96);
  for (const [index, degrees] of [west, south, east, north].entries()) {
    view.setInt32(102 + 4 * index, Math.round(degrees * 1e7), true);
  }
  file.set(directory, START);
  file.set(tile, START + directory.length);
  return file.buffer;
}

const noNetwork = () => Promise.reject(new HttpErrorResponse({ status: 0 }));

function create() {
  /** By the name of the file. */
  const phone = new Map<string, ArrayBuffer>();
  const server = new Map<string, ArrayBuffer>();
  const openMap = vi.fn<Downloads['openMap']>(async (name) => {
    const content = phone.get(name);
    if (!content) throw new Error(`${name}: 404`);
    return new Blob([content]);
  });
  const mapPart = vi.fn<Server['mapPart']>(async (name, offset, length) => {
    const content = server.get(name);
    if (!content) throw new HttpErrorResponse({ status: 404 });
    return content.slice(offset, offset + length);
  });
  TestBed.configureTestingModule({
    providers: [
      { provide: Downloads, useValue: { openMap } },
      { provide: Server, useValue: { mapPart } },
    ],
  });
  const tiles = TestBed.inject(MapTiles);
  const text = async (zoom: number, x: number, y: number) => {
    const tile = await tiles.tile(zoom, x, y);
    return tile && new TextDecoder().decode(tile);
  };
  return { tiles, phone, server, openMap, mapPart, text };
}

const [GORGE, LANA] = [mapName('gorge'), mapName('lana')];
const onPhone = (name: string): MapSource => ({ isOnPhone: true, name });
const onServer = (name: string, box = CORNER): MapSource => ({
  isOnPhone: false,
  file: { ...fakeMap(name), ...box },
});

describe('MapTiles', () => {
  beforeEach(() => vi.spyOn(console, 'error').mockImplementation(() => undefined));
  afterEach(() => vi.restoreAllMocks());

  it('takes a tile from the phone, and asks nobody', async () => {
    const { tiles, phone, server, openMap, mapPart, text } = create();
    phone.set(GORGE, pmtiles('phone'));
    server.set(GORGE, pmtiles('server'));
    tiles.use([onPhone(GORGE), onServer(GORGE)]);
    expect(await text(8, 0, 0)).toBe('phone');
    expect(await text(0, 0, 0)).toBe('phone');
    expect(mapPart).not.toHaveBeenCalled();
    // The file is opened only once, also if the list of files changes.
    tiles.use([onPhone(GORGE)]);
    expect(await text(0, 0, 0)).toBe('phone');
    expect(openMap).toHaveBeenCalledOnce();
  });

  it('reads only parts of a file on the server', async () => {
    const { tiles, server, mapPart, text } = create();
    server.set(GORGE, pmtiles('server'));
    tiles.use([onServer(GORGE)]);
    expect(await text(8, 0, 0)).toBe('server');
    const last = mapPart.mock.lastCall;
    expect(last?.slice(0, 1)).toEqual([GORGE]);
    expect(last?.[2]).toBe('server'.length);
  });

  it('has no tile where no file has one', async () => {
    const { tiles, phone, server, mapPart, text } = create();
    phone.set(GORGE, pmtiles('phone', ELSEWHERE));
    server.set(LANA, pmtiles('server', ELSEWHERE));
    tiles.use([onPhone(GORGE), onServer(LANA, ELSEWHERE)]);
    // From zoom 8 on, the boxes say so. Nobody is asked.
    expect(await text(8, 0, 0)).toBeUndefined();
    expect(mapPart).not.toHaveBeenCalled();
    // Below, each file is asked until one has the tile.
    expect(await text(1, 0, 0)).toBeUndefined();
    expect(mapPart).toHaveBeenCalled();
    tiles.clear();
    expect(await text(0, 0, 0)).toBeUndefined();
  });

  it('asks the server if a file on the phone can not be read', async () => {
    const { tiles, phone, server, openMap, text } = create();
    server.set(GORGE, pmtiles('server'));
    for (const broken of [undefined, new TextEncoder().encode('<html>'.repeat(99)).buffer]) {
      if (broken) phone.set(GORGE, broken);
      tiles.use([onPhone(GORGE), onServer(GORGE)]);
      expect(await text(0, 0, 0)).toBe('server');
      expect(console.error).toHaveBeenCalledOnce();
      // It is not tried for each tile.
      openMap.mockClear();
      expect(await text(0, 0, 0)).toBe('server');
      expect(openMap).not.toHaveBeenCalled();
      vi.mocked(console.error).mockClear();
    }
  });

  it('fails without a network, and works again with one', async () => {
    const { tiles, server, mapPart, text } = create();
    server.set(GORGE, pmtiles('server'));
    tiles.use([onServer(GORGE)]);
    mapPart.mockImplementationOnce(noNetwork);
    await expect(text(0, 0, 0)).rejects.toSatisfy(isNoAnswer);
    expect(console.error).not.toHaveBeenCalled();
    expect(await text(0, 0, 0)).toBe('server');
  });

  it('works again if the list of files changed during a request without an answer', async () => {
    const { tiles, server, mapPart, text } = create();
    server.set(GORGE, pmtiles('server'));
    tiles.use([onServer(GORGE)]);
    let fail: (error: unknown) => void = () => undefined;
    mapPart.mockImplementationOnce(() => new Promise((_, reject) => (fail = reject)));
    const first = text(0, 0, 0);
    tiles.use([onServer(GORGE), onServer(LANA)]);
    fail(new HttpErrorResponse({ status: 0 }));
    await expect(first).rejects.toSatisfy(isNoAnswer);
    expect(await text(0, 0, 0)).toBe('server');
  });

  it('goes on with the same file after a cancelled tile', async () => {
    const { tiles, server, mapPart, text } = create();
    server.set(GORGE, pmtiles('server'));
    tiles.use([onServer(GORGE)]);
    expect(await text(0, 0, 0)).toBe('server');
    mapPart.mockClear();
    const controller = new AbortController();
    mapPart.mockImplementationOnce(async (_name, _offset, _length, cancelled) => {
      controller.abort();
      throw cancelled?.reason;
    });
    await expect(tiles.tile(0, 0, 0, controller.signal)).rejects.toMatchObject({
      name: 'AbortError',
    });
    expect(console.error).not.toHaveBeenCalled();
    // Only the tile itself: the header and the directory are still known.
    expect(await text(0, 0, 0)).toBe('server');
    expect(mapPart).toHaveBeenCalledTimes(2);
  });

  it('draws nothing if the server does not have its file', async () => {
    const { tiles, mapPart, text } = create();
    tiles.use([onServer(GORGE)]);
    expect(await text(0, 0, 0)).toBeUndefined();
    expect(await text(8, 0, 0)).toBeUndefined();
    expect(mapPart).toHaveBeenCalledOnce();
  });

  it('has a tile from the phone although the network is missing', async () => {
    const { tiles, phone, mapPart, text } = create();
    phone.set(LANA, pmtiles('phone'));
    mapPart.mockImplementation(noNetwork);
    tiles.use([onServer(GORGE), onPhone(LANA)]);
    expect(await text(0, 0, 0)).toBe('phone');
  });
});
