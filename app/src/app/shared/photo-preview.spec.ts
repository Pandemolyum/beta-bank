import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import climbFile from '../../../../fixtures/api/climb.json';
import { Photo } from '../core/api-types';
import { provideBrowserParts, visibleText } from '../testing';
import { PhotoPreview } from './photo-preview';

/** The first is older than its climbs, and the second newer than "Long", its only one. */
const [older, newer]: Photo[] = climbFile.route.photos;
const LONG = climbFile.route.id;

async function render(photo: Photo, climb: string | null) {
  provideBrowserParts();
  TestBed.configureTestingModule({ providers: [provideRouter([])] });
  const fixture = TestBed.createComponent(PhotoPreview);
  fixture.componentRef.setInput('photo', photo);
  fixture.componentRef.setInput('climb', climb);
  await fixture.whenStable();
  return { fixture, page: fixture.nativeElement as HTMLElement };
}

const warning = (page: HTMLElement) => visibleText(page.querySelector('app-mark'));

describe('PhotoPreview', () => {
  it('shows the smallest image and leads to the viewer', async () => {
    const { page } = await render(older, LONG);
    const image = page.querySelector('img');
    expect(image?.getAttribute('src')).toBe(older.images[0].url);
    expect(image?.alt).toBe('Photo with 2 climbs');
    expect(image?.getAttribute('crossorigin')).toBe('anonymous');
    expect(image?.getAttribute('referrerpolicy')).toBe('no-referrer');
    expect(image?.getAttribute('loading')).toBe('lazy');
    // Its space is there before the image.
    const link = page.querySelector('a');
    expect(link?.style.aspectRatio).toBe('4000 / 3000');
    expect(link?.getAttribute('href')).toBe(`/photo?file=Made-up%20Wall.jpg&climb=${LONG}`);
    expect(page.querySelector('app-photo-credit')?.textContent).toContain('Nobody & Sons');
  });

  it('highlights the line of the climb, and none on the page of an area', async () => {
    const chosen = (page: HTMLElement) =>
      [...page.querySelectorAll('.chosen')].map((line) => line.getAttribute('data-climb'));
    expect(chosen((await render(older, LONG)).page)).toEqual([LONG]);
    TestBed.resetTestingModule();
    const { page } = await render(older, null);
    expect(chosen(page)).toEqual([]);
    expect(page.querySelector('a')?.getAttribute('href')).toBe('/photo?file=Made-up%20Wall.jpg');
  });

  it.each([
    [older, LONG, ''],
    [older, null, ''],
    [
      newer,
      LONG,
      'This photo is newer than the last edit of this climb. The line may be in the wrong place.',
    ],
    [newer, null, 'This photo is newer than some of its lines. They may be in the wrong place.'],
    // Another climb on the same photo, whose own line is not older.
    [newer, 'other', ''],
  ])('warns if a line may be in the wrong place (%#)', async (photo, climb, text) => {
    const { page } = await render(photo, climb);
    expect(warning(page)).toBe(text);
  });

  it('says that a download has no image, with the credit and the link', async () => {
    const { page } = await render({ ...older, images: [] }, LONG);
    expect(page.querySelector('img')).toBeNull();
    expect(page.querySelector('app-photo-lines')).toBeNull();
    const link = page.querySelector('a');
    expect(visibleText(link)).toBe('There is no image of this photo in your download.');
    expect(link?.getAttribute('href')).toContain('/photo?file=');
    expect(page.querySelector('app-photo-credit')?.textContent).toContain('Nobody & Sons');
  });

  it('says that the image can not be loaded, and still leads to the viewer', async () => {
    const { page, fixture } = await render(older, LONG);
    page.querySelector('img')?.dispatchEvent(new Event('error'));
    await fixture.whenStable();
    expect(page.querySelector('img')).toBeNull();
    expect(page.querySelector('app-photo-lines')).toBeNull();
    expect(visibleText(page.querySelector('a'))).toBe('This photo could not be loaded.');
    expect(page.querySelector('a')?.getAttribute('href')).toContain('/photo?file=');

    // Another photo gets a new try.
    fixture.componentRef.setInput('photo', newer);
    await fixture.whenStable();
    expect(page.querySelector('img')?.getAttribute('src')).toBe(newer.images[0].url);
  });
});
