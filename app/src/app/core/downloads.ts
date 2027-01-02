import { HttpErrorResponse } from '@angular/common/http';
import { Service, Signal, computed, inject, signal } from '@angular/core';
import { Answer, CragEntry, MapFile, SearchAnswer } from './api-types';
import { failOn, until } from './cancel';
import { DeviceFiles } from './device-files';
import { newestMaps, readMapName } from './map-name';
import { Asked, PackProblem, PackReaders, SearchText } from './pack-reader';
import { SearchQuestion, textOf } from './search-question';
import { Server, isNoAnswer } from './server';

/** What is inside a pack, as `beta-pack` says it. */
export interface Contents extends Answer {
  readonly format: number;
  /** The current ID, also if the app asked with an old one. */
  readonly area: string;
  readonly name: string | null;
  readonly climb_count: number;
  /** Of all areas and climbs inside, also old ones. In lower case. */
  readonly ids: readonly string[];
  readonly photos: readonly string[];
  readonly images: readonly { readonly name: string; readonly bytes: number }[];
  /** The points on the map. An `info` file from before the maps has neither of these two. */
  readonly crags?: readonly CragEntry[];
  /** `null` if the pack is older than the maps. */
  readonly maps?: readonly MapFile[] | null;
}

/** An `info` file. */
export interface DownloadInfo {
  readonly version: number;
  readonly downloaded_at: string;
  readonly pack: string;
  readonly pack_bytes: number;
  readonly contents: Contents;
}

export interface Download {
  /** The name of the folder. */
  readonly area: string;
  /** `undefined` if no `info` file can be read. */
  readonly info: DownloadInfo | undefined;
  readonly state: 'complete' | 'incomplete' | 'unreadable';
  readonly missing: Missing & { readonly bytes: number };
  /** `null` if the download does not know. An update helps. */
  readonly mapCount: number | null;
}

/** What a download still needs. */
export interface Missing {
  readonly photos: number;
  readonly maps: number;
  /** For each missing map, an older one of its region is on the phone. */
  readonly hasOlderMaps: boolean;
}

/** `area` is the ID that the app asked for, and after the pack is stored, that of the download. */
export type Activity =
  | { readonly step: 'checking'; readonly area: string }
  /** `isUpdate` if there is an older download of this area. */
  | {
      readonly step: 'asking';
      readonly area: string;
      readonly isUpdate: boolean;
      readonly photos: number;
      readonly maps: number;
      readonly bytes: number;
    }
  /** `doneBytes` of `bytes` are loaded. */
  | {
      readonly step: 'loading';
      readonly area: string;
      readonly doneBytes: number;
      readonly bytes: number;
    };

export interface Problem {
  readonly area: string;
  readonly text: string;
}

export interface Found {
  readonly body: unknown;
  readonly downloadedAt: string;
}

/** What a search finds in the downloads, and what it did not search. */
export interface SearchedDownloads {
  /** `null` if there is a problem, or if no download can be searched. */
  readonly answer: SearchAnswer | null;
  /** Of the oldest download that counts. */
  readonly downloadedAt: string | null;
  /** The areas that were searched. The server leaves them out. */
  readonly areas: readonly string[];
  /** The limit is completely in a download, so the server is not needed. */
  readonly isComplete: boolean;
  /** The names of the downloads that can't be searched. `null` for one without a name. */
  readonly unreadable: readonly (string | null)[];
  /** The package does not load, or the list of downloads can't be read. */
  readonly hasFailed: boolean;
}

const NOT_SEARCHED: SearchedDownloads = {
  answer: null,
  downloadedAt: null,
  areas: [],
  isComplete: false,
  unreadable: [],
  hasFailed: false,
};

/** The format of a pack that this version of the app reads: `FORMAT` of `beta-pack`. */
export const PACK_FORMAT = 1;

const INFO_VERSION = 1;

/** The pages wait for the list of downloads, but not longer. */
export const LIST_TIMEOUT_MS = 3000;

const ROOT = 'downloads';
const IMAGES = `${ROOT}/images`;
/** The map files. All downloads in a region share the newest one. */
const MAPS = `${ROOT}/maps`;

