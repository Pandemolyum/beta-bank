import { formatDate } from '@angular/common';
import { Component, LOCALE_ID, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Mark } from './mark';

const DAY_MS = 24 * 60 * 60 * 1000;
/** From this day on, the date of a download is a warning. */
const OLD_DAYS = 30;

/** How old the content of a page is. Every page from a download must have it. */
@Component({
  selector: 'app-download-note',
  imports: [Mark, RouterLink],
  template: `
    @let note = this.note();
    <p class="small">
      @if (note.isWarning) {
        <app-mark>{{ note.text }}</app-mark>
      } @else {
        <span class="muted">{{ note.text }}</span>
      }
      <a class="touch-link" routerLink="/downloads">Your downloads</a>
    </p>
  `,
  styles: `
    :host {
      display: block;
      margin-top: var(--space-small);
    }

    p {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0 0.375rem;
    }
  `,
})
export class DownloadNote {
  /** From the header of the answer. */
  readonly downloadedAt = input.required<string>();

  private readonly locale = inject(LOCALE_ID);

  protected readonly note = computed(() => {
    const time = Date.parse(this.downloadedAt());
    const age = Date.now() - time;
    // The clock of the phone was or is wrong.
    if (!(age >= 0)) {
      return { isWarning: true, text: 'The age of this download is unknown. Update it.' };
    }
    const days = Math.floor(age / DAY_MS);
    if (days >= OLD_DAYS) {
      const text = `This download is ${days} days old. Hazards and closures may have changed since then.`;
      return { isWarning: true, text };
    }
    const date = formatDate(time, 'd MMM y', this.locale);
    return { isWarning: false, text: `From your download of ${date}` };
  });
}
