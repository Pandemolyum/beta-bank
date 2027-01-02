import { TestBed } from '@angular/core/testing';
import { FakeFilesystem } from '../testing';
import { DeviceFiles, FILESYSTEM_PLUGIN } from './device-files';

function create(plugin: FakeFilesystem | null = new FakeFilesystem()) {
  TestBed.configureTestingModule({
    providers: [{ provide: FILESYSTEM_PLUGIN, useValue: plugin }],
  });
  return TestBed.inject(DeviceFiles);
}

describe('DeviceFiles', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('is not available outside of the app', () => {
    expect(create(null).isAvailable).toBe(false);
    TestBed.resetTestingModule();
    // The tests run in a browser that is not the app.
    expect(TestBed.inject(DeviceFiles).isAvailable).toBe(false);
  });

  it('writes a text under its name only once it is complete', async () => {
    const plugin = new FakeFilesystem();
    const files = create(plugin);
    expect(files.isAvailable).toBe(true);
    const rename = vi.spyOn(plugin, 'rename');
    await files.writeText('downloads/a/info.json', 'é, ü');
    expect(rename.mock.calls[0][0]).toMatchObject({
      from: 'downloads/a/info.json.part',
      to: 'downloads/a/info.json',
      directory: 'LIBRARY_NO_CLOUD',
      toDirectory: 'LIBRARY_NO_CLOUD',
    });
    expect([...plugin.entries]).toEqual([
      ['downloads/a', null],
      ['downloads', null],
      ['downloads/a/info.json', 'é, ü'],
    ]);
  });

  it('gives the plugin an image as Base64', async () => {
    const plugin = new FakeFilesystem();
    const files = create(plugin);
    await files.writeBlob('images/x.jpg', new Blob([new Uint8Array([0, 255, 1])]));
    expect(plugin.entries.get('images/x.jpg')).toBe('AP8B');
    await files.writeBlob('images/empty.jpg', new Blob());
    expect(plugin.entries.get('images/empty.jpg')).toBe('');
  });

  it('leaves no part behind if a file can not be written', async () => {
    const plugin = new FakeFilesystem();
    const files = create(plugin);
    plugin.isBroken = true;
    await expect(files.writeText('a/x', 'text')).rejects.toThrow('disk full');
    expect([...plugin.entries]).toEqual([['a', null]]);
  });

  it('lists a folder, also one that does not exist', async () => {
    const files = create();
    await files.writeText('downloads/a/info.json', '');
    await files.writeText('downloads/x.json', '');
    expect(await files.list('downloads')).toEqual([
      { name: 'a', isFolder: true },
      { name: 'x.json', isFolder: false },
    ]);
    expect(await files.list('elsewhere')).toEqual([]);
  });

  it('does not take another error for an empty folder', async () => {
    const plugin = new FakeFilesystem();
    plugin.readdir = () => Promise.reject(new Error('no permission'));
    await expect(create(plugin).list('downloads')).rejects.toThrow('no permission');
  });

  it('removes files and folders, also those that do not exist', async () => {
    const plugin = new FakeFilesystem();
    const files = create(plugin);
    await files.writeText('downloads/a/info.json', '');
    await files.writeText('downloads/x.json', '');
    await files.remove('downloads/x.json');
    await files.remove('downloads/a', true);
    await files.remove('downloads/b', true);
    await files.remove('downloads/b.json');
    expect([...plugin.entries.keys()]).toEqual(['downloads']);
    plugin.rmdir = () => Promise.reject(new Error('no permission'));
    await expect(files.remove('downloads', true)).rejects.toThrow('no permission');
  });

  it('reads a text from its local address', async () => {
    const fetch = vi.fn(async (url: string) => {
      const isThere = url === 'file:///data/downloads/a.json';
      return new Response(isThere ? 'é' : '', { status: isThere ? 200 : 404 });
    });
    vi.stubGlobal('fetch', fetch);
    const files = create();
    expect(await files.address('downloads/images')).toBe('file:///data/downloads/images/');
    expect(await files.readText('downloads/a.json')).toBe('é');
    await expect(files.readText('downloads/b.json')).rejects.toThrow('404');
    expect((await files.readBlob('downloads/a.json')).size).toBe(2);
    await expect(files.readBlob('downloads/b.json')).rejects.toThrow('404');
  });

  it.each(['readText', 'readBlob'] as const)('does not wait forever (%s)', async (read) => {
    const limit = new AbortController();
    const timeout = vi.spyOn(AbortSignal, 'timeout').mockReturnValue(limit.signal);
    const fetch = vi.fn(
      (_: string, { signal }: { signal: AbortSignal }) =>
        new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason))),
    );
    vi.stubGlobal('fetch', fetch);
    const text = create()[read]('downloads/a.json');
    await vi.waitFor(() => expect(fetch).toHaveBeenCalled());
    expect(timeout).toHaveBeenCalledExactlyOnceWith(10_000);
    limit.abort(new Error('too slow'));
    await expect(text).rejects.toThrow('too slow');
    timeout.mockRestore();
  });
});