const TEXTS = {
  noAnswer: "Can't reach the server",
  tooLarge: 'This area is too large to download. Choose an area in it.',
  gone: 'The server does not have this area any more',
  serverProblem: 'The server has a problem',
  otherFormat: 'This version of the app is too old for this area. Update the app.',
  damaged: 'The download arrived damaged. Try again.',
  notLoaded: 'A part of the app did not load. Start the app again.',
  notSaved: 'Could not save the download. The storage may be full.',
  notDeleted: 'Could not delete the download. Try again.',
};

/** The end of a download, with the text for the climber. */
class Failure extends Error {}

/** An image or a map file that is not on the phone yet. */
interface MissingFile {
  readonly kind: 'photo' | 'map';
  readonly name: string;
  readonly bytes: number;
  /** The SHA-256 value of its content. */
  readonly digits: string;
  /** Only of a map: an older one of its region is on the phone. */
  readonly hasOlder: boolean;
}

/** A folder in `downloads/`, apart from those of the images and the map files. */
interface Folder {
  readonly area: string;
  /** The `info` file that counts: the newest one that can be read. */
  readonly current: { readonly file: string; readonly info: DownloadInfo } | undefined;
  /** It has an `info` file that can't be read, so nobody knows which files that one names. */
  readonly hasUnreadableInfo: boolean;
}

/** The areas on the phone. The pages of everything in them come from here. */
@Service()
export class Downloads {
  private readonly files = inject(DeviceFiles);
  private readonly readers = inject(PackReaders);
  private readonly server = inject(Server);

  readonly isAvailable = this.files.isAvailable;

  private readonly folders = signal<readonly Folder[]>([]);
  /** The names of the images on the phone. */
  private readonly images = signal<ReadonlySet<string>>(new Set());
  /** The names of the map files on the phone, also old ones. */
  private readonly mapFiles = signal<ReadonlySet<string>>(new Set());
  /** The newest ones by their region. Only these are drawn. */
  private readonly newestMaps = computed(() => newestMaps(this.mapFiles()));
  /** The names of the newest map of each region on the phone. */
  readonly maps = computed<readonly string[]>(() => [...this.newestMaps().values()]);
  /** What all downloads share. No other folder in `downloads/` may have these names. */
  private readonly shared = {
    photo: {
      folder: IMAGES,
      stored: this.images,
      isComplete: (name: string) => !name.endsWith('.part'),
      load: this.server.image.bind(this.server),
    },
    map: {
      folder: MAPS,
      stored: this.mapFiles,
      isComplete: (name: string) => readMapName(name) !== undefined,
      load: this.server.mapFile.bind(this.server),
    },
  };
  /** The packs that the reader could not read, by their path. */
  private readonly brokenPacks = signal<ReadonlySet<string>>(new Set());

  /** The newest first. Those that can't be read are last. */
  readonly list: Signal<readonly Download[]> = computed(() => {
    const downloads = this.folders().map((folder) => this.describe(folder));
    const time = ({ state, info }: Download) =>
      state === 'unreadable' ? '' : (info?.downloaded_at ?? '');
    return downloads.sort((a, b) => compareTexts(time(b), time(a)));
  });

  /**
   * What a search needs of `list`, the newest first. It stays the same while images and maps are
   * stored, so that an open search is not repeated after each file.
   */
  private readonly infos = computed(
    () =>
      this.folders()
        .map(({ current }) => current?.info)
        .sort((a, b) => compareTexts(b?.downloaded_at ?? '', a?.downloaded_at ?? '')),
    { equal: (a, b) => a.length === b.length && a.every((info, place) => info === b[place]) },
  );

  /**
   * Of all packs, images and map files on the phone. A file that several downloads share counts
   * once.
   */
  readonly totalBytes = computed(() => {
    const infos = this.folders().flatMap(({ current }) => (current ? [current.info] : []));
    const images = new Map(
      infos.flatMap(({ contents }) => contents.images.map(({ name, bytes }) => [name, bytes])),
    );
    const stored = [...images].filter(([name]) => this.images().has(name));
    const named = infos.flatMap(({ contents }) => contents.maps ?? []);
    const maps = [...this.mapFiles()].map((name) => {
      const region = readMapName(name)?.region;
      // The download that named it can be deleted, while another one still needs the region.
      const file =
        named.find((file) => file.name === name) ??
        named.find((file) => readMapName(file.name)?.region === region);
      return file?.bytes ?? 0;
    });
    return (
      infos.reduce((sum, info) => sum + info.pack_bytes, 0) +
      stored.reduce((sum, [, bytes]) => sum + bytes, 0) +
      maps.reduce((sum, bytes) => sum + bytes, 0)
    );
  });

