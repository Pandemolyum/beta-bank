import { HttpErrorResponse } from '@angular/common/http';
import { HttpTestingController } from '@angular/common/http/testing';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import areasFile from '../../../../fixtures/api/areas.json';
import climbFile from '../../../../fixtures/api/climb.json';
import cragFile from '../../../../fixtures/api/crag.json';
import longWallFile from '../../../../fixtures/api/long-wall.json';
import photoFile from '../../../../fixtures/api/photo.json';
import regionFile from '../../../../fixtures/api/region.json';
import { AreaAnswer, AreasAnswer, ClimbAnswer, PhotoAnswer } from './api-types';
import { SERVER_PROVIDERS } from '../testing';
import { Server } from './server';

// The compiler checks that each file has the fields of its type.
const areas: AreasAnswer = areasFile;
const areaAnswers: AreaAnswer[] = [regionFile, longWallFile, cragFile];
const climb: ClimbAnswer = climbFile;
const photo: PhotoAnswer = photoFile;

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
});
