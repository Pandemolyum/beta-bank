import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { Download } from '../core/downloads';
import { clean, fakeDownload, fakeMap, fakeMissing, mapName, texts } from '../testing';
import { DownloadRow } from './download-row';

const DATE = new Date(2026, 11, 31, 12).toISOString();
const images = [2_000_000, 5_095_507].map((bytes, number) => ({ name: `${number}.jpg`, bytes }));

async function render(download: Download) {
  TestBed.configureTestingModule({ providers: [provideRouter([])] });
  const fixture = TestBed.createComponent(DownloadRow);
  fixture.componentRef.setInput('download', download);
  await fixture.whenStable();
  const page = fixture.nativeElement as HTMLElement;
  return {
    name: page.querySelector('.row-name'),
    details: texts(page.querySelectorAll('.row-details > *')),
    href: page.querySelector('a')?.getAttribute('href'),
  };
}

describe('DownloadRow', () => {
  it('shows the name, the climbs, the date, the size and the state', async () => {
    const vermont = { name: 'Vermont', climb_count: 38, images };
    const { name, details, href } = await render(fakeDownload(vermont, {}, DATE));
    expect(clean(name)).toBe('Vermont');
    expect(details).toEqual(['38 climbs', '31 Dec 2026', '7.1 MB', 'Complete']);
    expect(href).toBe('/areas/a1');
  });

  it('counts only the photos that are there', async () => {
    const missing = fakeMissing({ photos: 1, bytes: 5_095_507 });
    const { details } = await render(
      fakeDownload({ images }, { state: 'incomplete', missing }, DATE),
    );
    expect(details.slice(2)).toEqual(['2.1 MB', 'Download not complete: 1 photo is missing']);
  });

  it('counts the map, but not while it is missing', async () => {
    const maps = [fakeMap(mapName('gorge'), 10_392_809)];
    const whole = await render(fakeDownload({ maps }, {}, DATE));
    expect(whole.details.slice(2)).toEqual(['10.4 MB', 'Complete']);
    TestBed.resetTestingModule();
    const missing = fakeMissing({ maps: 1, bytes: 10_392_809 });
    const part = await render(fakeDownload({ maps }, { state: 'incomplete', missing }, DATE));
    expect(part.details.slice(2)).toEqual([
      'less than 0.1 MB',
      'Download not complete: the map is missing',
    ]);
  });

  it('has a text of its own without a name', async () => {
    const { name } = await render(fakeDownload({ name: null }));
    expect(clean(name)).toBe('Unnamed area');
    expect(name?.classList).toContain('stand-in');
  });

  it('knows nothing about a download that can not be read', async () => {
    const { name, details, href } = await render(
      fakeDownload({}, { state: 'unreadable', info: undefined }),
    );
    expect(clean(name)).toBe('Unknown area');
    expect(details).toEqual([
      "This version of the app can't read this download. Update the download.",
    ]);
    expect(href).toBe('/areas/a1');
  });
});