  private readonly currentActivity = signal<Activity | null>(null);
  readonly activity = this.currentActivity.asReadonly();
  private readonly currentProblem = signal<Problem | null>(null);
  readonly problem = this.currentProblem.asReadonly();

  /** The new IDs of areas whose old ID the app asked for, since its start. */
  private readonly newIds = signal<ReadonlyMap<string, string>>(new Map());

  /** The local address of the folder with the images. */
  private imagesAddress = '';
  private readonly currentListState = signal<'reading' | 'read' | 'failed'>('reading');
  /** Only after `read`, an empty list means that there are no downloads. */
  readonly listState = this.currentListState.asReadonly();
  /** Ends when the list of downloads is known, or can't be read. */
  private readonly known = deferred();
  /** Something could not be listed, so it is not known what is not needed any more. */
  private isUnsure = false;
  private readonly loaded = deferred();
  /** Ends with all of `load`, and then after each `remove`. They never run at the same time. */
  private last = this.loaded.promise;

  private abort: () => void = () => undefined;
  private agree: () => void = () => undefined;

  /** Reads what is on the phone, and then cleans up. Never throws. Call it once. */
  async load(): Promise<void> {
    if (!this.isAvailable) return;
    try {
      const listing = this.listFiles().catch((error: unknown) => {
        console.error(error);
        this.isUnsure = true;
      });
      const reading = [this.files.address(IMAGES), this.readFolders(), listing] as const;
      const [address, folders] = await Promise.all(reading);
      this.imagesAddress = address;
      this.folders.set(folders.filter(isDownload));
      this.currentListState.set('read');
    } catch (error) {
      console.error(error);
      this.isUnsure = true;
      this.currentListState.set('failed');
    }
    this.known.resolve();
    await this.cleanUp();
    this.loaded.resolve();
  }

  /** An open page can still have the old ID of an area that got a new one with its download. */
  currentId(area: string): string {
    return this.newIds().get(area) ?? area;
  }

  /** "Download", "Update" and "Continue". Does nothing while another download runs. */
  async start(area: string): Promise<void> {
    if (!this.isAvailable || this.activity()) return;
    this.currentProblem.set(null);
    this.currentActivity.set({ step: 'checking', area });
    const controller = new AbortController();
    const cancelled = controller.signal;
    this.abort = () => controller.abort();
    try {
      await Promise.race([this.last, failOn(cancelled)]);
    } catch {
      // Nothing has started, and the work before may still clean up.
      this.currentActivity.set(null);
      return;
    }
    let problem: string | undefined;
    try {
      await this.run(area, cancelled);
    } catch (error) {
      if (!cancelled.aborted) problem = problemText(error);
    }
    await this.cleanUp();
    if (problem) this.currentProblem.set({ area: this.currentId(area), text: problem });
    this.currentActivity.set(null);
  }

  /** The climber agrees to load the images and maps. */
  confirm(): void {
    this.agree();
  }

  cancel(): void {
    this.abort();
  }

  /** Does nothing while a download runs. */
  async remove(area: string): Promise<void> {
    if (!this.isAvailable || this.activity()) return;
    this.currentProblem.set(null);
    this.last = this.last.then(async () => {
      try {
        await this.removeFolder(area);
      } catch (error) {
        console.error(error);
        this.currentProblem.set({ area, text: TEXTS.notDeleted });
        const folder = await this.readFolder(area);
        this.setFolder(area, isDownload(folder) ? folder : undefined);
      }
      await this.cleanUp();
    });
    await this.last;
  }

  /**
   * Not a promise if the pack is in memory. `undefined` if no download has this area, climb or
   * photo.
   */
  answer(asked: Asked): Found | undefined | Promise<Found | undefined> {
    if (!this.isAvailable) return undefined;
    if (this.listState() !== 'reading') return this.find(asked);
    return this.knownList().then(() => this.find(asked));
  }

  /**
   * `null` if there are no downloads, or if this is not the app. Never fails. Not a promise if the
   * index of the downloads is in memory. Reads signals, so that a new download counts.
   */
  search(question: SearchQuestion): SearchedDownloads | null | Promise<SearchedDownloads | null> {
    if (!this.isAvailable) return null;
    if (this.listState() !== 'reading') return this.searchList(question);
    return this.knownList().then(() => this.searchList(question));
  }

