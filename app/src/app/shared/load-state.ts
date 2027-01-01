import { HttpErrorResponse, HttpResourceRef } from '@angular/common/http';
import { Component, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Downloads } from '../core/downloads';
import { PageHeading } from './page-heading';

const NOT_DOWNLOADED = "Can't reach the server. This page is not in your downloads.";

/** What a page shows as long as it has no answer. */
@Component({
  selector: 'app-load-state',
  imports: [PageHeading, RouterLink],
  template: `
    @if (resource().isLoading()) {
      <p role="status">Loading…</p>
    } @else if (problem(); as problem) {
      <app-page-heading [text]="problem.text" />
      @if (problem.canTryAgain) {
        <p><button type="button" (click)="resource().reload()">Try again</button></p>
        @if (problem.hasDownloads) {
          <p><a class="touch-link" routerLink="/downloads">Your downloads</a></p>
        }
      } @else {
        <p><a class="touch-link" routerLink="/">Go to the start</a></p>
      }
    }
  `,
  styles: `
    p {
      margin-top: var(--space);
    }
  `,
})
export class LoadState {
  readonly resource =
    input.required<Pick<HttpResourceRef<unknown>, 'error' | 'isLoading' | 'reload'>>();
  readonly what = input.required<'start' | 'map' | 'area' | 'climb' | 'photo'>();

  /** Only in the app. */
  private readonly canDownload = inject(Downloads).isAvailable;

  protected readonly problem = computed(() => {
    const error = this.resource().error();
    if (!error) return undefined;
    const what = this.what();
    switch (error instanceof HttpErrorResponse ? error.status : undefined) {
      case 404:
        return {
          text: `No ${what === 'start' ? 'area' : what} found at this address`,
          canTryAgain: false,
        };
      // Also after the timeout.
      case 0:
        // The start and the map also show the downloads, so there were none.
        return this.canDownload && what !== 'start' && what !== 'map'
          ? { text: NOT_DOWNLOADED, canTryAgain: true, hasDownloads: true }
          : { text: "Can't reach the server", canTryAgain: true };
      default:
        return { text: 'The server has a problem', canTryAgain: true };
    }
  });
}
