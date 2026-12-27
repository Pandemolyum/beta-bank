import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { LoadState } from './load-state';

async function render(
  error: Error | undefined,
  isLoading = false,
  what: 'area' | 'climb' | 'photo' = 'climb',
) {
  TestBed.configureTestingModule({ providers: [provideRouter([])] });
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