  /** Ends after some time also without the list. */
  private knownList(): Promise<void> {
    const timeout = new Promise<void>((resolve) => setTimeout(resolve, LIST_TIMEOUT_MS));
    return Promise.race([this.known.promise, timeout]);
  }

  /** The content of one of `maps`. */
  openMap(name: string): Promise<Blob> {
    return this.files.readBlob(`${MAPS}/${name}`);
  }

  // ---------- Answers ----------

  private find(asked: Asked): Found | undefined | Promise<Found | undefined> {
    const id = asked.id.toLowerCase();
    const has = ({ contents }: DownloadInfo) =>
      asked.kind === 'photo' ? contents.photos.includes(asked.id) : contents.ids.includes(id);
    const infos = this.list().flatMap(({ state, info }) =>
      info && state !== 'unreadable' && has(info) ? [info] : [],
    );
    return this.ask(asked, infos);
  }

  /** The answer of the first of these downloads that has one. */
  private ask(
    asked: Asked,
    [info, ...others]: readonly DownloadInfo[],
  ): Found | undefined | Promise<Found | undefined> {
    if (!info) return undefined;
    const path = packPath(info);
    const use = (text: string | undefined) =>
      text === undefined
        ? this.ask(asked, others)
        : { body: JSON.parse(text) as unknown, downloadedAt: info.downloaded_at };
    const fail = (error: unknown) => {
      // It was updated or deleted in the meantime, so the file is gone.
      if (!this.isCurrent(info)) return this.find(asked);
      console.error(error);
      // The pack may be fine if only the reader did not load.
      if (!isNotLoaded(error)) this.markBroken(path);
      return this.ask(asked, others);
    };
    try {
      const load = () => this.files.readText(path);
      const text = this.readers.answer(path, asked, this.imagesAddress, load);
      return text instanceof Promise ? text.then(use, fail) : use(text);
    } catch (error) {
      return fail(error);
    }
  }

  private isCurrent(info: DownloadInfo): boolean {
    return this.folders().some(({ current }) => current?.info === info);
  }

  private markBroken(path: string): void {
    if (this.brokenPacks().has(path)) return;
    this.brokenPacks.update((paths) => new Set([...paths, path]));
  }

  // ---------- Search ----------

  private searchList(
    question: SearchQuestion,
  ): SearchedDownloads | null | Promise<SearchedDownloads | null> {
    const list = this.infos();
    if (this.listState() !== 'read') return { ...NOT_SEARCHED, hasFailed: true };
    if (!list.length) return null;
    // Also those with a damaged pack. Otherwise marking one as broken would make the index new.
    const infos = list.flatMap((info) => (info?.contents.format === PACK_FORMAT ? [info] : []));
    const nameOf = (info: DownloadInfo | undefined) => info?.contents.name ?? null;
    const nothing = { ...NOT_SEARCHED, unreadable: list.map(nameOf) };
    if (!infos.length) return nothing;

    const use = ({ text, skipped }: SearchText) => {
      const failed = infos.filter((info) => skipped.has(packPath(info)));
      // One was updated or deleted in the meantime, so its file is gone.
      if (!failed.every((info) => this.isCurrent(info))) return this.searchList(question);
      for (const info of failed) {
        if (!this.brokenPacks().has(packPath(info))) console.error(skipped.get(packPath(info)));
        this.markBroken(packPath(info));
      }
      const searched = infos.filter((info) => !skipped.has(packPath(info)));
      if (!searched.length) return nothing;
      const limit = question.in;
      const whole = searched.filter(({ contents }) => limit && contents.ids.includes(limit));
      return {
        answer: JSON.parse(text) as SearchAnswer,
        // The newest one is first.
        downloadedAt: (whole.length ? whole : searched).at(-1)?.downloaded_at ?? null,
        areas: searched.map(({ contents }) => contents.area),
        isComplete: whole.length > 0,
        unreadable: list.filter((info) => !info || !searched.includes(info)).map(nameOf),
        hasFailed: false,
      };
    };
    const fail = (error: unknown) => {
      console.error(error);
      return { ...NOT_SEARCHED, hasFailed: true };
    };
    try {
      const packs = infos.map((info) => {
        const key = packPath(info);
        return { key, load: () => this.files.readText(key) };
      });
      const found = this.readers.search(packs, textOf(question));
      return found instanceof Promise ? found.then(use).catch(fail) : use(found);
    } catch (error) {
      return fail(error);
    }
  }

