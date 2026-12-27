import { HttpErrorResponse, HttpResourceRef } from '@angular/common/http';
import { Component, computed, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { PageHeading } from './page-heading';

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
  readonly what = input.required<'area' | 'climb' | 'photo'>();

  protected readonly problem = computed(() => {
    const error = this.resource().error();
    if (!error) return undefined;
    switch (error instanceof HttpErrorResponse ? error.status : undefined) {
      case 404:
        return { text: `No ${this.what()} found at this address`, canTryAgain: false };
      // Also after the timeout.
      case 0:
        return { text: "Can't reach the server", canTryAgain: true };
      default:
        return { text: 'The server has a problem', canTryAgain: true };
    }
  });
}
