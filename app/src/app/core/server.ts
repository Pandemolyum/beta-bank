import {
  HttpClient,
  HttpContext,
  HttpContextToken,
  HttpErrorResponse,
  HttpEvent,
  HttpEventType,
  HttpInterceptorFn,
  HttpResourceRef,
  HttpResponse,
  httpResource,
} from '@angular/common/http';
import { InjectionToken, Service, Signal, computed, inject } from '@angular/core';
import { Observable, TimeoutError, filter, map, of, tap, timeout } from 'rxjs';
import {
  AreaAnswer,
  AreasAnswer,
  ClimbAnswer,
  MapAnswer,
  PhotoAnswer,
  SearchAnswer,
} from './api-types';
import { until } from './cancel';
import type { Asked } from './pack-reader';
import { SearchQuestion, toParams } from './search-question';

/** The read API. A phone needs `adb reverse tcp:3000 tcp:3000`. */
export const SERVER_URL = new InjectionToken('SERVER_URL', {
  providedIn: 'root',
  factory: () => 'http://127.0.0.1:3000',
});

const TIMEOUT_MS = 10_000;

/** For a pack, an image and a map file, which can need minutes: only as long as nothing arrives. */
const SILENCE_MS = 30_000;
const EVENTS = { observe: 'events', reportDownloadProgress: true } as const;

/** Not longer, so that a new hazard does not stay hidden. */
const KEEP_MS = 5 * 60 * 1000;

/** What a request asks for. A download can answer it. */
export const ASKED = new HttpContextToken<Asked | null>(() => null);

/** Asks the read API. No other file may send requests to it. */
@Service()
export class Server {
  private readonly url = inject(SERVER_URL);
  private readonly http = inject(HttpClient);

  /** The areas at the top. Call it in an injection context, as the next three. */
  topAreas() {
    return httpResource<AreasAnswer>(() => ({ url: this.address('areas'), timeout: TIMEOUT_MS }));
  }

  area(id: Signal<string>) {
    return httpResource<AreaAnswer>(() => this.request('areas', { kind: 'area', id: id() }));
  }

  climb(id: Signal<string>) {
    return httpResource<ClimbAnswer>(() => this.request('routes', { kind: 'route', id: id() }));
  }

  /** By its name on Wikimedia Commons, without `File:`. */
  photo(file: Signal<string>) {
    return httpResource<PhotoAnswer>(() => this.request('photos', { kind: 'photo', id: file() }));
  }

  /** All crags and map files. Call it in an injection context. */
  map(): HttpResourceRef<MapAnswer | undefined> {
    return httpResource<MapAnswer>(() => ({ url: this.address('map'), timeout: TIMEOUT_MS }));
  }

  /**
   * What fits the question, apart from the areas in `without` and everything in them. `undefined`
   * sends nothing. Call it in an injection context.
   */
  search(
    asked: Signal<
      { readonly question: SearchQuestion; readonly without: readonly string[] } | undefined
    >,
  ): HttpResourceRef<SearchAnswer | undefined> {
    return httpResource<SearchAnswer>(() => {
      const search = asked();
      if (!search) return undefined;
      const { question, without } = search;
      const params = new URLSearchParams(toParams(question));
      if (without.length) params.set('without', without.join(','));
      return { url: `${this.address('search')}?${params}`, timeout: TIMEOUT_MS };
    });
  }

  /** A part of a map file. Fails after 10 s. */
  async mapPart(
    name: string,
    offset: number,
    length: number,
    cancelled = new AbortController().signal,
  ): Promise<ArrayBuffer> {
    const { status, body } = await until(
      this.http.get(this.address('maps', name), {
        headers: { Range: `bytes=${offset}-${offset + length - 1}` },
        observe: 'response',
        responseType: 'arraybuffer',
        timeout: TIMEOUT_MS,
      }),
      cancelled,
    );
    if (status !== 206 || !body) throw new Error(`${name}: HTTP ${status} in place of a part`);
    return body;
  }

  /** The text of the pack of an area. Fails if no data arrives for 30 s. */
  pack(area: string): Observable<string> {
    const url = this.address('packs', area);
    return bodyOf(this.http.get(url, { ...EVENTS, responseType: 'text' }), '');
  }

  /** The same limit. `progress` gets the bytes of this image that have arrived so far. */
  image(name: string, progress: (bytes: number) => void): Observable<Blob> {
    return this.blob('images', name, progress);
  }

  /** A whole map file, for a download. As `image`. */
  mapFile(name: string, progress: (bytes: number) => void): Observable<Blob> {
    return this.blob('maps', name, progress);
  }

  private blob(list: string, name: string, progress: (bytes: number) => void): Observable<Blob> {
    const url = this.address(list, name);
    return bodyOf(this.http.get(url, { ...EVENTS, responseType: 'blob' }), new Blob(), progress);
  }

  private request(list: string, asked: Asked) {
    const context = new HttpContext().set(ASKED, asked);
    return { url: this.address(list, asked.id), context, timeout: TIMEOUT_MS };
  }

  /** The ID or name comes from the address of the page, so it can be any text. */
  private address(list: string, id?: string): string {
    const path = id === undefined ? list : `${list}/${encodeURIComponent(id)}`;
    return `${this.url}/v1/${path}`;
  }
}

/** Fails if no event arrives for too long. */
function bodyOf<Body>(
  events: Observable<HttpEvent<Body>>,
  empty: Body,
  progress?: (bytes: number) => void,
): Observable<Body> {
  return events.pipe(
    timeout({ each: SILENCE_MS }),
    tap((event) => {
      if (event.type === HttpEventType.DownloadProgress) progress?.(event.loaded);
    }),
    filter((event) => event instanceof HttpResponse),
    map(({ body }) => body ?? empty),
  );
}

/** There is no network, or the server took too long. */
export function isNoAnswer(error: unknown): boolean {
  return (
    error instanceof TimeoutError || (error instanceof HttpErrorResponse && error.status === 0)
  );
}

/** `undefined` while it loads and after an error, when `value()` would throw. */
export function answerOf<T>(resource: HttpResourceRef<T | undefined>): Signal<T | undefined> {
  return computed(() => (resource.hasValue() ? resource.value() : undefined));
}

/** Successful answers by their address, so that the back button shows a list at once. */
@Service()
class KeptAnswers {
  private readonly answers = new Map<string, { time: number; answer: HttpResponse<unknown> }>();

  get(url: string): HttpResponse<unknown> | undefined {
    this.dropOld();
    return this.answers.get(url)?.answer;
  }

  set(url: string, answer: HttpResponse<unknown>): void {
    this.dropOld();
    this.answers.set(url, { time: Date.now(), answer });
  }

  private dropOld(): void {
    const oldest = Date.now() - KEEP_MS;
    for (const [url, { time }] of this.answers) {
      if (time <= oldest) this.answers.delete(url);
    }
  }
}

/**
 * Answers from memory if it can. Errors are not kept, so trying again asks the server. Packs and
 * images are not kept either.
 */
export const keepAnswers: HttpInterceptorFn = (request, next) => {
  if (request.method !== 'GET' || request.responseType !== 'json') return next(request);
  const kept = inject(KeptAnswers);
  const answer = kept.get(request.urlWithParams);
  if (answer) return of(answer);
  return next(request).pipe(
    tap((event) => {
      if (event instanceof HttpResponse) kept.set(request.urlWithParams, event);
    }),
  );
};
