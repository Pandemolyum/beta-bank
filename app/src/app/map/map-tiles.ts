import { Service, inject } from '@angular/core';
import { PMTiles, Source } from 'pmtiles';
import { Downloads } from '../core/downloads';
import { Server, isNoAnswer } from '../core/server';
import type { MapSource } from './map-data';

/** In degrees. */
interface Box {
  readonly south: number;
  readonly west: number;
  readonly north: number;
  readonly east: number;
}

/** From this zoom on, a file has only the tiles that touch its box. Others reach far beyond it. */
const BOX_ZOOM = 8;

/** A file that can be asked for tiles. */
interface OpenFile {
  readonly key: string;
  readonly source: Source;
  /** Of a file on the phone, only its header says it: an `info` file may name another version. */
  box: Box | undefined;
  tiles: PMTiles;
  /** It can't be read, for a reason other than the network. */
  isBroken: boolean;
}

/** Finds the tiles of the map, first on the phone and then on the server. */
@Service()
export class MapTiles {
  private readonly downloads = inject(Downloads);
  private readonly server = inject(Server);

  private files: readonly OpenFile[] = [];

  /** Keeps the files that are already open, and tries the broken ones again. */
  use(files: readonly MapSource[]): void {
    this.files = files.map((file) => {
      const key = file.isOnPhone ? `phone/${file.name}` : `server/${file.file.name}`;
      const open = this.files.find((other) => other.key === key);
      if (!open) return this.open(file, key);
      // Not a copy: a request that is still running resets `tiles` after an error.
      open.isBroken = false;
      return open;
    });
  }

  /**
   * `undefined` if no file has it. Fails if only the network is missing, or if the map does not
   * need the tile any more.
   */
  async tile(
    zoom: number,
    x: number,
    y: number,
    cancelled?: AbortSignal,
  ): Promise<ArrayBuffer | undefined> {
    let noAnswer: unknown;
    for (const file of this.files) {
      if (file.isBroken) continue;
      try {
        if (zoom >= BOX_ZOOM && !touches(await boxOf(file), zoom, x, y)) continue;
        const found = await file.tiles.getZxy(zoom, x, y, cancelled);
        if (found) return found.data;
      } catch (error) {
        // Nothing is wrong with the file.
        if (cancelled?.aborted && (error as Partial<Error> | undefined)?.name === 'AbortError') {
          throw error;
        }
        // `PMTiles` keeps its errors, and would never ask again.
        file.tiles = new PMTiles(file.source);
        if (isNoAnswer(error)) {
          noAnswer = error;
        } else {
          console.error(file.key, error);
          file.isBroken = true;
        }
      }
    }
    if (noAnswer) throw noAnswer;
    return undefined;
  }

  /** Closes all files. */
  clear(): void {
    this.files = [];
  }

  private open(file: MapSource, key: string): OpenFile {
    const source = file.isOnPhone ? this.onPhone(file.name, key) : this.onServer(file.file, key);
    const box = file.isOnPhone ? undefined : file.file;
    return { key, source, box, tiles: new PMTiles(source), isBroken: false };
  }

  /** The whole file, because a local address can't give a part of it. */
  private onPhone(name: string, key: string): Source {
    let content: Promise<Blob> | undefined;
    return {
      getKey: () => key,
      getBytes: async (offset, length) => {
        content ??= this.downloads.openMap(name);
        try {
          const part = (await content).slice(offset, offset + length);
          return { data: await part.arrayBuffer() };
        } catch (error) {
          content = undefined;
          throw error;
        }
      },
    };
  }

  private onServer({ name }: { readonly name: string }, key: string): Source {
    return {
      getKey: () => key,
      getBytes: async (offset, length, cancelled) => ({
        data: await this.server.mapPart(name, offset, length, cancelled),
      }),
    };
  }
}

async function boxOf(file: OpenFile): Promise<Box> {
  if (file.box) return file.box;
  const { minLat, minLon, maxLat, maxLon } = await file.tiles.getHeader();
  return (file.box = { south: minLat, west: minLon, north: maxLat, east: maxLon });
}

function touches({ south, west, north, east }: Box, zoom: number, x: number, y: number): boolean {
  const count = 2 ** zoom;
  const longitude = (x: number) => (x / count) * 360 - 180;
  const latitude = (y: number) =>
    (Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / count))) * 180) / Math.PI;
  return (
    longitude(x) <= east &&
    longitude(x + 1) >= west &&
    latitude(y) >= south &&
    latitude(y + 1) <= north
  );
}
