import { TestBed } from '@angular/core/testing';
import { NO_QUESTION, SearchQuestion } from '../core/search-question';
import { CONVERSION_PROVIDERS, choose, clean, loadBetaCore, tapButton, texts } from '../testing';
import { SearchFilters } from './search-filters';

const YDS = { system: 'yds', from: '5.9', to: '5.10a' };

async function render(change: Partial<SearchQuestion> = {}, isLoaded = true) {
  TestBed.configureTestingModule({ providers: CONVERSION_PROVIDERS });
  if (isLoaded) await loadBetaCore();
  const fixture = TestBed.createComponent(SearchFilters);
  // As the page: each new question comes back.
  const questions: SearchQuestion[] = [];
  const ask = async (question: SearchQuestion) => {
    fixture.componentRef.setInput('question', question);
    await fixture.whenStable();
  };
  fixture.componentInstance.question.subscribe((question) => questions.push(question));
  await ask({ ...NO_QUESTION, q: 'long', in: 'a1', ...change });
  const page = fixture.nativeElement as HTMLElement;
  const selects = () => [...page.querySelectorAll('select')];
  /** Chooses a grade in the select with this place, and gives the new question. */
  const grade = async (place: number, value: string) => {
    const select = selects()[place];
    select.value = value;
    select.dispatchEvent(new Event('change'));
    const question = questions.at(-1);
    if (!question) throw new Error('no question');
    await ask(question);
    return question;
  };
  const box = (name: string) => {
    const label = [...page.querySelectorAll('label')].find((label) => clean(label) === name);
    return label?.querySelector('input');
  };
  const tap = async (name: string) => {
    box(name)?.click();
    await ask(questions.at(-1) ?? NO_QUESTION);
    return questions.at(-1);
  };
  return { page, fixture, questions, ask, selects, grade, box, tap };
}

const summary = (page: HTMLElement) => clean(page.querySelector('summary'));

describe('SearchFilters', () => {
  it('says how many of the four are set', async () => {
    const { page, ask } = await render();
    expect(summary(page)).toBe('Filters');
    expect(page.querySelector('button')).toBeNull();
    await ask({ ...NO_QUESTION, types: ['sport', 'trad'], routes: YDS, topo: true });
    expect(summary(page)).toBe('Filters (3 set)');
  });

  it('chooses types and topos, and keeps the rest of the question', async () => {
    const { tap, box } = await render();
    expect(await tap('Trad')).toEqual({ ...NO_QUESTION, q: 'long', in: 'a1', types: ['trad'] });
    // In the order of the boxes.
    expect((await tap('Sport'))?.types).toEqual(['sport', 'trad']);
    expect(box('Sport')?.checked).toBe(true);
    expect((await tap('Trad'))?.types).toEqual(['sport']);
    expect(await tap('Has a topo')).toMatchObject({ topo: true, types: ['sport'] });
    expect((await tap('Has a topo'))?.topo).toBe(false);
  });

  it('has the grades of YDS and the V scale without a choice, and else the chosen ones', async () => {
    const { page, fixture, selects } = await render();
    const legends = () => texts(page.querySelectorAll('legend'));
    const options = (place: number) => texts(selects()[place].options);
    expect(legends()).toEqual(['Type', 'Routes YDS', 'Boulders V scale']);
    expect(options(0)).toEqual(['any', '5.8', '5.9', '5.10a', '5.10b', '5.11a', '5.12a']);
    await choose({ routeGrades: 'french', boulderGrades: 'font' });
    await fixture.whenStable();
    expect(legends()).toEqual(['Type', 'Routes French', 'Boulders Font']);
    expect(options(1)).toEqual(['any', '5b', '5c', '6a', '6a+', '7a+']);
    expect(options(2)).toEqual(['any', '5C', '5C+', '6A', '6A+']);
  });

  it('keeps the system of a filter that is set', async () => {
    const { page, fixture, selects, ask } = await render({ routes: YDS });
    await choose({ routeGrades: 'french' });
    await fixture.whenStable();
    expect(texts(page.querySelectorAll('legend'))[1]).toBe('Routes YDS');
    expect(selects().map(({ value }) => value)).toEqual(['5.9', '5.10a', '', '']);
    await ask(NO_QUESTION);
    expect(texts(page.querySelectorAll('legend'))[1]).toBe('Routes French');
  });

  it('opens and closes each end, and moves the end that was not changed', async () => {
    const { grade, selects } = await render();
    const range = (from: string | null, to: string | null) => ({ system: 'yds', from, to });
    expect((await grade(0, '5.9')).routes).toEqual(range('5.9', null));
    expect((await grade(1, '5.10b')).routes).toEqual(range('5.9', '5.10b'));
    // The hardest grade below the easiest, and the other way round.
    expect((await grade(1, '5.8')).routes).toEqual(range('5.8', '5.8'));
    expect(selects()[0].value).toBe('5.8');
    expect((await grade(0, '5.12a')).routes).toEqual(range('5.12a', '5.12a'));
    expect((await grade(0, '')).routes).toEqual(range(null, '5.12a'));
    expect((await grade(1, '')).routes).toBeNull();
    const { routes, boulders } = await grade(2, 'V3');
    expect(routes).toBeNull();
    expect(boulders).toEqual({ system: 'hueco', from: 'V3', to: null });
  });

  it('loses no change if the next one follows before the page is drawn', async () => {
    const { box, selects, questions } = await render();
    box('Sport')?.click();
    box('Trad')?.click();
    for (const [place, grade] of ['5.9', '5.10a'].entries()) {
      selects()[place].value = grade;
      selects()[place].dispatchEvent(new Event('change'));
    }
    expect(questions.at(-1)).toMatchObject({ types: ['sport', 'trad'], routes: YDS });
  });

  it('clears all filters, and keeps the text and the limit', async () => {
    const { page, questions } = await render({ routes: YDS, topo: true, types: ['ice'] });
    tapButton(page, 'Clear filters');
    expect(questions).toEqual([{ ...NO_QUESTION, q: 'long', in: 'a1' }]);
  });

  it('has no grades without beta-core', async () => {
    const { page, selects } = await render({}, false);
    expect(selects()).toEqual([]);
    expect(texts(page.querySelectorAll('legend'))).toEqual(['Type']);
  });
});
