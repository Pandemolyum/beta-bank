import { HttpErrorResponse, HttpEventType } from '@angular/common/http';
import { HttpTestingController } from '@angular/common/http/testing';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { Observable, TimeoutError } from 'rxjs';
import areasFile from '../../../../fixtures/api/areas.json';
import climbFile from '../../../../fixtures/api/climb.json';
import cragFile from '../../../../fixtures/api/crag.json';
import longWallFile from '../../../../fixtures/api/long-wall.json';
import mapAnswerFile from '../../../../fixtures/api/map.json';
import photoFile from '../../../../fixtures/api/photo.json';
import regionFile from '../../../../fixtures/api/region.json';
import searchFile from '../../../../fixtures/api/search.json';
import searchFilterFile from '../../../../fixtures/api/search-filter.json';
import {
  AreaAnswer,
  AreasAnswer,
  ClimbAnswer,
  MapAnswer,
  PhotoAnswer,
  SearchAnswer,
} from './api-types';
import { SERVER_PROVIDERS } from '../testing';
import { NO_QUESTION, SearchQuestion } from './search-question';
import { Server, isNoAnswer } from './server';

// The compiler checks that each file has the fields of its type.
const areas: AreasAnswer = areasFile;
const areaAnswers: AreaAnswer[] = [regionFile, longWallFile, cragFile];
const climb: ClimbAnswer = climbFile;
const photo: PhotoAnswer = photoFile;
const mapFile: MapAnswer = mapAnswerFile;
const searches: SearchAnswer[] = [searchFile, searchFilterFile];

const URL = 'http://127.0.0.1:3000/v1';

