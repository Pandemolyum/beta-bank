import { TestBed } from '@angular/core/testing';
import areasFile from '../../../../fixtures/api/areas.json';
import { Attribution } from './attribution';

describe('Attribution', () => {
  it('links to both sources and to the license', async () => {
    const fixture = TestBed.createComponent(Attribution);
    fixture.componentRef.setInput('answer', areasFile);
    await fixture.whenStable();
    const page = fixture.nativeElement as HTMLElement;
    const links = [...page.querySelectorAll('a')].map((a) => [a.textContent, a.href, a.rel]);
    expect(links).toEqual([
      ['© OpenStreetMap contributors', 'https://www.openstreetmap.org/copyright', 'noopener'],
      ['OpenBeta', 'https://openbeta.io/', 'noopener'],
      ['ODbL-1.0', 'https://opendatacommons.org/licenses/odbl/1-0/', 'noopener'],
    ]);
  });
});
