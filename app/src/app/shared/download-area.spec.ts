import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { Download } from '../core/downloads';
import {
  FakeDownloads,
  clean,
  fakeDownload,
  fakeMap,
  fakeMissing,
  mapName,
  tapButton,
} from '../testing';
import { DownloadArea } from './download-area';

const CANT_READ = "This version of the app can't read this download. Update the download.";

async function render(download?: Download) {
  const downloads = new FakeDownloads();
  // Another one that contains the area does not count.
  const larger = fakeDownload({ area: 'larger', ids: ['larger', 'a1'] });
  downloads.list.set(download ? [larger, download] : [larger]);
  TestBed.configureTestingModule({ providers: [provideRouter([]), downloads.provider] });
  const fixture = TestBed.createComponent(DownloadArea);
  fixture.componentRef.setInput('area', 'a1');
  document.body.append(fixture.nativeElement);
  await fixture.whenStable();
  const page = fixture.nativeElement as HTMLElement;
  const buttons = () => [...page.querySelectorAll('button')];
  const tap = async (name: string) => {
    tapButton(page, name);
    await fixture.whenStable();
  };
  return { page, downloads, fixture, buttons, tap, stable: () => fixture.whenStable() };
}

const missing = (photos: number) => ({
  state: 'incomplete' as const,
  missing: fakeMissing({ photos, bytes: photos }),
});
/** With a map. */
const complete = () => fakeDownload({ maps: [fakeMap(mapName('gorge'))] });

describe('DownloadArea', () => {
  it('offers to download an area, also one in a larger download', async () => {
    const { page, downloads, tap } = await render();
    expect(clean(page)).toBe('Download this area');
    await tap('Download this area');
    expect(downloads.start).toHaveBeenCalledExactlyOnceWith('a1');
  });

  it('continues a download that is not complete', async () => {
    const { page, downloads, tap } = await render(fakeDownload({}, missing(2)));
    expect(clean(page)).toBe('Download not complete: 2 photos are missing Continue');
    await tap('Continue');
    expect(downloads.start).toHaveBeenCalledExactlyOnceWith('a1');
  });

  it('has only a link if the download is complete', async () => {
    const { page, buttons } = await render(complete());
    expect(clean(page)).toBe('This area is in your downloads');
    expect(page.querySelector('a')?.getAttribute('href')).toBe('/downloads');
    expect(buttons()).toEqual([]);
  });

  it('says what is missing of the maps', async () => {
    const change = {
      state: 'incomplete',
      missing: fakeMissing({ maps: 1, hasOlderMaps: true, bytes: 5 }),
    } as const;
    const { page } = await render(fakeDownload({}, change));
    expect(clean(page)).toBe('Download not complete: the new map is missing Continue');
  });

  it('updates a download from before the maps', async () => {
    const { page, downloads, tap, stable } = await render(
      fakeDownload({ crags: undefined, maps: undefined }),
    );
    expect(clean(page)).toBe('This area is in your downloads This download has no map yet. Update');
    await tap('Update');
    expect(downloads.start).toHaveBeenCalledExactlyOnceWith('a1');
    downloads.activity.set({ step: 'checking', area: 'a2' });
    await stable();
    expect(page.querySelector('button')?.disabled).toBe(true);
    expect(clean(page)).toContain('Another download is running');
  });

  it('says that there is no map for an area', async () => {
    const { page, buttons } = await render(fakeDownload({ maps: [] }));
    expect(clean(page)).toBe('This area is in your downloads There is no map for this area yet.');
    expect(buttons()).toEqual([]);
  });

  it('updates or deletes a download that it can not read', async () => {
    const unreadable = fakeDownload({}, { state: 'unreadable', info: undefined });
    const { page, downloads, tap } = await render(unreadable);
    expect(clean(page)).toBe(`${CANT_READ} Update Delete`);
    await tap('Update');
    expect(downloads.start).toHaveBeenCalledExactlyOnceWith('a1');

    // It asks once more.
    await tap('Delete');
    expect(clean(page)).toBe(`${CANT_READ} Delete this download? Delete Keep`);
    await tap('Keep');
    expect(clean(page)).toBe(`${CANT_READ} Update Delete`);
    expect(downloads.remove).not.toHaveBeenCalled();
    await tap('Delete');
    await tap('Delete');
    expect(downloads.remove).toHaveBeenCalledExactlyOnceWith('a1');
  });

  it('does not ask about another area after the page has changed', async () => {
    const change = { state: 'unreadable', info: undefined } as const;
    const { page, downloads, fixture, tap } = await render(fakeDownload({}, change));
    downloads.list.update((list) => [...list, fakeDownload({ area: 'a2' }, change)]);
    await tap('Delete');
    expect(clean(page)).toContain('Delete this download?');
    fixture.componentRef.setInput('area', 'a2');
    await fixture.whenStable();
    expect(clean(page)).toBe(`${CANT_READ} Update Delete`);
  });

  it('shows only the progress while it runs', async () => {
    const { page, downloads, stable, buttons } = await render(fakeDownload({}, missing(1)));
    downloads.activity.set({ step: 'checking', area: 'a1' });
    await stable();
    expect(clean(page)).toBe('Checking the size… Cancel');
    expect(buttons().some((button) => button.disabled)).toBe(false);
  });

  it('follows its area to a new ID', async () => {
    const { page, downloads, stable, tap } = await render();
    downloads.newIds.set({ a1: 'new' });
    downloads.activity.set({ step: 'checking', area: 'new' });
    await stable();
    expect(clean(page)).toBe('Checking the size… Cancel');
    downloads.activity.set(null);
    downloads.list.set([fakeDownload({ area: 'new' }, missing(1))]);
    await stable();
    await tap('Continue');
    expect(downloads.start).toHaveBeenCalledExactlyOnceWith('new');
  });

  it('shows a problem above the state', async () => {
    const { page, downloads, stable } = await render(fakeDownload({}, missing(1)));
    downloads.problem.set({ area: 'a1', text: "Can't reach the server" });
    await stable();
    expect(clean(page)).toBe(
      "Can't reach the server Download not complete: 1 photo is missing Continue",
    );
    downloads.problem.set(null);
    await stable();
    expect(clean(page)).not.toContain('server');
  });

  it.each([
    [undefined, 1],
    [fakeDownload({}, missing(1)), 1],
    [fakeDownload({}, { state: 'unreadable' }), 2],
  ])('is off while another download runs (%#)', async (download, count) => {
    const { page, downloads, stable, buttons } = await render(download);
    downloads.activity.set({ step: 'checking', area: 'a2' });
    await stable();
    expect(buttons().map((button) => button.disabled)).toEqual(Array(count).fill(true));
    expect(clean(page)).toContain('Another download is running');
  });

  it('keeps the focus when the tapped button is gone', async () => {
    const { page, downloads, stable, tap } = await render();
    downloads.start.mockImplementation(async (area) =>
      downloads.activity.set({ step: 'checking', area }),
    );
    // Without a tap, nothing takes the focus.
    expect(document.activeElement).toBe(document.body);
    await tap('Download this area');
    await stable();
    expect(document.activeElement).toBe(page.querySelector('section'));
  });
});
