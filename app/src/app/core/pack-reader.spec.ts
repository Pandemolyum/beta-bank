import { TestBed } from '@angular/core/testing';
import { fakeContents, fakePackReader } from '../testing';
import { Asked, PACK_READER_LOADER, PackProblem, PackReaderApi, PackReaders } from './pack-reader';

const AREA: Asked = { kind: 'area', id: 'a1' };

const pack = (name: string) =>
  JSON.stringify({ contents: fakeContents({ name }), answers: { 'area a1': { name } } });

/** `change` replaces functions of the reader. */
function create(change: Partial<PackReaderApi> = {}) {
  const free = vi.fn<() => undefined>();
  const loader = vi.fn(async (url: URL) => {
    void url;
    return (text: string, images: string) => ({ ...fakePackReader(text, images, free), ...change });
  });
  TestBed.configureTestingModule({
    providers: [{ provide: PACK_READER_LOADER, useValue: loader }],
  });
  return { readers: TestBed.inject(PackReaders), loader, free };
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
          useValue: async () => (text: string, images: string) => ({
            ...fakePackReader(text, images),
            // As wasm-bindgen: the crash never gives the object back.
            ...(text.includes('Broken') ? { area: crash, contents: crash, free: crash } : {}),
          }),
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
