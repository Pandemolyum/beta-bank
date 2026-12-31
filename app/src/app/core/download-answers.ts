import {
  HttpHeaders,
  HttpInterceptorFn,
  HttpResourceRef,
  HttpResponse,
} from '@angular/common/http';
import { Signal, computed, inject } from '@angular/core';
import { from, of, switchMap } from 'rxjs';
import { Downloads, Found } from './downloads';
import { ASKED } from './server';

/** The header of an answer from a download, with its date. */
export const DOWNLOADED_AT = 'beta-downloaded-at';

/** Answers from the newest download that can. The server is asked only if there is none. */
export const answerFromDownload: HttpInterceptorFn = (request, next) => {
  const asked = request.context.get(ASKED);
  if (!asked) return next(request);
  const answer = (found: Found | undefined) => {
    if (!found) return next(request);
    const headers = new HttpHeaders({ [DOWNLOADED_AT]: found.downloadedAt });
    return of(new HttpResponse({ body: found.body, headers, url: request.url }));
  };
  const found = inject(Downloads).answer(asked);
  // The back button leads to the old position in a list only if the answer is there at once.
  return found instanceof Promise ? from(found).pipe(switchMap(answer)) : answer(found);
};

/** The date of the download that the answer is from, or `null` if it is from the server. */
export function downloadedAtOf(
  resource: Pick<HttpResourceRef<unknown>, 'headers'>,
): Signal<string | null> {
  return computed(() => resource.headers()?.get(DOWNLOADED_AT) ?? null);
}
