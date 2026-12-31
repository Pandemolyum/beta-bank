import { HttpErrorResponse } from '@angular/common/http';
import { Component, computed, effect, inject } from '@angular/core';
import { Router } from '@angular/router';
import { Downloads } from '../core/downloads';
import { Server, answerOf } from '../core/server';
import { AreaRow } from '../shared/area-row';
import { Attribution } from '../shared/attribution';
import { DownloadRow } from '../shared/download-row';
import { LoadState } from '../shared/load-state';
import { PageHeading } from '../shared/page-heading';

/**
 * Opens the start area in place of itself. Lists the areas at the top if there is none, and the
 * downloads if the server does not answer.
 */
@Component({
  selector: 'app-start',
  imports: [AreaRow, Attribution, DownloadRow, LoadState, PageHeading],
  template: `
    @if (answer(); as answer) {
      @if (answer.start) {
        <p role="status">Loading…</p>
      } @else if (answer.areas.length) {
        <app-page-heading text="Areas" />
        <ul class="rows">
          @for (area of answer.areas; track area.id) {
            <li><app-area-row [area]="area" /></li>
          }
        </ul>
        <app-attribution [answer]="answer" />
      } @else {
        <app-page-heading text="No data yet" />
      }
    } @else {
      <app-load-state [resource]="areas" what="start" />
      @if (offline(); as downloads) {
        <h2>Your downloads</h2>
        <ul class="rows">
          @for (download of downloads.list; track download.area) {
            <li><app-download-row [download]="download" /></li>
          }
        </ul>
        @if (downloads.source; as source) {
          <app-attribution [answer]="source" />
        }
      }
    }
  `,
  styles: `
    .rows {
      margin-top: var(--space);
    }
  `,
})
export class Start {
  protected readonly areas = inject(Server).topAreas();
  protected readonly answer = answerOf(this.areas);
  private readonly downloads = inject(Downloads).list;

  /** The downloads, if there are any and the server does not answer. */
  protected readonly offline = computed(() => {
    const error = this.areas.error();
    const list = this.downloads();
    if (!(error instanceof HttpErrorResponse) || error.status !== 0 || !list.length) return null;
    // The names come from open data. All downloads have the same license and attribution.
    return { list, source: list.find(({ info }) => info)?.info?.contents };
  });

  constructor() {
    const router = inject(Router);
    effect(() => {
      const start = this.answer()?.start;
      // So the start area is also the first page for the back button.
      if (start) void router.navigate(['/areas', start], { replaceUrl: true });
    });
  }
}
