import { Component, computed, effect, inject } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { Server } from '../core/server';
import { Attribution } from '../shared/attribution';
import { Icon } from '../shared/icon';
import { climbCount } from '../shared/labels';
import { LoadState } from '../shared/load-state';
import { PageHeading } from '../shared/page-heading';

/** Opens the start area in place of itself. Lists the areas at the top if there is none. */
@Component({
  selector: 'app-start',
  imports: [Attribution, Icon, LoadState, PageHeading, RouterLink],
  template: `
    @if (answer(); as answer) {
      @if (answer.start) {
        <p role="status">Loading…</p>
      } @else if (answer.areas.length) {
        <app-page-heading text="Areas" />
        <ul class="rows">
          @for (area of answer.areas; track area.id) {
            <li>
              <a class="row" [routerLink]="['/areas', area.id]">
                <span class="row-text">
                  <span class="row-name">{{ area.name ?? 'Unnamed area' }}</span>
                  <span class="row-details">
                    <span>{{ climbCount(area.climb_count) }}</span>
                    @if (area.has_hazards) {
                      <span class="mark warning"><app-icon name="warning" />Hazard</span>
                    }
                  </span>
                </span>
              </a>
            </li>
          }
        </ul>
        <app-attribution [answer]="answer" />
      } @else {
        <app-page-heading text="No data yet" />
      }
    } @else {
      <app-load-state [resource]="areas" what="area" />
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
  protected readonly answer = computed(() =>
    this.areas.hasValue() ? this.areas.value() : undefined,
  );

  protected readonly climbCount = climbCount;

  constructor() {
    const router = inject(Router);
    effect(() => {
      const start = this.answer()?.start;
      // So the start area is also the first page for the back button.
      if (start) void router.navigate(['/areas', start], { replaceUrl: true });
    });
  }
}
