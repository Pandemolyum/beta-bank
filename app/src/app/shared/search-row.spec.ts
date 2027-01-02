import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import searchFile from '../../../../fixtures/api/search.json';
import type { SearchAnswer, SearchEntry } from '../core/api-types';
import { CONVERSION_PROVIDERS, clean, texts } from '../testing';
import { SearchRow } from './search-row';

const { search }: SearchAnswer = searchFile;
const [area] = search.areas.items;
const [climb] = search.climbs.items;

async function render(entry: SearchEntry) {
  TestBed.configureTestingModule({ providers: [provideRouter([]), ...CONVERSION_PROVIDERS] });
  const fixture = TestBed.createComponent(SearchRow);
  fixture.componentRef.setInput('entry', entry);
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

const notes = (page: HTMLElement) => texts(page.querySelectorAll('.notes p'));

describe('SearchRow', () => {
  it('is the row of an area, and says where it is', async () => {
    const page = await render(area);
    expect(page.querySelector('a')?.getAttribute('href')).toBe(`/areas/${area.area?.id}`);
    expect(clean(page.querySelector('.row-name'))).toBe('Long Wall');
    expect(notes(page)).toEqual(['in Red River Gorge, Kentucky']);
  });

  it('is the row of a climb, with its marks and the hazard above it', async () => {
    const page = await render(climb);
    expect(page.querySelector('a')?.getAttribute('href')).toBe(`/climbs/${climb.climb?.id}`);
    expect(texts(page.querySelectorAll('.row app-mark'))).toContain('R');
    expect(notes(page)).toEqual(['in Made-up Wall, Long Wall', 'Hazard in this area']);
  });

  it('has the name that fits better', async () => {
    const [step] = climb.path;
    const path = [{ ...step, name: null }];
    const page = await render({
      ...climb,
      other_name: 'The Long',
      path,
      has_hazard_above: false,
    });
    expect(notes(page)).toEqual(['Also called: The Long', 'in Unnamed area']);
  });

  it('has nothing below it at the top', async () => {
    const page = await render({ ...area, path: [] });
    expect(page.querySelector('.notes')).toBeNull();
  });
});
