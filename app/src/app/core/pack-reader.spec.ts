import { TestBed } from '@angular/core/testing';
import { FakePackSearches, fakeContents, fakePackPackage, fakePackReader } from '../testing';
import { Asked, PACK_READER_LOADER, PackProblem, PackReaderApi, PackReaders } from './pack-reader';

const AREA: Asked = { kind: 'area', id: 'a1' };

const pack = (name: string) =>
  JSON.stringify({ contents: fakeContents({ name }), answers: { 'area a1': { name } } });

/** `change` replaces functions of the reader. */
function create(change: Partial<PackReaderApi> = {}) {
  const free = vi.fn<() => undefined>();
  const searches = new FakePackSearches();
  const loader = vi.fn(async (url: URL) => {
    void url;
    const read = (text: string, images: string) => {
      const reader = { ...fakePackReader(text, images, free), ...change };
      return reader;
    };
    return fakePackPackage(read, searches);
  });
  TestBed.configureTestingModule({
    providers: [{ provide: PACK_READER_LOADER, useValue: loader }],
  });
  return { readers: TestBed.inject(PackReaders), loader, free, searches };
}

const kindOf = (work: Promise<unknown>) =>
  work.then(
    () => 'no error',
    (error: unknown) => (error instanceof PackProblem ? error.kind : 'another error'),
  );

