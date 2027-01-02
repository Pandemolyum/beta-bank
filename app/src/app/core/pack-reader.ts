import { DOCUMENT, InjectionToken, Service, inject } from '@angular/core';
import type { Contents } from './downloads';

/** What a page asks for: an area, a climb, or a photo by the name of its file. */
export interface Asked {
  readonly kind: 'area' | 'route' | 'photo';
  readonly id: string;
}

/** What the app uses of `PackReader`. */
export interface PackReaderApi {
  area(id: string): string | undefined;
  route(id: string): string | undefined;
  photo(file: string): string | undefined;
  contents(): string | undefined;
  free(): void;
}

/** What the app uses of `PackSearch`. */
export interface PackSearchApi {
  add(pack: PackReaderApi): void;
  answer(question: string): string | undefined;
  free(): void;
}

/** The result of `PACK_READER_LOADER`. Only its factory knows the classes of the package. */
export interface PackPackage {
  read(pack: string, images: string): PackReaderApi;
  createSearch(): PackSearchApi;
}

/** A pack on the phone. `load` gives its text. */
export interface StoredPack {
  readonly key: string;
  readonly load: () => Promise<string>;
}

export interface SearchText {
  readonly text: string;
  /** The keys of the packs that are not in the index, with the reason. */
  readonly skipped: ReadonlyMap<string, unknown>;
}

/** The index of the search. */
interface Index {
  /** Of all packs that it was asked for, also of those that were skipped. */
  readonly keys: readonly string[];
  readonly search: PackSearchApi;
  readonly skipped: ReadonlyMap<string, unknown>;
}

/** Loads the package from this address. Tests provide a fake one. */
export const PACK_READER_LOADER = new InjectionToken<(url: URL) => Promise<PackPackage>>(
  'PACK_READER_LOADER',
  {
    providedIn: 'root',
    // A dynamic import, so that the start of the app does not load it.
    factory: () => async (url: URL) => {
      const {
        default: init,
        PackReader,
        PackSearch,
      } = await import('../../wasm/beta-pack/beta_pack');
      await init({ module_or_path: url });
      return {
        read: (pack, images) => PackReader.read(pack, images),
        createSearch: () => new PackSearch(),
      };
    },
  },
);

/** Why there is no answer from a pack. */
export class PackProblem extends Error {
  constructor(
    readonly kind: 'other format' | 'damaged' | 'not loaded',
    cause?: unknown,
  ) {
    super(`pack: ${kind}`, { cause });
  }
}

/**
 * Owns the `beta-pack` WASM package, the pack that the pages use, the index of the search, and all
 * calls of `free()`. No other file may import this package from `src/wasm`.
 *
 * Only the pack of the last page stays in memory. While the index is made, one more is open.
 */
@Service()
export class PackReaders {
  private readonly loader = inject(PACK_READER_LOADER);
  private readonly document = inject(DOCUMENT);

  private loadedPackage: Promise<PackPackage> | undefined;
  private current: { readonly key: string; readonly reader: PackReaderApi } | undefined;
  private index: Index | undefined;
  /** Packs are opened one after the other, so that at most two are in memory. */
  private last: Promise<unknown> = Promise.resolve();

  /** What is inside a new pack. Keeps nothing in memory. Fails with a `PackProblem`. */
  async contents(pack: string): Promise<Contents> {
    const { read } = await this.load();
    const reader = open(read, pack, '');
    try {
      const contents = call(() => reader.contents());
      if (contents === undefined) throw new PackProblem('damaged');
      return JSON.parse(contents);
    } finally {
      free(reader);
    }
  }

  /**
   * The answer from the pack with this key. `load` gives its text, and is called only if the pack
   * is not in memory. If it is, the answer is not a promise. Fails with a `PackProblem`, or with
   * the error of `load`.
   */
  answer(
    key: string,
    asked: Asked,
    images: string,
    load: () => Promise<string>,
  ): string | undefined | Promise<string | undefined> {
    if (this.current?.key === key) return ask(this.current.reader, asked);
    const answer = this.last.then(async () => {
      if (this.current?.key !== key) {
        const [{ read }, pack] = await Promise.all([this.load(), load()]);
        this.close();
        this.current = { key, reader: open(read, pack, images) };
      }
      return ask(this.current.reader, asked);
    });
    this.last = answer.catch(() => undefined);
    return answer;
  }

