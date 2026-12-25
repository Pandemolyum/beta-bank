import { TestBed } from '@angular/core/testing';
import climbFile from '../../../../fixtures/api/climb.json';
import { SourceRecord } from '../core/api-types';
import { Sources } from './sources';

describe('Sources', () => {
  it('has the link, the license and the time of each record', async () => {
    const records: SourceRecord[] = climbFile.route.records;
    const fixture = TestBed.createComponent(Sources);
    fixture.componentRef.setInput('records', [
      ...records,
      { ...records[0], source: 'user/x', source_url: null },
    ]);
    await fixture.whenStable();
    const entries = [...(fixture.nativeElement as HTMLElement).querySelectorAll('li')];
    const links = entries.map((li) => li.querySelector('a'));
    expect(links.map((a) => a?.textContent)).toEqual([
      'OpenStreetMap relation 101',
      'OpenBeta climb',
      undefined,
    ]);
    expect(links.slice(0, 2).map((a) => [a?.getAttribute('href'), a?.target, a?.rel])).toEqual(
      records.map((record) => [record.source_url, '_blank', 'noopener']),
    );
    expect(entries[0].textContent).toContain('License ODbL-1.0, last sync ');
    expect(entries[1].textContent).toContain('License CC0-1.0, last sync ');
    // In the time of the device, so either day.
    expect(entries[0].textContent).toMatch(/(Dec 31, 2025|Jan 1, 2026), /);
    expect(entries[2].textContent).toContain('user');
  });
});