  // ---------- Downloading ----------

  private async run(area: string, cancelled: AbortSignal): Promise<void> {
    const pack = await until(this.server.pack(area), cancelled);
    const downloadedAt = new Date();
    const contents = await this.readers.contents(pack);
    // It can have changed since the start of the app.
    await saving(this.listFiles());
    cancelled.throwIfAborted();

    const files = this.missingFiles(contents);
    const { photos, maps, bytes } = this.missingOf(files);
    if (files.length) {
      const { promise: confirmed, resolve } = deferred();
      this.agree = resolve;
      const older = [contents.area, area.toLowerCase()];
      const isUpdate = this.folders().some((folder) => older.includes(folder.area));
      this.currentActivity.set({ step: 'asking', area, isUpdate, photos, maps, bytes });
      await Promise.race([confirmed, failOn(cancelled)]);
      this.currentActivity.set({ step: 'loading', area, doneBytes: 0, bytes });
    }
    await this.store(area, pack, contents, downloadedAt, cancelled);

    let done = 0;
    for (const file of files) {
      cancelled.throwIfAborted();
      const progress = (loaded: number) => {
        const doneBytes = done + Math.min(loaded, file.bytes);
        this.currentActivity.set({ step: 'loading', area: contents.area, doneBytes, bytes });
      };
      const blob = await this.loadFile(file, progress, cancelled);
      if (!blob) continue;
      const { folder, stored } = this.shared[file.kind];
      await saving(this.files.writeBlob(`${folder}/${file.name}`, blob));
      stored.update((names) => new Set([...names, file.name]));
      done += file.bytes;
      progress(0);
    }
  }

  /** `undefined` if this file fails for its own reason. The others can still be loaded. */
  private async loadFile(
    { kind, name, bytes, digits }: MissingFile,
    progress: (bytes: number) => void,
    cancelled: AbortSignal,
  ): Promise<Blob | undefined> {
    try {
      const blob = await until(this.shared[kind].load(name, progress), cancelled);
      if (blob.size !== bytes) throw new Error(`${blob.size} bytes in place of ${bytes}`);
      if ((await sha256(blob)) !== digits) throw new Error('another SHA-256 value');
      return blob;
    } catch (error) {
      if (cancelled.aborted || isNoAnswer(error)) throw error;
      console.error(name, error);
      return undefined;
    }
  }

  /**
   * The `info` file is written last, because it makes the download exist. Until then, the climber
   * can cancel.
   */
  private async store(
    asked: string,
    text: string,
    contents: Contents,
    downloadedAt: Date,
    cancelled: AbortSignal,
  ): Promise<void> {
    const { area } = contents;
    const folder = `${ROOT}/${area}`;
    const older = await saving(this.names(folder));
    // Higher than all others, also if the clock was changed.
    const time = Math.max(downloadedAt.getTime(), ...older.map((name) => timeOf(name) + 1));
    const pack = `pack-${time}.json`;
    const info: DownloadInfo = {
      version: INFO_VERSION,
      downloaded_at: downloadedAt.toISOString(),
      pack,
      pack_bytes: new Blob([text]).size,
      contents,
    };
    const file = `info-${time}.json`;
    await saving(this.files.writeText(`${folder}/${pack}`, text));
    cancelled.throwIfAborted();
    await saving(this.files.writeText(`${folder}/${file}`, JSON.stringify(info)));

    // From here on, the pages use it. What fails now is only in the way, until the next clean-up.
    const before = this.folders().find((folder) => folder.area === area);
    const current = { file, info };
    const hasUnreadableInfo = before?.hasUnreadableInfo ?? false;
    this.setFolder(area, { area, current, hasUnreadableInfo });
    const old = asked.toLowerCase();
    if (old !== area) {
      this.newIds.update((ids) => new Map(ids).set(old, area));
      this.currentActivity.update((activity) => activity && { ...activity, area });
    }
    try {
      // Also those that can't be read: the new one replaces them.
      await this.removeInfos(folder, older);
      this.setFolder(area, { area, current, hasUnreadableInfo: false });
      if (old !== area && this.folders().some((folder) => folder.area === old)) {
        await this.removeFolder(old);
      }
    } catch (error) {
      console.error(error);
    }
  }

  // ---------- Files ----------

  private async names(folder: string): Promise<string[]> {
    return (await this.files.list(folder)).map(({ name }) => name);
  }

