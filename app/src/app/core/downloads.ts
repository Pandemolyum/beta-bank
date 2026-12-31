import { HttpErrorResponse } from '@angular/common/http';
import { Service, Signal, computed, inject, signal } from '@angular/core';
import { Observable, TimeoutError, firstValueFrom, takeUntil } from 'rxjs';
import { Credit, License } from './api-types';
import { DeviceFiles } from './device-files';
import { Asked, PackProblem, PackReaders } from './pack-reader';
import { Server } from './server';

/** What is inside a pack, as `beta-pack` says it. */
export interface Contents {
  readonly format: number;
  readonly license: License;
  readonly attribution: readonly Credit[];
  /** The current ID, also if the app asked with an old one. */
  readonly area: string;
  readonly name: string | null;
  readonly climb_count: number;
  /** Of all areas and climbs inside, also old ones. In lower case. */
  readonly ids: readonly string[];
  readonly photos: readonly string[];
  readonly images: readonly { readonly name: string; readonly bytes: number }[];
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
  readonly missing: { readonly count: number; readonly bytes: number };
}

/** What an activity or a problem is about. */
interface About {
  /** The ID that the app asked for. */
  readonly area: string;
  /** The ID that the download has now, if the server has another one for this area. */
  readonly newArea?: string;
}

export type Activity = About &
  (
    | { readonly step: 'checking' }
    /** `isUpdate` if there is an older download of this area. */
    | {
        readonly step: 'asking';
        readonly isUpdate: boolean;
        readonly count: number;
        readonly bytes: number;
      }
    /** `doneBytes` of `bytes` are loaded. */
    | {
        readonly step: 'loading';
        readonly doneBytes: number;
        readonly bytes: number;
      }
  );

export type Problem = About & { readonly text: string };

/** Also if the page or the download has the other one of the two IDs. */
export function isAbout(item: About | null, area: string): boolean {
  return item !== null && (item.area === area || item.newArea === area);
}

export interface Found {
  readonly body: unknown;
  readonly downloadedAt: string;
}

/** The format of a pack that this version of the app reads: `FORMAT` of `beta-pack`. */
export const PACK_FORMAT = 1;

const INFO_VERSION = 1;

/** The pages wait for the list of downloads, but not longer. */
const LIST_TIMEOUT_MS = 3000;

const ROOT = 'downloads';
const IMAGES = `${ROOT}/images`;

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

