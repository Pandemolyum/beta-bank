import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import type { Crag } from '../map/map-data';
import { clean, fakeCrag } from '../testing';
import { CragRow } from './crag-row';

async function render(change: Partial<Crag>) {
  TestBed.configureTestingModule({ providers: [provideRouter([])] });
  const fixture = TestBed.createComponent(CragRow);
  const crag: Crag = { ...fakeCrag('a1'), downloadedAt: null, hasNewHazard: false, ...change };
  fixture.componentRef.setInput('crag', crag);
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

const links = (page: HTMLElement) =>
  [...page.querySelectorAll('a')].map((link) => link.getAttribute('href'));

describe('CragRow', () => {
  it('is the row of an area', async () => {
    const page = await render({ has_hazards: true });
    expect(clean(page)).toBe('Crag a1 3 climbs Hazard');
    expect(links(page)).toEqual(['/areas/a1']);
  });

  it('says that the sources disagree about the position', async () => {
    const page = await render({ places_apart: 685 });
    expect(clean(page.querySelector('.notes'))).toBe(
      'The sources disagree by 685 m about this position.',
    );
  });

  it('has the date of its download, and says if there is a new hazard', async () => {
    const downloadedAt = new Date().toISOString();
    const page = await render({ downloadedAt, hasNewHazard: true });
    expect(clean(page.querySelector('.notes'))).toMatch(
      /^New hazard since your download\. Update it\. From your download of \d/,
    );
    expect(links(page)).toEqual(['/areas/a1', '/downloads', '/downloads']);
  });

  it('warns about an old download', async () => {
    const downloadedAt = new Date(Date.now() - 31 * 24 * 60 * 60 * 1000).toISOString();
    const page = await render({ downloadedAt });
    expect(clean(page.querySelector('app-mark'))).toContain('This download is 31 days old.');
  });
});
