import { convertToParamMap } from '@angular/router';
import { STYLES } from '../shared/labels';
import { fakeBetaCore } from '../testing';
import {
  NO_QUESTION,
  SearchQuestion,
  TYPES,
  filterCount,
  isEmpty,
  readQuestion,
  toParams,
} from './search-question';

const AREA = '01a2cc73-dc2c-7fcb-bdff-2e236fe5bbcc';

const read = (params: Record<string, string | string[]>) =>
  readQuestion(convertToParamMap(params), fakeBetaCore().gradeSteps);

describe('SearchQuestion', () => {
  it('is the same after the address', () => {
    const questions: Partial<SearchQuestion>[] = [
      {},
      { q: 'Holé & Molé + 7a+' },
      { in: AREA },
      { types: ['sport', 'top_rope'], topo: true },
      { routes: { system: 'yds', from: '5.9', to: '5.10a' } },
      { routes: { system: 'french', from: null, to: '6a+' } },
      { boulders: { system: 'font', from: '6A', to: null } },
    ];
    for (const change of questions) {
      const question = { ...NO_QUESTION, ...change };
      const params = toParams(question);
      expect(read(params)).toEqual(question);
      // Also as a text, as the server and the package get it.
      const text = new URLSearchParams(params).toString();
      expect(read(Object.fromEntries(new URLSearchParams(text)))).toEqual(question);
    }
    expect(toParams(NO_QUESTION)).toEqual({});
    expect(toParams({ ...NO_QUESTION, routes: { system: 'yds', from: null, to: '5.9' } })).toEqual({
      routes: 'yds::5.9',
    });
  });

  it('drops what it can not read', () => {
    for (const params of [
      { in: 'x' },
      { in: `${AREA}0` },
      { types: 'sprot' },
      { topo: '1' },
      { routes: 'yds:5.99:' },
      { routes: 'yds::' },
      { routes: 'yds:5.9' },
      { routes: 'yds:5.9:5.10a:5.11a' },
      { routes: 'yds:5.10a:5.9' },
      { routes: 'hueco:V3:' },
      { routes: 'saxon:VI:' },
      { boulders: 'yds:5.9:' },
      { other: 'x' },
    ] as Record<string, string>[]) {
      expect(read(params), JSON.stringify(params)).toEqual(NO_QUESTION);
    }
    expect(read({ types: 'sprot,trad,sport' }).types).toEqual(['sport', 'trad']);
    expect(read({ q: 'x'.repeat(101) }).q).toHaveLength(100);
    expect(read({ in: AREA.toUpperCase() }).in).toBe(AREA);
    // Without the package, nobody knows the grades.
    const params = convertToParamMap({ routes: 'yds:5.9:' });
    expect(readQuestion(params, () => []).routes).toBeNull();
  });

  it('uses the first of two values', () => {
    expect(read({ q: ['one', 'two'], topo: ['false', 'true'] })).toEqual({
      ...NO_QUESTION,
      q: 'one',
    });
  });

  it('is empty without a letter, a digit and a filter', () => {
    for (const q of ['', ' ', '???', '’ &-']) {
      expect(isEmpty({ ...NO_QUESTION, q })).toBe(true);
    }
    expect(isEmpty({ ...NO_QUESTION, in: AREA })).toBe(true);
    for (const q of ['a', '7', 'é', '北']) {
      expect(isEmpty({ ...NO_QUESTION, q })).toBe(false);
    }
    expect(isEmpty({ ...NO_QUESTION, topo: true })).toBe(false);
    expect(isEmpty({ ...NO_QUESTION, types: ['ice'] })).toBe(false);
    const range = { system: 'yds', from: '5.9', to: null };
    expect(filterCount({ ...NO_QUESTION, routes: range, types: ['ice', 'aid'] })).toBe(2);
  });

  it('knows each type that has a name', () => {
    expect([...TYPES].sort()).toEqual([...STYLES.keys()].sort());
  });
});