  /** The images and the map files. */
  private async listFiles(): Promise<void> {
    const listing = Object.values(this.shared).map(async ({ folder, stored, isComplete }) => {
      const names = await this.names(folder);
      stored.set(new Set(names.filter(isComplete)));
    });
    await Promise.all(listing);
  }

  /** The maps are first, because they are useful for the whole area. */
  private missingFiles({ images, maps }: Contents): readonly MissingFile[] {
    const missingMaps = (maps ?? []).flatMap(({ name, bytes }): MissingFile[] => {
      const wanted = readMapName(name);
      if (!wanted) return [];
      const stored = readMapName(this.newestMaps().get(wanted.region) ?? '');
      // One of the same time, or a newer one from another download, is enough.
      if (stored && stored.time >= wanted.time) return [];
      return [{ kind: 'map', name, bytes, digits: wanted.digits, hasOlder: !!stored }];
    });
    const missingImages = images
      .filter(({ name }) => !this.images().has(name))
      .map(({ name, bytes }): MissingFile => ({
        kind: 'photo',
        name,
        bytes,
        digits: name.split('.')[0],
        hasOlder: false,
      }));
    return [...missingMaps, ...missingImages];
  }

  private missingOf(files: readonly MissingFile[]): Download['missing'] {
    const maps = files.filter(({ kind }) => kind === 'map');
    return {
      photos: files.length - maps.length,
      maps: maps.length,
      hasOlderMaps: maps.length > 0 && maps.every(({ hasOlder }) => hasOlder),
      bytes: bytesOf(files),
    };
  }

  /** The reader forgets a pack that is replaced or gone. */
  private setFolder(area: string, folder: Folder | undefined): void {
    const before = this.folders().find((other) => other.area === area)?.current;
    const others = this.folders().filter((other) => other.area !== area);
    this.folders.set(folder ? [...others, folder] : others);
    if (before && before.file !== folder?.current?.file) this.readers.forget(packPath(before.info));
  }

  private async readFolders(): Promise<readonly Folder[]> {
    const root = await this.files.list(ROOT);
    const shared = Object.values(this.shared).map(({ folder }) => folder);
    const areas = root.filter(
      ({ name, isFolder }) => isFolder && !shared.includes(`${ROOT}/${name}`),
    );
    return Promise.all(areas.map(({ name }) => this.readFolder(name)));
  }

  /** Never fails. */
  private async readFolder(area: string): Promise<Folder> {
    let hasUnreadableInfo = false;
    let current: Folder['current'];
    try {
      const names = await this.names(`${ROOT}/${area}`);
      const infos = names.filter((name) => /^info-\d+\.json$/.test(name));
      for (const file of infos.sort((a, b) => timeOf(b) - timeOf(a))) {
        try {
          const info = readInfo(await this.files.readText(`${ROOT}/${area}/${file}`), area);
          current ??= { file, info };
        } catch (error) {
          console.error(error);
          hasUnreadableInfo = true;
        }
      }
    } catch (error) {
      console.error(error);
      hasUnreadableInfo = true;
    }
    return { area, current, hasUnreadableInfo };
  }

  /** The `info` files first, so that a part of a download never counts as one. */
  private async removeFolder(area: string): Promise<void> {
    const folder = `${ROOT}/${area}`;
    await this.removeInfos(folder, await this.names(folder));
    this.setFolder(area, undefined);
    await this.files.remove(folder, true);
  }

  private async removeInfos(folder: string, names: readonly string[]): Promise<void> {
    for (const name of names.filter((name) => name.startsWith('info-'))) {
      await this.files.remove(`${folder}/${name}`);
    }
  }