describe('Server', () => {
  let http: HttpTestingController;

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'] });
    TestBed.configureTestingModule({
      providers: SERVER_PROVIDERS,
    });
    http = TestBed.inject(HttpTestingController);
  });

  afterEach(() => {
    http.verify();
    vi.useRealTimers();
  });

  /** What a new page does. */
  function open(id: string) {
    const resource = TestBed.runInInjectionContext(() => TestBed.inject(Server).area(signal(id)));
    TestBed.tick();
    return resource;
  }

  it('searches only if there is a question, and keeps the answer', async () => {
    const asked = signal<{ question: SearchQuestion; without: string[] } | undefined>(undefined);
    const search = () => TestBed.runInInjectionContext(() => TestBed.inject(Server).search(asked));
    const found = search();
    TestBed.tick();
    http.expectNone(() => true);
    asked.set({ question: { ...NO_QUESTION, q: 'long & 7a+', topo: true }, without: [] });
    TestBed.tick();
    const request = http.expectOne(`${URL}/search?q=long+%26+7a%2B&topo=true`);
    expect(request.request.timeout).toBe(10_000);
    request.flush(searches[0]);
    await vi.waitFor(() => expect(found.value()).toEqual(searches[0]));

    // The back button asks the same again.
    const again = search();
    TestBed.tick();
    http.expectNone(() => true);
    await vi.waitFor(() => expect(again.value()).toEqual(searches[0]));

    asked.set({ question: { ...NO_QUESTION, q: 'x' }, without: ['a1', 'a2'] });
    TestBed.tick();
    // Nothing older while it loads.
    expect(found.value()).toBeUndefined();
    http
      .match(`${URL}/search?q=x&without=a1%2Ca2`)
      .forEach((request) => request.flush(searches[1]));
    await vi.waitFor(() => expect(found.value()).toEqual(searches[1]));
  });

  it('asks for the areas at the top, an area and a climb', async () => {
    const server = TestBed.inject(Server);
    const top = TestBed.runInInjectionContext(() => server.topAreas());
    const area = TestBed.runInInjectionContext(() => server.area(signal('a1')));
    const route = TestBed.runInInjectionContext(() => server.climb(signal('c1')));
    TestBed.tick();
    http.expectOne(`${URL}/areas`).flush(areas);
    http.expectOne(`${URL}/areas/a1`).flush(areaAnswers[0]);
    const request = http.expectOne(`${URL}/routes/c1`);
    expect(request.request.timeout).toBe(10_000);
    request.flush(climb);
    await vi.waitFor(() => expect(route.value()).toEqual(climb));
    expect(top.value()).toEqual(areas);
    expect(area.value()).toEqual(areaAnswers[0]);
  });

  it('asks for a photo by its name', async () => {
    const server = TestBed.inject(Server);
    const name = signal('What? 100%/a.jpg');
    const resource = TestBed.runInInjectionContext(() => server.photo(name));
    TestBed.tick();
    http.expectOne(`${URL}/photos/What%3F%20100%25%2Fa.jpg`).flush(photo);
    await vi.waitFor(() => expect(resource.value()).toEqual(photo));
  });

  it('puts any text from the address of the page into one part of the URL', () => {
    open('../routes/x?y#z');
    http.expectOne(`${URL}/areas/..%2Froutes%2Fx%3Fy%23z`).flush(areaAnswers[0]);
  });

  it('asks again only after 5 minutes', async () => {
    vi.setSystemTime(new Date('2026-01-01T10:00:00Z'));
    open('a1');
    http.expectOne(`${URL}/areas/a1`).flush(areaAnswers[0]);

    vi.setSystemTime(new Date('2026-01-01T10:04:59Z'));
    const second = open('a1');
    http.expectNone(`${URL}/areas/a1`);
    await vi.waitFor(() => expect(second.value()).toEqual(areaAnswers[0]));

    // Reading the answer did not make it younger.
    vi.setSystemTime(new Date('2026-01-01T10:05:00Z'));
    open('a1');
    http.expectOne(`${URL}/areas/a1`).flush(areaAnswers[0]);
  });

  it('keeps no error', async () => {
    const resource = open('a1');
    http.expectOne(`${URL}/areas/a1`).flush('', { status: 503, statusText: 'x' });
    await vi.waitFor(() => expect(resource.error()).toBeInstanceOf(HttpErrorResponse));

    resource.reload();
    TestBed.tick();
    http.expectOne(`${URL}/areas/a1`).flush(areaAnswers[0]);
    await vi.waitFor(() => expect(resource.value()).toEqual(areaAnswers[0]));
  });

  it('asks for packs, images and map files, and never keeps them', () => {
    const server = TestBed.inject(Server);
    const packs: string[] = [];
    const images: Blob[] = [];
    const progress = vi.fn();
    for (let count = 0; count < 2; count++) {
      server.pack('a1').subscribe((pack) => packs.push(pack));
      const pack = http.expectOne(`${URL}/packs/a1`);
      pack.event({ type: HttpEventType.DownloadProgress, loaded: 1, partialText: '{' });
      pack.flush('{}');
      server.image('x.jpg', progress).subscribe((image) => images.push(image));
      const image = http.expectOne(`${URL}/images/x.jpg`);
      image.event({ type: HttpEventType.DownloadProgress, loaded: 3 });
      image.flush(new Blob(['four']));
      server.mapFile('x.pmtiles', progress).subscribe((map) => images.push(map));
      const map = http.expectOne(`${URL}/maps/x.pmtiles`);
      map.event({ type: HttpEventType.DownloadProgress, loaded: 5 });
      map.flush(new Blob(['eleven']));
    }
    expect(packs).toEqual(['{}', '{}']);
    expect(images.map(({ size }) => size)).toEqual([4, 6, 4, 6]);
    expect(progress.mock.calls).toEqual([[3], [5], [3], [5]]);
  });

  it('asks for a part of a map file', async () => {
    const server = TestBed.inject(Server);
    const ask = () => {
      const part = server.mapPart('x.pmtiles', 100, 20);
      const request = http.expectOne(`${URL}/maps/x.pmtiles`);
      expect(request.request.headers.get('Range')).toBe('bytes=100-119');
      return { part, request };
    };
    const first = ask();
    first.request.flush(new ArrayBuffer(20), { status: 206, statusText: 'x' });
    expect((await first.part).byteLength).toBe(20);
    // The whole file would be taken for a part.
    const second = ask();
    second.request.flush(new ArrayBuffer(500));
    await expect(second.part).rejects.toThrow('HTTP 200');
    const third = ask();
    third.request.error(new ProgressEvent('error'));
    await expect(third.part).rejects.toSatisfy(isNoAnswer);
    const controller = new AbortController();
    const part = server.mapPart('x.pmtiles', 0, 20, controller.signal);
    const request = http.expectOne(`${URL}/maps/x.pmtiles`);
    controller.abort();
    await expect(part).rejects.toBe(controller.signal.reason);
    expect(request.cancelled).toBe(true);
  });

  it('asks for the map', async () => {
    const server = TestBed.inject(Server);
    const resource = TestBed.runInInjectionContext(() => server.map());
    TestBed.tick();
    http.expectOne(`${URL}/map`).flush(mapFile);
    await vi.waitFor(() => expect(resource.value()).toEqual(mapFile));
  });

  it('gives up on a pack, an image or a map only after 30 seconds without data', () => {
    vi.useRealTimers();
    vi.useFakeTimers();
    const server = TestBed.inject(Server);
    const downloads = new Map<string, Observable<unknown>>([
      ['packs/a1', server.pack('a1')],
      ['images/x.jpg', server.image('x.jpg', () => undefined)],
      ['maps/x.pmtiles', server.mapFile('x.pmtiles', () => undefined)],
    ]);
    for (const [path, download] of downloads) {
      const fail = vi.fn();
      download.subscribe({ error: fail });
      const request = http.expectOne(`${URL}/${path}`);
      vi.advanceTimersByTime(29_000);
      request.event({ type: HttpEventType.DownloadProgress, loaded: 1 });
      vi.advanceTimersByTime(29_000);
      expect(fail).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1000);
      expect(fail.mock.calls[0][0]).toBeInstanceOf(TimeoutError);
      expect(request.cancelled).toBe(true);
    }
  });
});
