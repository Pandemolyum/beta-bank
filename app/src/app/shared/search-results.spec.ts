import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import searchFile from '../../../../fixtures/api/search.json';
import type { SearchAnswer, SearchList } from '../core/api-types';
import { CONVERSION_PROVIDERS, clean, fakeSearchAnswer, tapButton, texts } from '../testing';
import { SearchResults, countOf } from './search-results';

const answer: SearchAnswer = searchFile;
const [climb] = answer.search.climbs.items;

/** A list as the server sends it: with at most 100 entries. */
function many(count: number): SearchList {
  const items = Array.from({ length: Math.min(count, 100) }, (_, number) => ({
    ...climb,
    climb: climb.climb && { ...climb.climb, id: `c${number}`, name: `Climb ${number}` },
  }));
  return { count, items };
}

async function render(search: Partial<SearchAnswer['search']>, inputs: object = {}) {
  TestBed.configureTestingModule({ providers: [provideRouter([]), ...CONVERSION_PROVIDERS] });
  const fixture = TestBed.createComponent(SearchResults);
  const set = async (inputs: object) => {
    for (const [name, value] of Object.entries(inputs)) fixture.componentRef.setInput(name, value);
    await fixture.whenStable();
  };
  await set({ answer: fakeSearchAnswer(search), ...inputs });
  const opened = vi.fn<(list: string) => void>();
  fixture.componentInstance.opened.subscribe(opened);
  return { page: fixture.nativeElement as HTMLElement, opened, set };
}

const rows = (page: HTMLElement) => page.querySelectorAll('app-search-row').length;
const button = (page: HTMLElement) => clean(page.querySelector('button'));
const end = (page: HTMLElement) => clean(page.querySelector('.end.muted'));

describe('SearchResults', () => {
  it('has the lists in their order, and leaves out empty ones', async () => {
    const one = many(1);
    const { areas } = answer.search;
    const all = { unclear: one, similar: one, climbs: one, areas };
    const { page, set } = await render(all);
    const titles = ['Areas (1)', 'Climbs (1)', 'Similar names (1)', 'Unclear grade or type (1)'];
    expect(texts(page.querySelectorAll('h2'))).toEqual(titles);
    await set({ isInBlock: true });
    expect(page.querySelector('h2')).toBeNull();
    expect(texts(page.querySelectorAll('h3'))).toEqual(titles);
    await set({ answer });
    expect(texts(page.querySelectorAll('h3'))).toEqual(titles.slice(0, 2));
    expect(countOf(answer)).toBe(2);
  });

  it('says that there are no results', async () => {
    const { page } = await render({});
    expect(clean(page)).toBe('No results');
  });

  it.each([
    [3, 3, '', ''],
    [4, 3, 'Show all 4', ''],
    [100, 3, 'Show all 100', ''],
    [101, 3, 'Show the first 100', ''],
  ])('shows the first of %i similar names', async (count, shown, text, last) => {
    for (const list of ['similar', 'unclear']) {
      TestBed.resetTestingModule();
      const { page, opened, set } = await render({ [list]: many(count) });
      expect(rows(page)).toBe(shown);
      expect(button(page)).toBe(text);
      if (!text) continue;
      expect(end(page)).toBe(last);
      tapButton(page, text);
      expect(opened).toHaveBeenCalledExactlyOnceWith(list);
      await set({ open: [list] });
      expect(rows(page)).toBe(Math.min(count, 100));
      expect(page.querySelector('button')).toBeNull();
      const rest = 'The first 100 of 101. Add a filter, or search in a smaller area.';
      expect(end(page)).toBe(count > 100 ? rest : '');
      // The button is gone, and the focus stays at the list.
      expect(document.activeElement?.tagName).not.toBe('BODY');
    }
  });

  it('shows all climbs that were sent, and says if there are more', async () => {
    const { page, set } = await render({ climbs: many(100) });
    expect([rows(page), button(page), end(page)]).toEqual([100, '', '']);
    await set({ answer: fakeSearchAnswer({ climbs: many(914) }) });
    expect(clean(page.querySelector('h2'))).toBe('Climbs (914)');
    expect(end(page)).toBe('The first 100 of 914. Add a filter, or search in a smaller area.');
  });
});