describe('PackReaders', () => {
  it('loads the package only when it is needed, and once', async () => {
    const { readers, loader } = create();
    expect(loader).not.toHaveBeenCalled();
    await readers.contents(pack('One'));
    await readers.answer('1', AREA, '', async () => pack('One'));
    expect(loader).toHaveBeenCalledOnce();
    expect(loader.mock.calls[0][0].href).toBe(
      new URL('wasm/beta_pack_bg.wasm', document.baseURI).href,
    );
  });

  it('says what is in a pack, and keeps nothing in memory', async () => {
    const { readers, free } = create();
    expect((await readers.contents(pack('One'))).name).toBe('One');
    expect(free).toHaveBeenCalledOnce();
  });

  it('answers at once if the pack is in memory', async () => {
    const { readers, free } = create();
    const load = vi.fn(async () => pack('One'));
    expect(await readers.answer('1', AREA, '', load)).toBe('{"name":"One"}');
    expect(readers.answer('1', AREA, '', load)).toBe('{"name":"One"}');
    expect(readers.answer('1', { kind: 'route', id: 'x' }, '', load)).toBeUndefined();
    expect(load).toHaveBeenCalledOnce();
    expect(free).not.toHaveBeenCalled();
  });

  it('keeps only the last pack', async () => {
    const { readers, free } = create();
    const load = vi.fn(async (name: string) => pack(name));
    const answers = ['One', 'One', 'Two', 'One'].map((name) =>
      readers.answer(name, AREA, '', () => load(name)),
    );
    // Each answer is from its own pack, also if they are asked at the same time.
    expect(await Promise.all(answers)).toEqual(
      ['One', 'One', 'Two', 'One'].map((name) => `{"name":"${name}"}`),
    );
    expect(load.mock.calls.flat()).toEqual(['One', 'Two', 'One']);
    expect(free).toHaveBeenCalledTimes(2);
  });

  it('forgets a pack, also one that is on its way into memory', async () => {
    const { readers, free } = create();
    const load = vi.fn(async () => pack('One'));
    const answer = readers.answer('1', AREA, '', load);
    readers.forget('1');
    await answer;
    await new Promise((resolve) => setTimeout(resolve));
    await readers.answer('1', AREA, '', load);
    expect(load).toHaveBeenCalledTimes(2);
    readers.forget('other');
    expect(free).toHaveBeenCalledTimes(1);
    readers.forget('1');
    expect(free).toHaveBeenCalledTimes(2);
  });

  it('says why a pack can not be read', async () => {
    const { readers, free } = create();
    const other = JSON.stringify({ contents: { ...fakeContents(), format: 2 } });
    expect(await kindOf(readers.contents(other))).toBe('other format');
    expect(await kindOf(readers.contents('<html>'))).toBe('damaged');
    const answer = readers.answer('1', AREA, '', async () => '<html>');
    expect(await kindOf(Promise.resolve(answer))).toBe('damaged');
    expect(free).not.toHaveBeenCalled();
    // The next pack is not affected.
    expect(await readers.answer('2', AREA, '', async () => pack('Two'))).toBe('{"name":"Two"}');
  });

  it('frees a pack without contents, and one that crashes', async () => {
    const { readers, free } = create({
      contents: () => undefined,
      area: () => {
        throw new WebAssembly.RuntimeError('unreachable');
      },
    });
    expect(await kindOf(readers.contents(pack('One')))).toBe('damaged');
    expect(free).toHaveBeenCalledOnce();
    const load = async () => pack('One');
    expect(await kindOf(Promise.resolve(readers.answer('1', AREA, '', load)))).toBe('damaged');
    expect(() => readers.answer('1', AREA, '', load)).toThrow(PackProblem);
  });

  it('opens other packs after one has crashed, although that one can not be freed', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const crash = () => {
      throw new WebAssembly.RuntimeError('unreachable');
    };
    TestBed.configureTestingModule({
      providers: [
        {
          provide: PACK_READER_LOADER,
          useValue: async () =>
            fakePackPackage((text, images) => ({
              ...fakePackReader(text, images),
              // As wasm-bindgen: the crash never gives the object back.
              ...(text.includes('Broken') ? { area: crash, contents: crash, free: crash } : {}),
            })),
        },
      ],
    });
    const readers = TestBed.inject(PackReaders);
    const answer = (name: string) =>
      Promise.resolve(readers.answer(name, AREA, '', async () => pack(name)));
    expect(await kindOf(readers.contents(pack('Broken')))).toBe('damaged');
    expect(await kindOf(answer('Broken'))).toBe('damaged');
    expect(await answer('Two')).toBe('{"name":"Two"}');
    // The same for a pack that is updated or deleted.
    expect(await kindOf(answer('Broken'))).toBe('damaged');
    expect(() => readers.forget('Broken')).not.toThrow();
    expect(await answer('Two')).toBe('{"name":"Two"}');
    vi.restoreAllMocks();
  });

  describe('search', () => {
    /** The names of the packs are their keys. */
    const stored = (...names: string[]) => {
      const load = vi.fn(async (name: string) => pack(name));
      return { load, packs: names.map((key) => ({ key, load: () => load(key) })) };
    };

    it('makes the index once, with one open pack at a time', async () => {
      const { readers, free, searches } = create();
      const { load, packs } = stored('One', 'Two', 'Three');
      let open = 0;
      searches.add.mockImplementation(() => {
        open += 1;
        // All packs before this one are free again.
        expect(open - free.mock.calls.length).toBe(1);
      });
      searches.text = 'found';
      const first = readers.search(packs, 'q=x');
      expect(first).toBeInstanceOf(Promise);
      expect(await first).toEqual({ text: 'found', skipped: new Map() });
      expect(load.mock.calls.flat()).toEqual(['One', 'Two', 'Three']);
      expect(free).toHaveBeenCalledTimes(3);
      // At once, and without opening a pack again.
      expect(readers.search(packs, 'q=y')).toEqual({ text: 'found', skipped: new Map() });
      expect(searches.answer.mock.calls.flat()).toEqual(['q=x', 'q=y']);
      expect(searches.create).toHaveBeenCalledOnce();
      expect(load).toHaveBeenCalledTimes(3);
    });

    it('reads the first pack while the package loads', async () => {
      const { readers, loader } = create();
      loader.mockReturnValueOnce(new Promise(() => undefined));
      const { load, packs } = stored('One', 'Two');
      void readers.search(packs, 'q=x');
      await vi.waitFor(() => expect(loader).toHaveBeenCalledOnce());
      expect(load.mock.calls.flat()).toEqual(['One']);
    });

    it('makes the index once for several questions at the same time', async () => {
      const { readers, searches } = create();
      const { packs } = stored('One', 'Two');
      await Promise.all(['q=a', 'q=b', 'q=c'].map((text) => readers.search(packs, text)));
      expect(searches.create).toHaveBeenCalledOnce();
      expect(searches.answer.mock.calls.flat()).toEqual(['q=a', 'q=b', 'q=c']);
    });

    it('uses the open pack of a page, and leaves it open', async () => {
      const { readers, free, searches } = create();
      const { load, packs } = stored('One', 'Two');
      await readers.answer('Two', AREA, '', async () => pack('Two'));
      await readers.search(packs, 'q=x');
      expect(load.mock.calls.flat()).toEqual(['One']);
      expect(searches.add).toHaveBeenCalledTimes(2);
      expect(free).toHaveBeenCalledOnce();
      expect(readers.answer('Two', AREA, '', load.bind(null, 'Two'))).toBe('{"name":"Two"}');
      // One that is not searched stays open too.
      await readers.search(stored('One').packs, 'q=x');
      expect(readers.answer('Two', AREA, '', load.bind(null, 'Two'))).toBe('{"name":"Two"}');
    });

    it('makes a new index for other packs, and frees the old one', async () => {
      const { readers, searches } = create();
      await readers.search(stored('One').packs, 'q=x');
      await readers.search(stored('One', 'Two').packs, 'q=x');
      expect(searches.create).toHaveBeenCalledTimes(2);
      expect(searches.free).toHaveBeenCalledOnce();
      // Another one is not in the index.
      readers.forget('Three');
      expect(searches.free).toHaveBeenCalledOnce();
      readers.forget('Two');
      expect(searches.free).toHaveBeenCalledTimes(2);
      await readers.search(stored('One', 'Two').packs, 'q=x');
      expect(searches.create).toHaveBeenCalledTimes(3);
    });

    it('skips a pack that can not be read, and does not try it again', async () => {
      const { readers, searches } = create();
      const { load, packs } = stored('One', 'Two', 'Three');
      load.mockImplementation(async (name) => {
        if (name === 'Three') throw new Error('404');
        return name === 'One' ? '<html>' : pack(name);
      });
      const { skipped } = await readers.search(packs, 'q=x');
      expect([...skipped.keys()]).toEqual(['One', 'Three']);
      expect(skipped.get('One')).toMatchObject({ kind: 'damaged' });
      expect(readers.search(packs, 'q=y')).toMatchObject({ skipped });
      expect(load).toHaveBeenCalledTimes(3);
      expect(searches.add).toHaveBeenCalledOnce();
    });

    it('starts again without a pack that crashes the index', async () => {
      const { readers, searches } = create();
      const { packs } = stored('One', 'Two', 'Three');
      searches.add
        .mockImplementationOnce(() => undefined)
        .mockImplementationOnce(() => {
          throw new WebAssembly.RuntimeError('unreachable');
        });
      const { skipped } = await readers.search(packs, 'q=x');
      expect([...skipped.keys()]).toEqual(['Two']);
      expect(searches.create).toHaveBeenCalledTimes(2);
      expect(searches.free).toHaveBeenCalledOnce();
      // One and Two, and then One and Three.
      expect(searches.add).toHaveBeenCalledTimes(4);
    });

    it('makes a new index after a crash while it searches', async () => {
      const { readers, searches } = create();
      const { packs } = stored('One');
      await readers.search(packs, 'q=x');
      searches.answer.mockImplementationOnce(() => {
        throw new WebAssembly.RuntimeError('unreachable');
      });
      expect(() => readers.search(packs, 'q=x')).toThrow(PackProblem);
      await readers.search(packs, 'q=x');
      expect(searches.create).toHaveBeenCalledTimes(2);
    });

    it('fails if the question can not be read, or the package does not load', async () => {
      const { readers, loader, searches } = create();
      const { packs } = stored('One');
      loader.mockRejectedValueOnce(new Error('no memory'));
      expect(await kindOf(Promise.resolve(readers.search(packs, 'q=x')))).toBe('not loaded');
      searches.text = undefined;
      expect(await kindOf(Promise.resolve(readers.search(packs, 'in=x')))).toBe('another error');
      // The index is fine.
      searches.text = 'found';
      expect(readers.search(packs, 'q=x')).toMatchObject({ text: 'found' });
    });
  });

  it('passes on that the text can not be loaded', async () => {
    const { readers } = create();
    const answer = readers.answer('1', AREA, '', () => Promise.reject(new Error('404')));
    await expect(answer).rejects.toThrow('404');
  });

  it('tries to load the package again after an error', async () => {
    const { readers, loader } = create();
    loader.mockRejectedValueOnce(new Error('no memory'));
    expect(await kindOf(readers.contents(pack('One')))).toBe('not loaded');
    expect((await readers.contents(pack('One'))).name).toBe('One');
  });
});