  /**
   * What fits the question in these packs. The newest one is first. `question` is the part of an
   * address after `?`. Not a promise if the index of these packs is in memory. Fails with
   * `PackProblem('not loaded')` if the package does not load.
   */
  search(packs: readonly StoredPack[], question: string): SearchText | Promise<SearchText> {
    const index = this.indexOf(packs);
    if (index) return this.find(index, question);
    const answer = this.last.then(async () =>
      this.find(this.indexOf(packs) ?? (await this.makeIndex(packs)), question),
    );
    this.last = answer.catch(() => undefined);
    return answer;
  }

  private indexOf(packs: readonly StoredPack[]): Index | undefined {
    const keys = this.index?.keys;
    const isSame =
      keys?.length === packs.length && packs.every(({ key }, place) => key === keys[place]);
    return isSame ? this.index : undefined;
  }

  private find({ search, skipped }: Index, question: string): SearchText {
    try {
      const text = call(() => search.answer(question));
      if (text === undefined) throw new Error(`a question that can't be read: ${question}`);
      return { text, skipped };
    } catch (error) {
      // After a crash, it can't be used any more. The next search makes a new one.
      if (error instanceof PackProblem) this.dropIndex();
      throw error;
    }
  }

  /** Each pack is open only until it is in the index, unless a page has opened it. */
  private async makeIndex(
    packs: readonly StoredPack[],
    skipped = new Map<string, unknown>(),
  ): Promise<Index> {
    // The first one is read while the package loads. If that fails, the loop says it.
    const first = packs.find(({ key }) => !skipped.has(key) && key !== this.current?.key);
    const firstText = first?.load();
    firstText?.catch(() => undefined);
    const { read, createSearch } = await this.load();
    this.dropIndex();
    const search = call(createSearch);
    for (const pack of packs) {
      const { key } = pack;
      if (skipped.has(key)) continue;
      const current = this.current?.key === key ? this.current.reader : undefined;
      let reader: PackReaderApi;
      try {
        const text = pack === first ? firstText : undefined;
        reader = current ?? open(read, await (text ?? pack.load()), '');
      } catch (error) {
        skipped.set(key, error);
        continue;
      }
      try {
        call(() => search.add(reader));
      } catch (error) {
        // The index crashed with it.
        skipped.set(key, error);
        free(search);
        return this.makeIndex(packs, skipped);
      } finally {
        if (!current) free(reader);
      }
    }
    return (this.index = { keys: packs.map(({ key }) => key), search, skipped });
  }

  private dropIndex(): void {
    const search = this.index?.search;
    this.index = undefined;
    if (search) free(search);
  }

  /** The pack with this key has been deleted or replaced. */
  forget(key: string): void {
    const drop = () => {
      if (this.current?.key === key) this.close();
      if (this.index?.keys.includes(key)) this.dropIndex();
    };
    drop();
    // It can be on its way into memory.
    this.last = this.last.then(drop);
  }

  private close(): void {
    const reader = this.current?.reader;
    this.current = undefined;
    if (reader) free(reader);
  }

  private async load(): Promise<PackPackage> {
    this.loadedPackage ??= this.loader(new URL('wasm/beta_pack_bg.wasm', this.document.baseURI));
    try {
      return await this.loadedPackage;
    } catch (error) {
      // The next one tries again.
      this.loadedPackage = undefined;
      throw new PackProblem('not loaded', error);
    }
  }
}

function open(read: PackPackage['read'], pack: string, images: string): PackReaderApi {
  return call(() => read(pack, images));
}

function ask(reader: PackReaderApi, { kind, id }: Asked): string | undefined {
  return call(() => reader[kind](id));
}

/** Never throws: what has crashed can't be freed, and must not block the other packs. */
function free(object: PackReaderApi | PackSearchApi): void {
  try {
    object.free();
  } catch (error) {
    console.error(error);
  }
}

/** Every error of the package becomes a `PackProblem`. */
function call<Result>(call: () => Result): Result {
  try {
    return call();
  } catch (error) {
    const isOther = error instanceof Error && error.message.startsWith('other format');
    throw new PackProblem(isOther ? 'other format' : 'damaged', error);
  }
}
