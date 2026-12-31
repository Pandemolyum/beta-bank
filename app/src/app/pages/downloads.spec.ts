import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { FakeDownloads, clean, fakeDownload, texts } from '../testing';
import { DownloadsPage } from './downloads';

async function render(downloads = new FakeDownloads()) {
  TestBed.configureTestingModule({ providers: [provideRouter([]), downloads.provider] });
  const fixture = TestBed.createComponent(DownloadsPage);
  document.body.append(fixture.nativeElement);
  await fixture.whenStable();
  const page = fixture.nativeElement as HTMLElement;
  const row = (number: number) => page.querySelectorAll('.rows > li')[number];
  const buttons = (number: number) => [...row(number).querySelectorAll('button')];
  const tap = async (number: number, name: string) => {
    const button = buttons(number).find((button) => clean(button) === name);
    button?.focus();
    button?.click();
    await fixture.whenStable();
  };
  return { page, row, buttons, tap, stable: () => fixture.whenStable() };
}

/** Three downloads, one in each state. */
function three() {
  const downloads = new FakeDownloads();
  downloads.list.set([
    fakeDownload({ area: 'a1', name: 'Vermont' }),
    fakeDownload(
      { area: 'a2', name: 'Kentucky' },
      { state: 'incomplete', missing: { count: 2, bytes: 9 } },
    ),
    fakeDownload({ area: 'a3' }, { state: 'unreadable', info: undefined }),
  ]);
  downloads.totalBytes.set(10_495_507);
  return downloads;
}

describe('DownloadsPage', () => {
  it('needs the app', async () => {
    const { page } = await render(new FakeDownloads(false));
    expect(clean(page)).toBe('Downloads Downloads need the Android app.');
  });

  it('explains how to download an area if there is none', async () => {
    const { page } = await render();
    expect(page.querySelector('h1')?.textContent).toBe('Downloads');
    expect(clean(page)).toContain('Open an area and tap "Download this area".');
    expect(page.querySelector('app-attribution')).toBeNull();
  });

  it.each([
    ['reading', 'Reading your downloads…'],
    ['failed', 'Your downloads could not be read. Start the app again.'],
  ] as const)(
    'does not say that nothing is downloaded if it does not know (%s)',
    async (state, text) => {
      const downloads = new FakeDownloads();
      downloads.listState.set(state);
      const { page, stable } = await render(downloads);
      expect(clean(page)).toBe(`Downloads ${text}`);
      // A new download is there all the same.
      downloads.list.set([fakeDownload({ name: 'Vermont' })]);
      await stable();
      expect(clean(page)).toContain(text);
      expect(clean(page)).toContain('Vermont');
    },
  );

  it('shows the progress at a download that got a new ID', async () => {
    const downloads = three();
    const activity = {
      step: 'loading',
      area: 'old',
      newArea: 'a2',
      doneBytes: 1,
      bytes: 2,
    } as const;
    downloads.activity.set(activity);
    const { buttons } = await render(downloads);
    expect(texts(buttons(1))).toEqual(['Cancel']);
  });

  it('lists the downloads with their buttons, their sum and the attribution', async () => {
    const { page, buttons } = await render(three());
    const names = [...page.querySelectorAll('.row-name')].map(clean);
    expect(names).toEqual(['Vermont', 'Kentucky', 'Unknown area']);
    expect([0, 1, 2].map((number) => texts(buttons(number)))).toEqual([
      ['Update', 'Delete'],
      ['Continue', 'Delete'],
      ['Update', 'Delete'],
    ]);
    expect(clean(page)).toContain('All downloads together: 10.5 MB');
    expect(page.querySelector('app-attribution')?.textContent).toContain('OpenStreetMap');
  });

  it('updates and continues', async () => {
    const downloads = three();
    const { tap } = await render(downloads);
    await tap(0, 'Update');
    await tap(1, 'Continue');
    expect(downloads.start.mock.calls).toEqual([['a1'], ['a2']]);
  });

  it('asks before it deletes, and then moves the focus to the heading', async () => {
    const downloads = three();
    const { page, row, tap } = await render(downloads);
    await tap(1, 'Delete');
    expect(clean(row(1))).toContain('Delete this download?');
    expect(clean(row(0))).not.toContain('Delete this download?');
    expect(document.activeElement).toBe(row(1));
    await tap(1, 'Keep');
    expect(clean(row(1))).not.toContain('Delete this download?');
    expect(downloads.remove).not.toHaveBeenCalled();

    await tap(1, 'Delete');
    await tap(1, 'Delete');
    expect(downloads.remove).toHaveBeenCalledExactlyOnceWith('a2');
    expect(document.activeElement).toBe(page.querySelector('h1'));
  });

  it('shows the progress of one download, and turns the others off', async () => {
    const downloads = three();
    const { row, buttons, stable } = await render(downloads);
    downloads.activity.set({ step: 'checking', area: 'a2' });
    await stable();
    expect(texts(buttons(1))).toEqual(['Cancel']);
    expect(clean(row(1))).toContain('Checking the size…');
    for (const number of [0, 2]) {
      expect(buttons(number).map((button) => button.disabled)).toEqual([true, true]);
      expect(clean(row(number))).toContain('Another download is running');
    }
  });

  it('shows a problem at its download', async () => {
    const downloads = three();
    downloads.problem.set({ area: 'a1', text: "Can't reach the server" });
    const { row } = await render(downloads);
    expect(clean(row(0))).toContain("Can't reach the server");
    expect(clean(row(1))).not.toContain("Can't reach the server");
  });
});
