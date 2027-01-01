import { InjectionToken, Service, inject } from '@angular/core';
import { Capacitor } from '@capacitor/core';
import { Directory, Encoding, Filesystem, FilesystemPlugin } from '@capacitor/filesystem';

/** What the app uses of the plugin. */
export type FilesPlugin = Pick<
  FilesystemPlugin,
  'deleteFile' | 'getUri' | 'readdir' | 'rename' | 'rmdir' | 'writeFile'
>;

/** The official Capacitor plugin, or `null` outside the app. Tests provide a fake one. */
export const FILESYSTEM_PLUGIN = new InjectionToken<FilesPlugin | null>('FILESYSTEM_PLUGIN', {
  providedIn: 'root',
  factory: () => (Capacitor.isNativePlatform() ? Filesystem : null),
});

/** Internal files of the app. No other app can read them. On iOS, iCloud leaves them out. */
const directory = Directory.LibraryNoCloud;

/** Even a large pack needs less than a second. Without a limit, all others would wait for it. */
const READ_TIMEOUT_MS = 10_000;

/** The files of the downloads. No other file may use the plugin or read a local address. */
@Service()
export class DeviceFiles {
  private readonly optionalPlugin = inject(FILESYSTEM_PLUGIN);

  /** `true` only in the Android app. If it is `false`, no other method may be called. */
  readonly isAvailable = this.optionalPlugin !== null;

  /** Empty if the folder does not exist. */
  async list(folder: string): Promise<readonly { name: string; isFolder: boolean }[]> {
    try {
      const { files } = await this.plugin.readdir({ path: folder, directory });
      return files.map(({ name, type }) => ({ name, isFolder: type === 'directory' }));
    } catch (error) {
      if (isMissing(error)) return [];
      throw error;
    }
  }

  /** From the local address. In the trial, this was 6 to 10 times faster than the plugin. */
  async readText(path: string): Promise<string> {
    return (await this.read(path)).text();
  }

  /** The same for any content. A part of a file can't be read, so this is always the whole one. */
  async readBlob(path: string): Promise<Blob> {
    return (await this.read(path)).blob();
  }

  /** Both write `<path>.part` and rename it. A file with this name must not exist yet. */
  writeText(path: string, text: string): Promise<void> {
    return this.write(path, text, Encoding.UTF8);
  }

  async writeBlob(path: string, blob: Blob): Promise<void> {
    // On Android, the plugin accepts no Blob, although it does in the browser.
    await this.write(path, await toBase64(blob));
  }

  /** A file, or a folder with all that is in it. No error if it does not exist. */
  async remove(path: string, isFolder = false): Promise<void> {
    try {
      if (isFolder) await this.plugin.rmdir({ path, directory, recursive: true });
      else await this.plugin.deleteFile({ path, directory });
    } catch (error) {
      if (!isMissing(error)) throw error;
    }
  }

  /** The local address of a folder, with `/` at the end. */
  async address(folder: string): Promise<string> {
    return `${await this.localAddress(folder)}/`;
  }

  private get plugin(): FilesPlugin {
    if (!this.optionalPlugin) throw new Error('There are no files outside of the app');
    return this.optionalPlugin;
  }

  private async read(path: string): Promise<Response> {
    const address = await this.localAddress(path);
    const response = await fetch(address, { signal: AbortSignal.timeout(READ_TIMEOUT_MS) });
    if (!response.ok) throw new Error(`${path}: ${response.status}`);
    return response;
  }

  private async localAddress(path: string): Promise<string> {
    const { uri } = await this.plugin.getUri({ path, directory });
    return Capacitor.convertFileSrc(uri).replace(/\/$/, '');
  }

  /**
   * The new name must be free: on Android, the plugin deletes an old file before it renames the new
   * one, so for a moment there would be neither.
   */
  private async write(path: string, data: string, encoding?: Encoding): Promise<void> {
    const part = `${path}.part`;
    try {
      await this.plugin.writeFile({ path: part, data, directory, encoding, recursive: true });
      await this.plugin.rename({ from: part, to: path, directory, toDirectory: directory });
    } catch (error) {
      // The storage may be full, and a part is of no use.
      await this.remove(part).catch(() => undefined);
      throw error;
    }
  }
}

/** The plugin says so on Android and in the browser, but only Android has a code for it. */
function isMissing(error: unknown): boolean {
  return error instanceof Error && error.message.includes('does not exist');
}

function toBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    // Such as "data:image/jpeg;base64,AAAA".
    reader.onload = () => resolve(String(reader.result).split(',', 2)[1] ?? '');
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}
