import { HttpResourceRef } from '@angular/common/http';
import { Service, Signal, computed, inject } from '@angular/core';
import { CragEntry, MapAnswer, MapFile } from '../core/api-types';
import { Downloads } from '../core/downloads';
import { Server, answerOf } from '../core/server';

/** A point on the map. */
export interface Crag extends CragEntry {
  /** The date of the download it is from, or `null` if it is from the server. */
  readonly downloadedAt: string | null;
  /** The server has a hazard for it, and the download has none. */
  readonly hasNewHazard: boolean;
}

/** A file with tiles. One on the phone is known only by its name. */
export type MapSource =
  | { readonly isOnPhone: true; readonly name: string }
  | { readonly isOnPhone: false; readonly file: MapFile };

/** Combines the crags and map files of the downloads with those of the server. */
@Service()
export class MapData {
  private readonly downloads = inject(Downloads);
  private readonly server = inject(Server);

  /** Call it in an injection context. */
  load(): {
    readonly crags: Signal<readonly Crag[]>;
    /** Those on the phone first. */
    readonly files: Signal<readonly MapSource[]>;
    readonly resource: HttpResourceRef<MapAnswer | undefined>;
  } {
    const resource = this.server.map();
    const answer = answerOf(resource);
    return {
      resource,
      crags: computed(() => this.combine(answer()?.crags ?? [])),
      files: computed(() => [
        ...this.downloads.maps().map((name) => ({ isOnPhone: true, name }) as const),
        ...(answer()?.maps ?? []).map((file) => ({ isOnPhone: false, file }) as const),
      ]),
    };
  }

  /** A crag in a download comes from there, as its page does. The newest download counts. */
  private combine(fromServer: readonly CragEntry[]): readonly Crag[] {
    const crags = new Map<string, Crag>();
    for (const { state, info } of this.downloads.list()) {
      if (!info || state === 'unreadable') continue;
      for (const crag of info.contents.crags ?? []) {
        if (crags.has(crag.id)) continue;
        crags.set(crag.id, { ...crag, downloadedAt: info.downloaded_at, hasNewHazard: false });
      }
    }
    for (const crag of fromServer) {
      const downloaded = crags.get(crag.id);
      if (!downloaded) {
        crags.set(crag.id, { ...crag, downloadedAt: null, hasNewHazard: false });
      } else if (crag.has_hazards && !downloaded.has_hazards) {
        crags.set(crag.id, { ...downloaded, hasNewHazard: true });
      }
    }
    return [...crags.values()];
  }
}