  /** Removes what no current `info` file names. Never throws. */
  private async cleanUp(): Promise<void> {
    const folders = this.folders();
    // Nobody knows which files an `info` file names that can't be read.
    if (this.isUnsure || folders.some((folder) => folder.hasUnreadableInfo)) return;
    try {
      const shared = Object.values(this.shared);
      const needed = new Set(shared.map(({ folder }) => folder));
      for (const { area, current } of folders) {
        const folder = `${ROOT}/${area}`;
        needed.add(folder);
        if (!current) continue;
        needed.add(`${folder}/${current.file}`).add(packPath(current.info));
        const { images, maps } = current.info.contents;
        for (const { name } of images) needed.add(`${IMAGES}/${name}`);
        for (const { name } of maps ?? []) {
          // The newest one on the phone, which can be older than the one that the pack names. So
          // the old map stays until the new one is complete.
          const newest = this.newestMaps().get(readMapName(name)?.region ?? '');
          if (newest) needed.add(`${MAPS}/${newest}`);
        }
      }
      for (const { name, isFolder } of await this.files.list(ROOT)) {
        const path = `${ROOT}/${name}`;
        if (!needed.has(path)) {
          await this.files.remove(path, isFolder);
          continue;
        }
        // The `info` files are the first ones in this order.
        for (const name of (await this.names(path)).sort()) {
          if (!needed.has(`${path}/${name}`)) await this.files.remove(`${path}/${name}`);
        }
      }
      for (const { folder, stored } of shared) {
        stored.update(
          (names) => new Set([...names].filter((name) => needed.has(`${folder}/${name}`))),
        );
      }
    } catch (error) {
      console.error(error);
    }
  }

  private describe({ area, current }: Folder): Download {
    const info = current?.info;
    const missing = this.missingOf(info ? this.missingFiles(info.contents) : []);
    const canRead =
      info && info.contents.format === PACK_FORMAT && !this.brokenPacks().has(packPath(info));
    return {
      area,
      info,
      state: !canRead
        ? 'unreadable'
        : missing.photos + missing.maps > 0
          ? 'incomplete'
          : 'complete',
      missing,
      mapCount: info?.contents.maps?.length ?? null,
    };
  }
}

/** For the names, which come from open data. All downloads have the same license and attribution. */
export function sourceOf(list: readonly Download[]): Answer | undefined {
  return list.find(({ info }) => info)?.info?.contents;
}

export function bytesOf(files: readonly { readonly bytes: number }[]): number {
  return files.reduce((sum, { bytes }) => sum + bytes, 0);
}

/** All times of downloads have the same format in UTC, so they can be compared as text. */
function compareTexts(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

/** Only the package is missing, so the pack may be fine. */
function isNotLoaded(error: unknown): boolean {
  return error instanceof PackProblem && error.kind === 'not loaded';
}

/** A folder without any `info` file is none. */
function isDownload({ current, hasUnreadableInfo }: Folder): boolean {
  return current !== undefined || hasUnreadableInfo;
}

/** Also the key of a pack, because a file never gets another content. */
function packPath({ contents, pack }: DownloadInfo): string {
  return `${ROOT}/${contents.area}/${pack}`;
}

/** The number in the name of an `info` file or a pack, or 0. */
function timeOf(name: string): number {
  return Number(/^(?:info|pack)-(\d+)\.json/.exec(name)?.[1] ?? 0);
}

function readInfo(text: string, area: string): DownloadInfo {
  const info = JSON.parse(text) as Partial<DownloadInfo> | null;
  const contents: Partial<Contents> | undefined = info?.contents;
  const isComplete =
    info?.version === INFO_VERSION &&
    typeof info.downloaded_at === 'string' &&
    typeof info.pack === 'string' &&
    typeof info.pack_bytes === 'number' &&
    contents?.area === area &&
    [contents.ids, contents.photos, contents.images].every(Array.isArray);
  if (!isComplete) throw new Error(`${area}: an info file with the version ${info?.version}`);
  return info as DownloadInfo;
}

function deferred(): { readonly promise: Promise<void>; readonly resolve: () => void } {
  let resolve: () => void = () => undefined;
  const promise = new Promise<void>((done) => (resolve = done));
  return { promise, resolve };
}

async function saving<Result>(work: Promise<Result>): Promise<Result> {
  try {
    return await work;
  } catch (error) {
    console.error(error);
    throw new Failure(TEXTS.notSaved);
  }
}

async function sha256(blob: Blob): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', await blob.arrayBuffer());
  return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

function problemText(error: unknown): string {
  if (error instanceof Failure) return error.message;
  if (isNoAnswer(error)) return TEXTS.noAnswer;
  if (error instanceof HttpErrorResponse) {
    switch (error.status) {
      case 404:
        return TEXTS.gone;
      case 422:
        return TEXTS.tooLarge;
      default:
        return TEXTS.serverProblem;
    }
  }
  console.error(error);
  if (!(error instanceof PackProblem)) return TEXTS.notLoaded;
  switch (error.kind) {
    case 'other format':
      return TEXTS.otherFormat;
    case 'damaged':
      return TEXTS.damaged;
    case 'not loaded':
      return TEXTS.notLoaded;
  }
}
