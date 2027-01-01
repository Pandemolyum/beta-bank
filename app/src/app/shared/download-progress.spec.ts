import { TestBed } from '@angular/core/testing';
import { Activity } from '../core/downloads';
import { FakeDownloads, clean, texts } from '../testing';
import { DownloadProgress } from './download-progress';

async function render(activity: Activity | null) {
  const downloads = new FakeDownloads();
  downloads.activity.set(activity);
  TestBed.configureTestingModule({ providers: [downloads.provider] });
  const fixture = TestBed.createComponent(DownloadProgress);
  fixture.componentRef.setInput('area', 'a1');
  await fixture.whenStable();
  const page = fixture.nativeElement as HTMLElement;
  return { page, downloads, fixture, buttons: [...page.querySelectorAll('button')] };
}

const asking = {
  step: 'asking',
  area: 'a1',
  isUpdate: false,
  photos: 4,
  maps: 0,
  bytes: 7_095_507,
} as const;

describe('DownloadProgress', () => {
  it('is empty without a download, and for that of another area', async () => {
    const { page, downloads, fixture } = await render(null);
    expect(clean(page)).toBe('');
    downloads.activity.set({ step: 'checking', area: 'a2' });
    downloads.problem.set({ area: 'a2', text: 'x' });
    await fixture.whenStable();
    expect(clean(page)).toBe('');
  });

  it('can be cancelled while the size is checked', async () => {
    const { page, downloads, buttons } = await render({ step: 'checking', area: 'a1' });
    expect(clean(page.querySelector('[role="status"]'))).toBe('Checking the size…');
    expect(texts(buttons)).toEqual(['Cancel']);
    buttons[0].click();
    expect(downloads.cancel).toHaveBeenCalledOnce();
  });

  it.each([
    [asking, '4 photos, 7.1 MB. Nothing is saved yet.'],
    [
      { ...asking, isUpdate: true, photos: 3, bytes: 5_000_000 },
      '3 photos, 5.0 MB. The update is not saved yet.',
    ],
    [{ ...asking, photos: 1, bytes: 63 }, '1 photo, less than 0.1 MB. Nothing is saved yet.'],
    [{ ...asking, maps: 1, bytes: 10_204_979 }, 'Map and 4 photos, 10.2 MB. Nothing is saved yet.'],
    [
      { ...asking, isUpdate: true, photos: 0, maps: 1, bytes: 10_392_809 },
      'Map, 10.4 MB. The update is not saved yet.',
    ],
  ])('asks before it loads the files (%#)', async (activity, text) => {
    const { page, downloads, buttons } = await render(activity);
    expect(clean(page.querySelector('[role="status"]'))).toBe(text);
    expect(texts(buttons)).toEqual(['Download', 'Cancel']);
    buttons[0].click();
    expect(downloads.confirm).toHaveBeenCalledOnce();
    expect(downloads.cancel).not.toHaveBeenCalled();
    buttons[1].click();
    expect(downloads.cancel).toHaveBeenCalledOnce();
  });

  it('shows how much is loaded', async () => {
    const activity = {
      step: 'loading',
      area: 'a1',
      doneBytes: 2_510_000,
      bytes: 7_095_507,
    } as const;
    const { page, buttons } = await render(activity);
    expect(clean(page.querySelector('p'))).toBe('2.5 of 7.1 MB');
    const bar = page.querySelector('progress');
    expect([bar?.value, bar?.max]).toEqual([2_510_000, 7_095_507]);
    expect(texts(buttons)).toEqual(['Cancel']);
  });

  it('has no "0.0 of" for a very small download', async () => {
    const { page } = await render({ step: 'loading', area: 'a1', doneBytes: 63, bytes: 122 });
    expect(clean(page.querySelector('p'))).toBe('less than 0.1 MB');
  });

  it('shows the problem of the last download', async () => {
    const { page, downloads, fixture } = await render(null);
    downloads.problem.set({ area: 'a1', text: 'The server has a problem' });
    await fixture.whenStable();
    expect(clean(page.querySelector('[role="alert"]'))).toBe('The server has a problem');
  });
});
