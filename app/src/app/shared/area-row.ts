import { Component, computed, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AreaEntry } from '../core/api-types';
import { Icon } from './icon';
import { climbCount } from './labels';
import { Mark } from './mark';

/** An area in a list. */
@Component({
  selector: 'app-area-row',
  imports: [Icon, Mark, RouterLink],
  template: `
    <a class="row" [routerLink]="['/areas', area().id]">
      <span class="row-text">
        <span class="row-name" [class.stand-in]="area().name === null">{{
          area().name ?? 'Unnamed area'
        }}</span>
        <span class="row-details">
          <span>{{ climbCount(area().climb_count) }}</span>
          @if (area().has_hazards) {
            <app-mark>Hazard</app-mark>
          }
        </span>
        @if (firstClimbs(); as names) {
          <span class="first-climbs">{{ names }}</span>
        }
      </span>
      <app-icon class="next" name="next" />
    </a>
  `,
  styles: `
    .first-climbs {
      display: block;
      color: var(--color-muted);
      font-size: var(--font-small);
    }
  `,
})
export class AreaRow {
  readonly area = input.required<AreaEntry>();

  /** Tells areas with the same name apart. Empty if the area is placed. */
  protected readonly firstClimbs = computed(() => {
    const { first_climbs, climb_count } = this.area();
    const names = first_climbs.join(', ');
    return names && climb_count > first_climbs.length ? `${names}, …` : names;
  });

  protected readonly climbCount = climbCount;
}