/** A folder in `downloads/`, apart from that of the images. */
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
  /** The packs that the reader could not read, by their path. */
  private readonly brokenPacks = signal<ReadonlySet<string>>(new Set());

  /** The newest first. Those that can't be read are last. */
  readonly list: Signal<readonly Download[]> = computed(() => {
    const downloads = this.folders().map((folder) => this.describe(folder));
    const time = ({ state, info }: Download) =>
      state === 'unreadable' ? '' : (info?.downloaded_at ?? '');
    // All times have the same format in UTC, so they can be compared as text.
    return downloads.sort((a, b) => (time(a) < time(b) ? 1 : time(a) > time(b) ? -1 : 0));
  });

  /** Of all packs and images on the phone. An image that several downloads share counts once. */
  readonly totalBytes = computed(() => {
    const infos = this.folders().flatMap(({ current }) => (current ? [current.info] : []));
    const images = new Map(
      infos.flatMap(({ contents }) => contents.images.map(({ name, bytes }) => [name, bytes])),
    );
    const stored = [...images].filter(([name]) => this.images().has(name));
    return (
      infos.reduce((sum, info) => sum + info.pack_bytes, 0) +
      stored.reduce((sum, [, bytes]) => sum + bytes, 0)
    );
  });

  private readonly currentActivity = signal<Activity | null>(null);
  readonly activity = this.currentActivity.asReadonly();
  private readonly currentProblem = signal<Problem | null>(null);
  readonly problem = this.currentProblem.asReadonly();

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
    if (this.isAvailable) {
      try {
        this.imagesAddress = await this.files.address(IMAGES);
        const listing = this.listImages().catch((error: unknown) => {
          console.error(error);
          this.isUnsure = true;
        });
        const [root] = await Promise.all([this.files.list(ROOT), listing]);
        const areas = root.filter(({ name, isFolder }) => isFolder && `${ROOT}/${name}` !== IMAGES);
        const folders = await Promise.all(areas.map(({ name }) => this.readFolder(name)));
        this.folders.set(folders.filter(isDownload));
        this.currentListState.set('read');
      } catch (error) {
        console.error(error);
        this.isUnsure = true;
        this.currentListState.set('failed');
      }
      this.known.resolve();
      await this.cleanUp();
    }
    this.loaded.resolve();
  }

  /** "Download", "Update" and "Continue". Does nothing while another download runs. */
  async start(area: string): Promise<void> {
    if (!this.isAvailable || this.activity()) return;
    this.currentProblem.set(null);
    this.currentActivity.set({ step: 'checking', area });
    const controller = new AbortController();
    const cancelled = controller.signal;
    this.abort = () => controller.abort();
    const { promise: confirmed, resolve } = deferred();
    this.agree = resolve;
    try {
      await Promise.race([this.last, failOn(cancelled)]);
    } catch {
      // Nothing has started, and the work before may still clean up.
      this.currentActivity.set(null);
      return;
    }
    let problem: string | undefined;
    try {
      await this.run(area, confirmed, cancelled);
    } catch (error) {
      if (!cancelled.aborted) problem = problemText(error);
    }
    await this.cleanUp();
    const newArea = this.activity()?.newArea;
    if (problem) this.currentProblem.set({ area, newArea, text: problem });
    this.currentActivity.set(null);
  }

  /** The climber agrees to load the images. */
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
    const timeout = new Promise<void>((resolve) => setTimeout(resolve, LIST_TIMEOUT_MS));
    return Promise.race([this.known.promise, timeout]).then(() =>
      this.listState() !== 'reading' ? this.find(asked) : undefined,
    );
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
      const isCurrent = this.folders().some(({ current }) => current?.info === info);
      // It was updated or deleted in the meantime, so the file is gone.
      if (!isCurrent) return this.find(asked);
      console.error(error);
      // The pack may be fine if only the reader did not load.
      if (!(error instanceof PackProblem && error.kind === 'not loaded')) {
        this.brokenPacks.update((paths) => new Set([...paths, path]));
      }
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

  // ---------- Downloading ----------

  private async run(area: string, confirmed: Promise<void>, cancelled: AbortSignal): Promise<void> {
    const pack = await until(this.server.pack(area), cancelled);
    const downloadedAt = new Date();
    const contents = await this.readers.contents(pack);
    // It can have changed since the start of the app.
    await saving(this.listImages());
    cancelled.throwIfAborted();

    const missing = contents.images.filter(({ name }) => !this.images().has(name));
    const bytes = missing.reduce((sum, image) => sum + image.bytes, 0);
    if (missing.length) {
      const older = [contents.area, area.toLowerCase()];
      const isUpdate = this.folders().some((folder) => older.includes(folder.area));
      const count = missing.length;
      this.currentActivity.set({ step: 'asking', area, isUpdate, count, bytes });
      await Promise.race([confirmed, failOn(cancelled)]);
      this.currentActivity.set({ step: 'loading', area, doneBytes: 0, bytes });
    }
    await this.store(area, pack, contents, downloadedAt, cancelled);

    // The download has this ID now, so the pages must find the progress under it too.
    const newArea = contents.area === area.toLowerCase() ? undefined : contents.area;
    let done = 0;
    for (const image of missing) {
      cancelled.throwIfAborted();
      const progress = (loaded: number) => {
        const doneBytes = done + Math.min(loaded, image.bytes);
        this.currentActivity.set({ step: 'loading', area, newArea, doneBytes, bytes });
      };
      progress(0);
      const blob = await this.loadImage(image, progress, cancelled);
      if (!blob) continue;
      await saving(this.files.writeBlob(`${IMAGES}/${image.name}`, blob));
      this.images.update((names) => new Set([...names, image.name]));
      done += image.bytes;
      progress(0);
    }
  }

  /** `undefined` if this image fails for its own reason. The others can still be loaded. */
  private async loadImage(
    { name, bytes }: { readonly name: string; readonly bytes: number },
    progress: (bytes: number) => void,
    cancelled: AbortSignal,
  ): Promise<Blob | undefined> {
    try {
      const blob = await until(this.server.image(name, progress), cancelled);
      if (blob.size !== bytes) throw new Error(`${blob.size} bytes in place of ${bytes}`);
      if ((await sha256(blob)) !== name.split('.')[0]) throw new Error('another SHA-256 value');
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
    const older = (await saving(this.files.list(folder))).map(({ name }) => name);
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
    if (before?.current) this.readers.forget(packPath(before.current.info));
    try {
      // Also those that can't be read: the new one replaces them.
      for (const name of older.filter((name) => name.startsWith('info-'))) {
        await this.files.remove(`${folder}/${name}`);
      }
      this.setFolder(area, { area, current, hasUnreadableInfo: false });
      const old = asked.toLowerCase();
      if (old !== area && this.folders().some((folder) => folder.area === old)) {
        await this.removeFolder(old);
      }
    } catch (error) {
      console.error(error);
    }
  }

  // ---------- Files ----------

  private async listImages(): Promise<void> {
    const images = await this.files.list(IMAGES);
    const names = images.map(({ name }) => name).filter((name) => !name.endsWith('.part'));
    this.images.set(new Set(names));
  }

  private setFolder(area: string, folder: Folder | undefined): void {
    const others = this.folders().filter((other) => other.area !== area);
    this.folders.set(folder ? [...others, folder] : others);
  }

  /** Never fails. */
  private async readFolder(area: string): Promise<Folder> {
    let hasUnreadableInfo = false;
    let current: Folder['current'];
    try {
      const names = (await this.files.list(`${ROOT}/${area}`)).map(({ name }) => name);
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
    const names = (await this.files.list(folder)).map(({ name }) => name);
    for (const name of names.filter((name) => name.startsWith('info-'))) {
      await this.files.remove(`${folder}/${name}`);
    }
    const before = this.folders().find((folder) => folder.area === area);
    this.setFolder(area, undefined);
    if (before?.current) this.readers.forget(packPath(before.current.info));
    await this.files.remove(folder);
  }

  /** Removes what no current `info` file names. Never throws. */
  private async cleanUp(): Promise<void> {
    const folders = this.folders();
    // Nobody knows which files an `info` file names that can't be read.
    if (this.isUnsure || folders.some((folder) => folder.hasUnreadableInfo)) return;
    try {
      const infos = new Map(folders.map(({ area, current }) => [area, current]));
      for (const { name, isFolder } of await this.files.list(ROOT)) {
        const path = `${ROOT}/${name}`;
        if (path === IMAGES) continue;
        const current = infos.get(name);
        if (!isFolder || !current) {
          await this.files.remove(path);
          continue;
        }
        // The `info` files are the first ones in this order.
        const names = (await this.files.list(path)).map(({ name }) => name).sort();
        for (const name of names) {
          if (name !== current.file && name !== current.info.pack) {
            await this.files.remove(`${path}/${name}`);
          }
        }
      }
      const needed = new Set(
        [...infos.values()].flatMap(
          (current) => current?.info.contents.images.map(({ name }) => name) ?? [],
        ),
      );
      for (const { name } of await this.files.list(IMAGES)) {
        if (!needed.has(name)) await this.files.remove(`${IMAGES}/${name}`);
      }
      this.images.update((names) => new Set([...names].filter((name) => needed.has(name))));
    } catch (error) {
      console.error(error);
    }
  }

  private describe({ area, current }: Folder): Download {
    const info = current?.info;
    const missing = info?.contents.images.filter(({ name }) => !this.images().has(name)) ?? [];
    const canRead =
      info && info.contents.format === PACK_FORMAT && !this.brokenPacks().has(packPath(info));
    return {
      area,
      info,
      state: !canRead ? 'unreadable' : missing.length ? 'incomplete' : 'complete',
      missing: {
        count: missing.length,
        bytes: missing.reduce((sum, { bytes }) => sum + bytes, 0),
      },
    };
  }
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

/** The value, unless the climber cancels before. */
function until<T>(source: Observable<T>, cancelled: AbortSignal): Promise<T> {
  cancelled.throwIfAborted();
  // `fromEvent` would add more code to the start of the app than this.
  const cancelling = new Observable<void>((observer) => {
    cancelled.addEventListener('abort', () => observer.next(), { once: true });
  });
  return firstValueFrom(source.pipe(takeUntil(cancelling)));
}

/** Fails as soon as the climber cancels. */
function failOn(cancelled: AbortSignal): Promise<never> {
  return new Promise((_, reject) => {
    const fail = () => reject(cancelled.reason);
    if (cancelled.aborted) fail();
    else cancelled.addEventListener('abort', fail, { once: true });
  });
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

function isNoAnswer(error: unknown): boolean {
  return (
    error instanceof TimeoutError || (error instanceof HttpErrorResponse && error.status === 0)
  );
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
