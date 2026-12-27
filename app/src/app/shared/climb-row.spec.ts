import { Component } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import photoFile from '../../../../fixtures/api/photo.json';
import { ClimbSummary } from '../core/api-types';
import { CONVERSION_PROVIDERS, texts, visibleText } from '../testing';
import { ClimbRow } from './climb-row';

const long: ClimbSummary = photoFile.photo.lines[0].climb;

@Component({
  imports: [ClimbRow],
  template: `<app-climb-row [climb]="climb"><span>Another mark</span></app-climb-row>`,
})
class Host {
  readonly climb = long;
}

// The tests of the area page check each part of a row.
describe('ClimbRow', () => {
  it('leads to the climb, and has further marks after its own', async () => {
    TestBed.configureTestingModule({ providers: [provideRouter([]), ...CONVERSION_PROVIDERS] });
    const fixture = TestBed.createComponent(Host);
    await fixture.whenStable();
    const page = fixture.nativeElement as HTMLElement;
    expect(page.querySelector('a.row')?.getAttribute('href')).toBe(`/climbs/${long.id}`);
    expect(page.querySelector('.row-name')?.textContent).toBe('Long');
    expect(visibleText(page.querySelector('.grade'))).toBe('5.7 +');
    const details = texts(page.querySelectorAll('.row-details > *'));
    expect(details).toEqual(['R', 'Sport', 'May be closed', 'Hazard', 'Another mark']);
  });
});
