import { Page } from '@playwright/test';

/** The folder of the plugin for `Directory.LibraryNoCloud`. In the browser, addresses start with it. */
const FOLDER = '/LIBRARY_NO_CLOUD/';

/**
 * The page counts as the Android app from its next start on. The plugins then use their browser
 * versions, so the files are in IndexedDB. Requests for local addresses are answered from there.
 */
export async function asApp(page: Page): Promise<void> {
  await page.addInitScript(() => {
    Object.assign(window, { CapacitorCustomPlatform: { name: 'android' } });
  });
  // Routes of the context, because `serve` removes those of the page.
  await page.context().route(
    (url) => url.pathname.startsWith(FOLDER),
    async (route) => {
      const path = decodeURIComponent(new URL(route.request().url()).pathname);
      // The test can end while the page still loads a photo.
      const files = await storedFiles(page).catch(() => new Map<string, string>());
      const content = files.get(path);
      if (content === undefined) return route.fulfill({ status: 404 });
      if (path.endsWith('.json')) {
        return route.fulfill({ contentType: 'application/json', body: content });
      }
      const contentType = path.endsWith('.pmtiles') ? 'application/octet-stream' : 'image/png';
      return route.fulfill({ contentType, body: Buffer.from(content, 'base64') });
    },
  );
}

/** The files on the "phone" by their path: texts, and images and maps as Base64. */
export async function storedFiles(page: Page): Promise<Map<string, string>> {
  const files = await page.evaluate(
    () =>
      new Promise<[string, string][]>((resolve, reject) => {
        const opening = indexedDB.open('Disc');
        opening.onerror = () => reject(opening.error);
        opening.onsuccess = () => {
          const database = opening.result;
          if (!database.objectStoreNames.contains('FileStorage')) {
            database.close();
            resolve([]);
            return;
          }
          const reading = database.transaction('FileStorage').objectStore('FileStorage').getAll();
          reading.onerror = () => reject(reading.error);
          reading.onsuccess = () => {
            database.close();
            const entries = reading.result as { type: string; path: string; content: string }[];
            const files = entries.filter(({ type }) => type === 'file');
            resolve(files.map(({ path, content }) => [path, content]));
          };
        };
      }),
  );
  return new Map(files);
}
