import { Location } from '@angular/common';
import { HttpTestingController } from '@angular/common/http/testing';
import { Component, signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import searchFile from '../../../../fixtures/api/search.json';
import type { SearchAnswer, SearchList } from '../core/api-types';
import { SearchedDownloads } from '../core/downloads';
import { NO_QUESTION, SearchQuestion } from '../core/search-question';
import {
  CONVERSION_PROVIDERS,
  FakeDownloads,
  SERVER_PROVIDERS,
  clean,
  fakeSearchAnswer,
  loadBetaCore,
  provideBrowserParts,
  tapButton,
  texts,
} from '../testing';
import { SearchPage } from './search';

const SEARCH = 'http://127.0.0.1:3000/v1/search?';
const AREA = '01a2cc73-dc2c-7fcb-bdff-2e236fe5bbcc';
const DAY = 24 * 60 * 60 * 1000;

const answer: SearchAnswer = searchFile;
const [climb] = answer.search.climbs.items;

const OFFLINE = "Can't reach the server.";
const DOWNLOADS = 'In your downloads';
const SERVER = 'Outside your downloaded areas';

/** A list with these names. */
const named = (...names: string[]): SearchList => ({
  count: names.length,
  items: names.map((name) => ({
    ...climb,
    climb: climb.climb && { ...climb.climb, id: `c-${name}`, name },
  })),
});

const withClimbs = (...names: string[]) => fakeSearchAnswer({ climbs: named(...names) });
const inArea = (name: string | null, search: Partial<SearchAnswer['search']> = {}) =>
  fakeSearchAnswer({ in_area: { id: AREA, name }, ...search });

/** What the downloads find, from Kentucky. */
const searched = (change: Partial<SearchedDownloads> = {}): SearchedDownloads => ({
  answer: withClimbs('On the phone'),
  downloadedAt: new Date(Date.now() - DAY).toISOString(),
  areas: ['ky'],
  isComplete: false,
  unreadable: [],
  hasFailed: false,
  ...change,
});

@Component({ template: '<h1>Elsewhere</h1>' })
class Elsewhere {}

type Found = ReturnType<FakeDownloads['search']>;

async function open(
  address = '/search',
  find: (question: SearchQuestion) => Found = () => null,
  isApp = true,
) {
  provideBrowserParts();
  const downloads = new FakeDownloads(isApp);
  downloads.search.mockImplementation(find);
  const routes = [
    { path: 'search', component: SearchPage },
    { path: '**', component: Elsewhere },
  ];
  TestBed.configureTestingModule({
    providers: [
      provideRouter(routes),
      ...SERVER_PROVIDERS,
      ...CONVERSION_PROVIDERS,
      downloads.provider,
    ],
  });
  await loadBetaCore();
  const harness = await RouterTestingHarness.create();
  const router = TestBed.inject(Router);
  // For the back button.
  router.setUpLocationChangeListener();
  /** The promises of the downloads and of the router. `whenStable` would wait for the server. */
  const settle = async () => {
    for (let turn = 0; turn < 4; turn++) {
      TestBed.tick();
      await vi.advanceTimersByTimeAsync(0);
    }
  };
  await router.navigateByUrl(address);
  await settle();
  const http = TestBed.inject(HttpTestingController);
  const page = () => harness.routeNativeElement as HTMLElement;
  const field = () => page().querySelector<HTMLInputElement>('input[type="search"]');
  return {
    downloads,
    router,
    http,
    page,
    field,
    settle,
    location: TestBed.inject(Location),
    /** A key, and the time after it. */
    type: async (text: string, pause = 250) => {
      const input = field();
      if (!input) throw new Error('no field');
      input.focus();
      input.value = text;
      input.dispatchEvent(new Event('input'));
      await settle();
      await vi.advanceTimersByTimeAsync(pause);
      await settle();
    },
    asked: () => http.match(() => true),
    /** Answers the only open request. */
    reply: async (question: string, answer: SearchAnswer) => {
      http.expectOne(SEARCH + question).flush(answer);
      await settle();
    },
    fail: async (question: string, status?: number) => {
      const request = http.expectOne(SEARCH + question);
      if (status) request.flush({ error: 'x' }, { status, statusText: 'x' });
      else request.error(new ProgressEvent('error'));
      await settle();
    },
    headings: () => texts(page().querySelectorAll('h2')),
    notes: () => texts(page().querySelectorAll('.note')),
    names: () => texts(page().querySelectorAll('.row-name')),
    spoken: () => clean(page().querySelector('.visually-hidden[role="status"]')),
    tap: async (name: string) => {
      tapButton(page(), name);
      await settle();
    },
  };
}

describe('SearchPage', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    TestBed.inject(HttpTestingController).verify();
    vi.useRealTimers();
  });

  describe('the whole page', () => {
    it('reads the downloads and asks nobody as long as nothing is asked', async () => {
      const { downloads, notes, headings, page } = await open('/search', () => searched());
      expect(downloads.search).toHaveBeenCalledExactlyOnceWith(NO_QUESTION);
      expect(notes()).toEqual(['Type a name, or choose a filter.']);
      expect(headings()).toEqual([]);
      expect(clean(page().querySelector('h1'))).toBe('Search');
      expect(document.title).toBe('Search · Beta Bank');
    });

    it('asks nobody with only a limit, and names it', async () => {
      const { notes, page } = await open(`/search?in=${AREA}`, () =>
        searched({ answer: inArea('Kentucky'), isComplete: true }),
      );
      expect(notes()).toEqual(['Type a name, or choose a filter.']);
      expect(clean(page().querySelector('.limit'))).toBe('In Kentucky Search everywhere');
      // The name comes from open data.
      expect(clean(page().querySelector('app-attribution'))).toContain('OpenStreetMap');
    });

    it.each([true, false])(
      'has only the results of the server without downloads',
      async (isApp) => {
        const { headings, reply, names, spoken, page } = await open(
          '/search?q=long',
          () => null,
          isApp,
        );
        await reply('q=long', answer);
        expect(headings()).toEqual(['Areas (1)', 'Climbs (1)']);
        expect(names()).toEqual(['Long Wall', 'Long']);
        expect(spoken()).toBe('2 results');
        expect(clean(page().querySelector('app-attribution'))).toContain('OpenStreetMap');
        expect(page().querySelector('app-download-note')).toBeNull();
      },
    );

    it('has both blocks, first that of the downloads', async () => {
      const { headings, reply, names, spoken, page, notes } = await open('/search?q=x', () =>
        searched(),
      );
      expect(headings()).toEqual([DOWNLOADS, SERVER]);
      expect(names()).toEqual(['On the phone']);
      expect(notes()).toEqual(['Searching the server…']);
      const before = page().querySelector('app-search-results');
      await reply('q=x&without=ky', withClimbs('Elsewhere', 'Far away'));
      // The block of the downloads does not change.
      expect(page().querySelector('app-search-results')).toBe(before);
      expect(names()).toEqual(['On the phone', 'Elsewhere', 'Far away']);
      expect(texts(page().querySelectorAll('h3'))).toEqual(['Climbs (1)', 'Climbs (2)']);
      expect(spoken()).toBe(`${DOWNLOADS}: 1 result. ${SERVER}: 2 results`);
      expect(clean(page())).toContain('New climbs in these areas appear after an update.');
      expect(clean(page().querySelector('app-download-note'))).toMatch(/^From your download of/);
    });

    it('asks no server if the limit is completely in a download', async () => {
      const found = inArea('Red River Gorge', { climbs: named('Long') });
      const { headings, names, notes, spoken } = await open(`/search?q=x&in=${AREA}`, () =>
        searched({ answer: found, isComplete: true }),
      );
      expect(headings()).toEqual(['Climbs (1)']);
      expect(names()).toEqual(['Long']);
      expect(notes()).toEqual([]);
      expect(spoken()).toBe('1 result');
    });

    it('has the results of the downloads and the problem if the server does not answer', async () => {
      const { fail, names, notes, tap, reply, headings } = await open('/search?q=x', () =>
        searched(),
      );
      await fail('q=x&without=ky');
      expect(headings()).toEqual([DOWNLOADS, SERVER]);
      expect(names()).toEqual(['On the phone']);
      expect(notes()).toEqual([OFFLINE]);
      await tap('Try again');
      expect(notes()).toEqual(['Searching the server…']);
      await reply('q=x&without=ky', fakeSearchAnswer());
      expect(notes()).toEqual([]);
    });

    it('says if the server has a problem', async () => {
      const { fail, notes } = await open('/search?q=x');
      await fail('q=x', 500);
      expect(notes()).toEqual(['The server has a problem.']);
    });

    it('asks the server for everything if the downloads do not know the area', async () => {
      // It can have a new ID on the server, which would then leave out all of it.
      const { reply, names, headings } = await open(`/search?q=x&in=${AREA}`, () =>
        searched({ answer: fakeSearchAnswer() }),
      );
      await reply(`q=x&in=${AREA}`, inArea('Kentucky', { climbs: named('New ID') }));
      expect(names()).toEqual(['New ID']);
      // The results can be in a downloaded area.
      expect(headings()).toEqual(['Climbs (1)']);
    });

    it('says that nobody knows the area of the limit', async () => {
      const { reply, notes, page, tap, router } = await open(`/search?q=x&in=${AREA}`, () =>
        searched({ answer: fakeSearchAnswer() }),
      );
      await reply(`q=x&in=${AREA}`, fakeSearchAnswer());
      expect(notes()).toEqual(['This area was not found.']);
      expect(clean(page().querySelector('.limit'))).toBe('Search everywhere');
      await tap('Search everywhere');
      expect(router.url).toBe('/search?q=x');
      await reply('q=x&without=ky', answer);
    });

    it('has only the problem if the downloads do not know the area', async () => {
      const { fail, notes, headings } = await open(`/search?q=x&in=${AREA}`, () =>
        searched({ answer: fakeSearchAnswer() }),
      );
      await fail(`q=x&in=${AREA}`);
      expect(notes()).toEqual([OFFLINE]);
      expect(headings()).toEqual([]);
    });
  });

  describe('the block of the downloads', () => {
    it('says that the index is made', async () => {
      let finish: (found: SearchedDownloads) => void = () => undefined;
      const found = new Promise<SearchedDownloads>((resolve) => (finish = resolve));
      const { notes, headings, settle, names, reply } = await open('/search?q=x', () => found);
      // The server is not asked before, because nobody knows what it can leave out.
      expect(notes()).toEqual(['Loading…', 'Searching the server…']);
      expect(headings()).toEqual([DOWNLOADS, SERVER]);
      finish(searched());
      await settle();
      expect(names()).toEqual(['On the phone']);
      await reply('q=x&without=ky', fakeSearchAnswer());
    });

    it('does not promise an answer of the server before it knows that one is needed', async () => {
      const { notes, headings } = await open(
        `/search?q=x&in=${AREA}`,
        () => new Promise(() => undefined),
      );
      expect(notes()).toEqual(['Loading…']);
      expect(headings()).toEqual([]);
    });

    it('names what can not be searched, and shows the results of the others', async () => {
      const { notes, names, page, asked } = await open('/search?q=x', () =>
        searched({ unreadable: ['Kentucky', null] }),
      );
      expect(notes().slice(0, 2)).toEqual([
        "Kentucky can't be searched. Update it.",
        "Unknown area can't be searched. Update it.",
      ]);
      const link = page().querySelector('.note a');
      expect(link?.getAttribute('href')).toBe('/downloads');
      expect(names()).toEqual(['On the phone']);
      asked();
    });

    it('says that no download can be searched', async () => {
      const failed = { answer: null, downloadedAt: null, areas: [], hasFailed: true };
      const { notes, reply, page } = await open('/search?q=x', () => searched(failed));
      expect(notes()[0]).toBe("Your downloads can't be searched. Start the app again.");
      expect(page().querySelector('app-download-note')).toBeNull();
      // The server is asked for everything.
      await reply('q=x', answer);
    });

    it('warns if the oldest download that counts is old', async () => {
      const downloadedAt = new Date(Date.now() - 31 * DAY).toISOString();
      const { page, asked } = await open('/search?q=x', () => searched({ downloadedAt }));
      const note = clean(page().querySelector('app-download-note app-mark'));
      expect(note).toContain('This download is 31 days old.');
      asked();
    });

    it('asks again if the list of downloads changes', async () => {
      const list = signal(0);
      const { downloads, settle, names, asked } = await open('/search?q=x', () =>
        searched({ answer: withClimbs(`State ${list()}`) }),
      );
      expect(asked()).toHaveLength(1);
      list.set(1);
      await settle();
      expect(names()).toEqual(['State 1']);
      expect(downloads.search).toHaveBeenCalledTimes(2);
      // The server has the same question.
      expect(asked()).toHaveLength(0);
    });
  });

  describe('typing', () => {
    it('searches the downloads with each key, and the server after a pause', async () => {
      const { type, downloads, router, asked, names, notes } = await open('/search', (question) =>
        searched({ answer: withClimbs(`Found ${question.q}`) }),
      );
      await type('l', 100);
      await type('lo', 100);
      expect(names()).toEqual(['Found lo']);
      expect(notes()).toEqual(['Searching the server…']);
      await type('lon', 249);
      expect(asked()).toHaveLength(0);
      expect(router.url).toBe('/search');
      await vi.advanceTimersByTimeAsync(1);
      await type('lon', 0);
      expect(router.url).toBe('/search?q=lon');
      expect(asked().map(({ request }) => request.url)).toEqual([`${SEARCH}q=lon&without=ky`]);
      const questions = downloads.search.mock.calls.map(([{ q }]) => q);
      expect(new Set(questions)).toEqual(new Set(['', 'l', 'lo', 'lon']));
    });

    it('does not show an old answer after a new key', async () => {
      const { type, reply, names, http, settle } = await open();
      await type('one');
      await reply('q=one', withClimbs('One'));
      expect(names()).toEqual(['One']);
      await type('two', 0);
      expect(names()).toEqual([]);
      await vi.advanceTimersByTimeAsync(250);
      await settle();
      const old = http.expectOne(`${SEARCH}q=two`);
      await type('three');
      expect(old.cancelled).toBe(true);
      await reply('q=three', withClimbs('Three'));
      expect(names()).toEqual(['Three']);
    });

    it('keeps the height of the last results while the server is asked', async () => {
      const { type, reply, page } = await open();
      const height = () => page().querySelector<HTMLElement>('section > div')?.style.minHeight;
      await type('one');
      expect(height()).toBe('');
      await reply('q=one', withClimbs('One'));
      expect(height()).toBe('');
      await type('two', 100);
      expect(height()).toBe('300px');
      await type('two');
      expect(height()).toBe('300px');
      await reply('q=two', withClimbs('Two'));
      expect(height()).toBe('');
    });

    it('uses an answer of the downloads only for its own question', async () => {
      const waiting = new Map<string, (found: SearchedDownloads) => void>();
      const { type, settle, names, asked } = await open(
        '/search',
        ({ q }) => new Promise((resolve) => waiting.set(q, resolve)),
      );
      await type('one', 0);
      await type('two', 0);
      waiting.get('two')?.(searched({ answer: withClimbs('Two') }));
      await settle();
      waiting.get('one')?.(searched({ answer: withClimbs('One') }));
      await settle();
      expect(names()).toEqual(['Two']);
      asked();
    });

    it('asks the server only once if a key is taken back', async () => {
      const { type, reply, asked, names } = await open();
      await type('one');
      await reply('q=one', withClimbs('One'));
      await type('one ', 100);
      await type('one');
      expect(asked()).toHaveLength(0);
      expect(names()).toEqual(['One']);
    });

    it('reads the counts only after a pause', async () => {
      const { type, spoken, reply } = await open('/search', ({ q }) =>
        searched({ answer: withClimbs(...q) }),
      );
      await type('abc');
      expect(spoken()).toBe(`${DOWNLOADS}: 3 results`);
      await reply('q=abc&without=ky', fakeSearchAnswer());
      expect(spoken()).toBe(`${DOWNLOADS}: 3 results. ${SERVER}: No results`);
      await type('ab', 100);
      expect(spoken()).toBe(`${DOWNLOADS}: 3 results. ${SERVER}: No results`);
      await vi.advanceTimersByTimeAsync(150);
      await type('ab');
      expect(spoken()).toBe(`${DOWNLOADS}: 2 results`);
      await reply('q=ab&without=ky', fakeSearchAnswer());
    });

    it('keeps the focus in the field if the server has a problem', async () => {
      const { type, fail, field, page } = await open();
      await type('long');
      await fail('q=long');
      expect(document.activeElement).toBe(field());
      expect(page().querySelectorAll('h1')).toHaveLength(1);
      // Enter closes the keyboard.
      field()?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
      expect(document.activeElement).not.toBe(field());
    });
  });

  describe('the address', () => {
    it('follows a filter at once, without scrolling', async () => {
      const { router, settle, page, reply, field } = await open(`/search?q=long&in=${AREA}`);
      await reply(`q=long&in=${AREA}`, inArea('Kentucky'));
      const navigate = vi.spyOn(router, 'navigate');
      [...page().querySelectorAll('input')].find(({ type }) => type === 'checkbox')?.click();
      await settle();
      expect(router.url).toBe(`/search?q=long&in=${AREA}&types=sport`);
      const [, extras] = navigate.mock.calls[0];
      expect(extras).toMatchObject({ replaceUrl: true, scroll: 'manual' });
      expect(field()?.value).toBe('long');
      await reply(`q=long&in=${AREA}&types=sport`, inArea('Kentucky'));
    });

    it('has the newest text if a result is tapped right after a key', async () => {
      const { type, page, location, settle, router, asked, field } = await open(
        '/search?q=lo',
        () => searched(),
      );
      await type('long', 100);
      expect(location.path()).toBe('/search?q=lo');
      expect(asked()).toHaveLength(1);
      page().querySelector<HTMLElement>('a.row')?.click();
      await settle();
      expect(router.url).toBe('/climbs/c-On%20the%20phone');
      await vi.advanceTimersByTimeAsync(250);
      expect(asked()).toHaveLength(0);
      location.back();
      await settle();
      expect(router.url).toBe('/search?q=long');
      expect(field()?.value).toBe('long');
      asked();
    });

    it('is read again if somebody else changes it', async () => {
      const { router, settle, field, notes, reply, location } = await open('/search?q=long');
      await reply('q=long', answer);
      // As the link in the header.
      await router.navigateByUrl('/search');
      await settle();
      expect(field()?.value).toBe('');
      expect(notes()).toEqual(['Type a name, or choose a filter.']);
      location.back();
      await settle();
      expect(field()?.value).toBe('long');
    });

    it('drops what it can not read', async () => {
      const { reply, field } = await open('/search?q=long&types=sprot&routes=yds:5.99:&in=x');
      await reply('q=long', answer);
      expect(field()?.value).toBe('long');
    });
  });

  describe('the open lists', () => {
    const similar = { similar: named('a', 'b', 'c', 'd') };

    it('are open again after going back, each in its block', async () => {
      const { tap, names, reply, page, settle, location } = await open('/search?q=x', () =>
        searched({ answer: fakeSearchAnswer(similar) }),
      );
      await reply('q=x&without=ky', fakeSearchAnswer(similar));
      expect(names()).toHaveLength(6);
      await tap('Show all 4');
      expect(names()).toHaveLength(7);
      page().querySelector<HTMLElement>('a.row')?.click();
      await settle();
      location.back();
      await settle();
      expect(names()).toEqual(['a', 'b', 'c', 'd', 'a', 'b', 'c']);
    });

    it('are open again if the address follows after the tap', async () => {
      const { tap, names, type, page, settle, location, asked } = await open('/search?q=x', () =>
        searched({ answer: fakeSearchAnswer(similar) }),
      );
      await type('y', 100);
      await tap('Show all 4');
      await vi.advanceTimersByTimeAsync(250);
      await settle();
      expect(location.path()).toBe('/search?q=y');
      expect(names()).toHaveLength(4);
      page().querySelector<HTMLElement>('a.row')?.click();
      await settle();
      location.back();
      await settle();
      expect(names()).toHaveLength(4);
      asked();
    });

    it('are closed after going back if the question was new', async () => {
      const { tap, names, type, page, settle, location, asked } = await open('/search?q=x', () =>
        searched({ answer: fakeSearchAnswer(similar) }),
      );
      await tap('Show all 4');
      await type('y', 100);
      expect(names()).toHaveLength(3);
      page().querySelector<HTMLElement>('a.row')?.click();
      await settle();
      location.back();
      await settle();
      expect(location.path()).toBe('/search?q=y');
      expect(names()).toHaveLength(3);
      asked();
    });

    it('close with a new question', async () => {
      const { tap, names, type, asked } = await open('/search?q=x', () =>
        searched({ answer: fakeSearchAnswer(similar) }),
      );
      await tap('Show all 4');
      expect(names()).toHaveLength(4);
      await type('y');
      expect(names()).toHaveLength(3);
      asked();
    });
  });
});
