import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { visibleText } from '../testing';
import { DownloadNote } from './download-note';

const DAY = 24 * 60 * 60 * 1000;

async function render(age: number) {
  TestBed.configureTestingModule({ providers: [provideRouter([])] });
  const fixture = TestBed.createComponent(DownloadNote);
  const time = Date.now() - age;
  fixture.componentRef.setInput('downloadedAt', new Date(time).toISOString());
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

describe('DownloadNote', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'] });
    // In the time zone of the test, so that the day is always the same.
    vi.setSystemTime(new Date(2026, 11, 31, 12));
  });

  afterEach(() => vi.useRealTimers());

  it.each([
    [0, 'From your download of 31 Dec 2026'],
    [29 * DAY, 'From your download of 2 Dec 2026'],
    [30 * DAY - 1, 'From your download of 1 Dec 2026'],
  ])('shows the date (%i ms)', async (age, text) => {
    const page = await render(age);
    expect(visibleText(page.querySelector('.muted'))).toBe(text);
    expect(page.querySelector('app-mark')).toBeNull();
    expect(page.querySelector('a')?.getAttribute('href')).toBe('/downloads');
  });

  it.each([
    [30 * DAY, 'This download is 30 days old. Hazards and closures may have changed since then.'],
    [
      34 * DAY + 5,
      'This download is 34 days old. Hazards and closures may have changed since then.',
    ],
    [-60_000, 'The age of this download is unknown. Update it.'],
  ])('warns if it is old, or in the future (%i ms)', async (age, text) => {
    const page = await render(age);
    expect(visibleText(page.querySelector('app-mark.warning'))).toBe(text);
    expect(page.querySelector('.muted')).toBeNull();
    expect(page.querySelector('a')?.getAttribute('href')).toBe('/downloads');
  });
});
