import { Observable, firstValueFrom, takeUntil } from 'rxjs';

/** The first value. Fails, and ends the work, as soon as it is cancelled. */
export function until<T>(source: Observable<T>, cancelled: AbortSignal): Promise<T> {
  cancelled.throwIfAborted();
  return firstValueFrom(source.pipe(takeUntil(failOn(cancelled))));
}

/** Fails as soon as it is cancelled. */
export function failOn(cancelled: AbortSignal): Promise<never> {
  return new Promise((_, reject) => {
    const fail = () => reject(cancelled.reason);
    if (cancelled.aborted) fail();
    else cancelled.addEventListener('abort', fail, { once: true });
  });
}
