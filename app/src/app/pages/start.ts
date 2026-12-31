import { Component, effect, inject } from '@angular/core';
import { Router } from '@angular/router';
import { Server, answerOf } from '../core/server';
import { AreaRow } from '../shared/area-row';
import { Attribution } from '../shared/attribution';
import { LoadState } from '../shared/load-state';
import { PageHeading } from '../shared/page-heading';

/** Opens the start area in place of itself. Lists the areas at the top if there is none. */
@Component({
  selector: 'app-start',
  imports: [AreaRow, Attribution, LoadState, PageHeading],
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

  constructor() {
    const router = inject(Router);
    effect(() => {
      const start = this.answer()?.start;
      // So the start area is also the first page for the back button.
      if (start) void router.navigate(['/areas', start], { replaceUrl: true });
    });
  }
}
