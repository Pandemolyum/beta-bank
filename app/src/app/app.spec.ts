import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import { App } from './app';
import { BetaCore, BetaCoreState } from './core/beta-core';

async function render(state: BetaCoreState) {
  TestBed.configureTestingModule({
    providers: [provideRouter([]), { provide: BetaCore, useValue: { state: signal(state) } }],
  });
  const fixture = TestBed.createComponent(App);
  await fixture.whenStable();
  const page = fixture.nativeElement as HTMLElement;
  return (id: string) => page.querySelector(`[data-testid="${id}"]`)?.textContent;
}

describe('App', () => {
  it('shows the version and commit when beta-core is ready', async () => {
    const text = await render({ status: 'ready', version: '1.2.3', commit: 'abc123' });
    expect(text('core-version')).toBe('1.2.3');
    expect(text('core-commit')).toBe('abc123');
    expect(text('core-error')).toBeUndefined();
  });

  it('shows the error when beta-core failed to load', async () => {
    const text = await render({ status: 'failed', message: 'no network' });
    expect(text('core-error')).toBe('no network');
    expect(text('core-version')).toBeUndefined();
  });

  it('has a link to the start on every page', async () => {
    await render({ status: 'failed', message: 'no network' });
    const link = document.querySelector('header a');
    expect(link?.textContent).toBe('Beta Bank');
    expect(link?.getAttribute('href')).toBe('/');
  });

  it('has a link to the settings on every page', async () => {
    await render({ status: 'failed', message: 'no network' });
    const link = document.querySelector('header a:last-child');
    expect(link?.textContent).toBe('Settings');
    expect(link?.getAttribute('href')).toBe('/settings');
  });
});
