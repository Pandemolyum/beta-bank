import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';
import { Locator, Page, expect } from '@playwright/test';
import type {
  AreaAnswer,
  AreasAnswer,
  ClimbAnswer,
  MapAnswer,
  PhotoAnswer,
  SearchAnswer,
} from '../src/app/core/api-types';

function load<T>(name: string): T {
  return JSON.parse(readFileSync(join(__dirname, `../../fixtures/api/${name}.json`), 'utf8'));
}

const areas = load<AreasAnswer>('areas');
const [region, longWall, crag] = ['region', 'long-wall', 'crag'].map((n) => load<AreaAnswer>(n));
const climb = load<ClimbAnswer>('climb');
const photo = load<PhotoAnswer>('photo');
const map = load<MapAnswer>('map');
const search = load<SearchAnswer>('search');
export { climb, crag, longWall, photo, region, search };

export const SEARCH_PATH = '/v1/search';

export const PHOTO_PATH = `/v1/photos/${encodeURIComponent(photo.photo.file)}`;

/** A PNG image with one color. */
function png(width: number, height: number, grey: number): Buffer {
  const chunk = (type: string, content: Buffer) => {
    const body = Buffer.concat([Buffer.from(type), content]);
    const [length, check] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(content.length);
    check.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, check]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  // 8 bits for each pixel.
  header[8] = 8;
  // Each line starts with a byte for its filter.
  const line = Buffer.concat([Buffer.alloc(1), Buffer.alloc(width, grey)]);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(Buffer.concat(Array<Buffer>(height).fill(line)))),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

interface Pack {
  readonly area: string;
  readonly photos: readonly {
    readonly copy: { readonly name: string; readonly bytes: number } | null;
  }[];
}

/** The copies of the photos by their name, in the order of the pack. */
export const COPIES = new Map(
  [png(30, 40, 90), png(40, 30, 150)].map((image): [string, Buffer] => [
    `${createHash('sha256').update(image).digest('hex')}.png`,
    image,
  ]),
);

/** The pack of the made-up region. Its own copies are made up, so it gets those from above. */
const PACK = withCopies(load<Pack>('pack'));

function withCopies(pack: Pack): Pack {
  const copies = [...COPIES];
  const photos = pack.photos.map((photo, number) => {
    const [name, image] = copies[number];
    return { ...photo, copy: { ...photo.copy, name, bytes: image.length } };
  });
  return { ...pack, photos };
}

const PACK_PATH = `/v1/packs/${region.area.id}`;

/** The map file that the pack names, around "Made-up Wall". */
const MAP = readFileSync(join(__dirname, '../../fixtures/map/made-up-wall.pmtiles'));
const [{ name: MAP_NAME }] = map.maps;
const MAP_PATH = `/v1/maps/${MAP_NAME}`;

/** The whole map file, or the part that the page asks for. */
function mapAnswer(range: string | undefined) {
  const contentType = 'application/vnd.pmtiles';
  const headers = { 'access-control-allow-origin': '*' };
  const [, first, last] = /^bytes=(\d+)-(\d+)$/.exec(range ?? '') ?? [];
  if (!first || !last) return { contentType, headers, body: MAP };
  const body = MAP.subarray(Number(first), Number(last) + 1);
  const end = Number(first) + body.length - 1;
  const contentRange = { 'content-range': `bytes ${first}-${end}/${MAP.length}` };
  return { status: 206, contentType, headers: { ...headers, ...contentRange }, body };
}

/** The answers of the made-up server by their path. */
export const ANSWERS = new Map<string, unknown>([
  ['/v1/areas', areas],
  ...[region, longWall, crag].map((a): [string, unknown] => [`/v1/areas/${a.area.id}`, a]),
  [`/v1/routes/${climb.route.id}`, climb],
  [PHOTO_PATH, photo],
  ['/v1/map', map],
  // For every question.
  [SEARCH_PATH, search],
  [PACK_PATH, PACK],
]);

/** In place of every photo. The page gives it the right shape. */
const IMAGE =
  '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30">' +
  '<rect width="40" height="30" fill="#7a8a80"/></svg>';

/**
 * Returns the paths that the page asked for, and the whole addresses of images. No request reaches
 * Wikimedia. `failing` says which images can't be loaded.
 */
export async function serve(
  page: Page,
  answers = ANSWERS,
  failing: (url: string) => boolean = () => false,
): Promise<string[]> {
  const asked: string[] = [];
  await page.unrouteAll();
  await page.route('http://127.0.0.1:3000/**', async (route) => {
    const path = new URL(route.request().url()).pathname;
    asked.push(path);
    const headers = { 'access-control-allow-origin': '*' };
    const copy = COPIES.get(path.replace('/v1/images/', ''));
    if (copy) return route.fulfill({ contentType: 'image/png', body: copy, headers });
    if (path === MAP_PATH) return route.fulfill(mapAnswer(route.request().headers()['range']));
    const answer = answers.get(path);
    await route.fulfill({
      status: answer ? 200 : 404,
      json: answer ?? { error: 'not found' },
      headers,
    });
  });
  await page.route(/^https?:\/\/([^/]+\.)?wikimedia\.org\//, async (route) => {
    const url = route.request().url();
    asked.push(url);
    if (failing(url)) return route.abort();
    return route.fulfill({
      contentType: 'image/svg+xml',
      body: IMAGE,
      headers: { 'access-control-allow-origin': '*' },
    });
  });
  return asked;
}

/** From now on, nobody answers: the phone has no network. Returns what the page still asks for. */
export async function stop(page: Page): Promise<string[]> {
  const asked: string[] = [];
  await page.unrouteAll();
  await page.route(/^https?:\/\/(127\.0\.0\.1:3000|([^/]+\.)?wikimedia\.org)\//, async (route) => {
    asked.push(route.request().url());
    await route.abort();
  });
  return asked;
}

export const heading = (page: Page) => page.getByRole('heading', { level: 1 });
export const rowLink = (page: Page, name: string) =>
  page.locator('a.row').filter({ has: page.getByText(name, { exact: true }) });

/** From the start area down to a climb. */
export const WAY = ['Long Wall', 'Made-up Wall', 'Long'];

export async function start(page: Page): Promise<void> {
  await page.goto('/');
  await expect(heading(page)).toHaveText('Red River Gorge');
}

/** Taps these entries, one after the other. */
export async function walk(page: Page, names: string[]): Promise<void> {
  for (const name of names) {
    await rowLink(page, name).click();
    await expect(heading(page)).toHaveText(name);
  }
}

/** Goes through the page with Tab until this link has the focus. */
export async function tabTo(page: Page, link: Locator): Promise<void> {
  for (let steps = 0; steps < 10; steps++) {
    await page.keyboard.press('Tab');
    if (await link.evaluate((element) => element === document.activeElement)) break;
  }
  await expect(link).toBeFocused();
}

export const scrollPosition = (page: Page) => page.evaluate(() => Math.round(window.scrollY));

/** The link "Map" on the page of an area. */
export const mapLink = (page: Page) =>
  page.locator('main').getByRole('link', { name: 'Map', exact: true });

/** Everything to tap that is less than 44 pixels high, with its height. */
export function tooLow(page: Page) {
  return page
    .locator('a, button, label')
    .evaluateAll((all) =>
      all
        .map((element) => [element.textContent, element.getBoundingClientRect().height] as const)
        .filter(([, height]) => height < 44),
    );
}
