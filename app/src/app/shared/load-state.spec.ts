import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { FakeDeviceFiles, provideDownloads } from '../testing';
import { LoadState } from './load-state';

async function render(
  error: Error | undefined,
  isLoading = false,
  what: 'start' | 'map' | 'area' | 'climb' | 'photo' = 'climb',
  isApp = false,
) {
  TestBed.configureTestingModule({
    providers: [provideRouter([]), ...provideDownloads(new FakeDeviceFiles(isApp))],
  });
  const resource = {
    error: signal(error),
    isLoading: signal(isLoading),
    reload: vi.fn<() => boolean>(),
  };
  const fixture = TestBed.createComponent(LoadState);
  fixture.componentRef.setInput('resource', resource);
  fixture.componentRef.setInput('what', what);
  await fixture.whenStable();
  return { page: fixture.nativeElement as HTMLElement, resource, fixture };
}

const status = (status: number) => new HttpErrorResponse({ status });

describe('LoadState', () => {
  it('says that the page loads', async () => {
    const { page } = await render(undefined, true);
    expect(page.textContent).toContain('Loading…');
    expect(page.querySelector('h1')).toBeNull();
  });

  it('says that an address leads nowhere, and links to the start', async () => {
    const { page } = await render(status(404));
    expect(page.querySelector('h1')?.textContent).toBe('No climb found at this address');
    expect(page.querySelector('a')?.getAttribute('href')).toBe('/');
    expect(page.querySelector('button')).toBeNull();
  });

  it.each(['area', 'photo'] as const)('names the %s', async (what) => {
    const { page } = await render(status(404), false, what);
    expect(page.querySelector('h1')?.textContent).toBe(`No ${what} found at this address`);
  });

  it.each(['area', 'climb', 'photo'] as const)(
    'says in the app that the %s is not in the downloads',
    async (what) => {
      const { page, resource } = await render(status(0), false, what, true);
      expect(page.querySelector('h1')?.textContent).toBe(
        "Can't reach the server. This page is not in your downloads.",
      );
      expect(page.querySelector('a')?.getAttribute('href')).toBe('/downloads');
      page.querySelector('button')?.click();
      expect(resource.reload).toHaveBeenCalledOnce();
    },
  );

  it('says nothing about downloads at the start, for the map, after another error, and in a browser', async () => {
    for (const [error, what, isApp, text] of [
      [status(0), 'start', true, "Can't reach the server"],
      [status(0), 'map', true, "Can't reach the server"],
      [status(0), 'map', false, "Can't reach the server"],
      [status(500), 'climb', true, 'The server has a problem'],
      [status(0), 'climb', false, "Can't reach the server"],
    ] as const) {
      TestBed.resetTestingModule();
      const { page } = await render(error, false, what, isApp);
      expect(page.querySelector('h1')?.textContent).toBe(text);
      expect(page.querySelector('a')).toBeNull();
    }
  });

  // Angular reports a timeout and a lost network with the status 0.
  it.each([
    [status(0), "Can't reach the server"],
    [status(500), 'The server has a problem'],
    [status(503), 'The server has a problem'],
    [new Error('something else'), 'The server has a problem'],
  ])('offers to try again (%s)', async (error, text) => {
    const { page, resource, fixture } = await render(error);
    expect(page.querySelector('h1')?.textContent).toBe(text);
    page.querySelector('button')?.click();
    expect(resource.reload).toHaveBeenCalledOnce();

    // The old error is gone while it tries again.
    resource.isLoading.set(true);
    await fixture.whenStable();
    expect(page.textContent?.trim()).toBe('Loading…');
  });
});
