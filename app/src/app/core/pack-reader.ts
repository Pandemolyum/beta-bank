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

type Read = (pack: string, images: string) => PackReaderApi;

/** Loads the package from this address and gives `PackReader.read`. Tests provide a fake one. */
export const PACK_READER_LOADER = new InjectionToken<(url: URL) => Promise<Read>>(
  'PACK_READER_LOADER',
  {
    providedIn: 'root',
    // A dynamic import, so that the start of the app does not load it.
    factory: () => async (url: URL) => {
      const { default: init, PackReader } = await import('../../wasm/beta-pack/beta_pack');
      await init({ module_or_path: url });
      return (pack, images) => PackReader.read(pack, images);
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
 * Owns the `beta-pack` WASM package, the only pack in memory, and all calls of `free()`. No other
 * file may import this package from `src/wasm`.
 */
@Service()
export class PackReaders {
  private readonly loader = inject(PACK_READER_LOADER);
  private readonly document = inject(DOCUMENT);

  private loadedRead: Promise<Read> | undefined;
  private current: { readonly key: string; readonly reader: PackReaderApi } | undefined;
  /** Packs are opened one after the other, so that only one is in memory. */
  private last: Promise<unknown> = Promise.resolve();

  /** What is inside a new pack. Keeps nothing in memory. Fails with a `PackProblem`. */
  async contents(pack: string): Promise<Contents> {
    const read = await this.load();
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
        const [read, pack] = await Promise.all([this.load(), load()]);
        this.close();
        this.current = { key, reader: open(read, pack, images) };
      }
      return ask(this.current.reader, asked);
    });
    this.last = answer.catch(() => undefined);
    return answer;
  }

  /** The pack with this key has been deleted or replaced. */
  forget(key: string): void {
    const drop = () => {
      if (this.current?.key === key) this.close();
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

  private async load(): Promise<Read> {
    this.loadedRead ??= this.loader(new URL('wasm/beta_pack_bg.wasm', this.document.baseURI));
    try {
      return await this.loadedRead;
    } catch (error) {
      // The next one tries again.
      this.loadedRead = undefined;
      throw new PackProblem('not loaded', error);
    }
  }
}

function open(read: Read, pack: string, images: string): PackReaderApi {
  return call(() => read(pack, images));
}

function ask(reader: PackReaderApi, { kind, id }: Asked): string | undefined {
  return call(() => reader[kind](id));
}

/** Never throws: a reader that has crashed can't be freed, and must not block the other packs. */
function free(reader: PackReaderApi): void {
  try {
    reader.free();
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
