import { Component, computed, input } from '@angular/core';
import { SearchEntry } from '../core/api-types';
import { AreaRow } from './area-row';
import { ClimbRow } from './climb-row';
import { Mark } from './mark';

/** A climb or an area that a search found, and where it is, because names repeat. */
@Component({
  selector: 'app-search-row',
  imports: [AreaRow, ClimbRow, Mark],
  template: `
    @let entry = this.entry();
    @if (entry.climb; as climb) {
      <app-climb-row [climb]="climb" />
    } @else if (entry.area; as area) {
      <app-area-row [area]="area" />
    }
    @if (entry.other_name !== null || place() || entry.has_hazard_above) {
      <div class="notes small muted">
        @if (entry.other_name !== null) {
          <p>Also called: {{ entry.other_name }}</p>
        }
        @if (place(); as place) {
          <p>in {{ place }}</p>
        }
        @if (entry.has_hazard_above) {
          <p><app-mark>Hazard in this area</app-mark></p>
        }
      </div>
    }
  `,
  styles: `
    .notes {
      /* The row above has space of its own. */
      margin-top: -0.25rem;
      padding: 0 var(--space) var(--space-small);
    }
  `,
})
export class SearchRow {
  readonly entry = input.required<SearchEntry>();

  /** The area that it is in, and the one above that, such as "Long Wall, Northern Gorge". */
  protected readonly place = computed(() => {
    const names = this.entry().path.map(({ name }) => name ?? 'Unnamed area');
    return names.reverse().join(', ');
  });
}
