import { formatDate } from '@angular/common';
import { Component, computed, input } from '@angular/core';
import { SourceRecord } from '../core/api-types';
import { Icon } from './icon';

/** Real dangers, at the top of a page. "Not confirmed" does not belong here. */
@Component({
  selector: 'app-warnings',
  imports: [Icon],
  template: `
    @if (texts().length) {
      <section aria-label="Warnings">
        <app-icon name="warning" />
        <ul>
          @for (text of unique(); track text) {
            <li>{{ text }}</li>
          }
        </ul>
      </section>
    }
  `,
  styles: `
    section {
      display: flex;
      gap: 0.75rem;
      margin-top: var(--space);
      padding: 0.75rem var(--space);
      border-radius: var(--radius);
      background: var(--color-warning-surface);
      color: var(--color-warning-text);
      font-weight: 600;
    }

    app-icon {
      color: var(--color-warning);
      font-size: 1.5rem;
    }

    li + li {
      margin-top: var(--space-small);
    }
  `,
})
export class Warnings {
  readonly texts = input.required<readonly string[]>();

  /** Two records can have the same hazard. */
  protected readonly unique = computed(() => new Set(this.texts()));
}

/**
 * The warning that all sources dropped a climb or an area. Its time is the latest one, because only
 * since then do all of them agree.
 */
export function goneWarning(
  what: 'area' | 'climb',
  records: readonly SourceRecord[],
  locale: string,
): string[] {
  const times = records.map((record) => record.missing_since);
  const gone = times.filter((time) => time !== null);
  // All times have the same format in UTC, so they can be compared as text.
  const latest = gone.sort().at(-1);
  if (!latest || gone.length < times.length) return [];
  return [`No source has this ${what} any more, since ${formatDate(latest, 'medium', locale)}`];
}
