import { Component, computed, inject, input } from '@angular/core';
import { Activity, Downloads, isAbout } from '../core/downloads';
import { megabytes, photoCount, sizeText } from './labels';
import { Mark } from './mark';

/** The question, the bar and the problem of the download of one area. Nothing if it has none. */
@Component({
  selector: 'app-download-progress',
  imports: [Mark],
  template: `
    @if (problem(); as text) {
      <p role="alert">
        <app-mark>{{ text }}</app-mark>
      </p>
    }
    @if (activity(); as activity) {
      @switch (activity.step) {
        @case ('checking') {
          <p role="status">Checking the size…</p>
        }
        @case ('asking') {
          <p role="status">{{ question(activity) }}</p>
        }
        @case ('loading') {
          <p>{{ progress(activity) }}</p>
          <progress
            aria-label="Download"
            [max]="activity.bytes"
            [value]="activity.doneBytes"
          ></progress>
        }
      }
      <p class="buttons">
        @if (activity.step === 'asking') {
          <button type="button" (click)="downloads.confirm()">Download</button>
        }
        <button type="button" (click)="downloads.cancel()">Cancel</button>
      </p>
    }
  `,
  styles: `
    p {
      margin-top: var(--space-small);
    }

    progress {
      display: block;
      width: 100%;
      margin-top: var(--space-small);
      accent-color: var(--color-link);
    }
  `,
})
export class DownloadProgress {
  /** The ID of the area. */
  readonly area = input.required<string>();

  protected readonly downloads = inject(Downloads);

  protected readonly activity = computed(() => {
    const activity = this.downloads.activity();
    return isAbout(activity, this.area()) ? activity : null;
  });

  protected readonly problem = computed(() => {
    const problem = this.downloads.problem();
    return isAbout(problem, this.area()) ? problem?.text : undefined;
  });

  protected question({ count, bytes, isUpdate }: Extract<Activity, { step: 'asking' }>): string {
    const state = isUpdate ? 'The update is not saved yet.' : 'Nothing is saved yet.';
    return `${photoCount(count)}, ${sizeText(bytes)}. ${state}`;
  }

  /** Such as "2.5 of 7.1 MB". */
  protected progress({ doneBytes, bytes }: Extract<Activity, { step: 'loading' }>): string {
    const size = sizeText(bytes);
    // The size of a very small download has no number to compare with.
    return size.startsWith('less') ? size : `${megabytes(doneBytes)} of ${size}`;
  }
}
