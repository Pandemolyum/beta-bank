import { Component, computed, inject, input, linkedSignal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Downloads } from '../core/downloads';
import { DownloadProgress } from './download-progress';
import { KeepFocus } from './keep-focus';
import { ANOTHER_RUNS, CANT_READ, missingText } from './labels';
import { Mark } from './mark';

/** Downloads the area of a page, and says if it is on the phone. Only for the app. */
@Component({
  selector: 'app-download-area',
  imports: [DownloadProgress, KeepFocus, Mark, RouterLink],
  template: `
    <section appKeepFocus aria-label="Download">
      <app-download-progress [area]="currentId()" />
      @if (!isRunning()) {
        @let isOff = this.isOff();
        @let download = this.download();
        @switch (download?.state) {
          @case ('complete') {
            <p><a class="touch-link" routerLink="/downloads">This area is in your downloads</a></p>
          }
          @case ('incomplete') {
            <p>
              <app-mark>{{ missingText(download?.missing?.count ?? 0) }}</app-mark>
            </p>
            <p class="buttons">
              <button type="button" [disabled]="isOff" (click)="start()">Continue</button>
            </p>
          }
          @case ('unreadable') {
            <p>
              <app-mark>{{ cantRead }}</app-mark>
            </p>
            @if (isDeleting()) {
              <p>Delete this download?</p>
            }
            <p class="buttons">
              @if (isDeleting()) {
                <button type="button" [disabled]="isOff" (click)="remove()">Delete</button>
                <button type="button" (click)="isDeleting.set(false)">Keep</button>
              } @else {
                <button type="button" [disabled]="isOff" (click)="start()">Update</button>
                <button type="button" [disabled]="isOff" (click)="isDeleting.set(true)">
                  Delete
                </button>
              }
            </p>
          }
          @default {
            <p class="buttons">
              <button type="button" [disabled]="isOff" (click)="start()">Download this area</button>
            </p>
          }
        }
        @if (isOff && download?.state !== 'complete') {
          <p class="small muted">{{ anotherRuns }}</p>
        }
      }
    </section>
  `,
  styles: `
    p {
      margin-top: var(--space-small);
    }
  `,
})
export class DownloadArea {
  /** The ID in the answer, because that in the address can be an old one. */
  readonly area = input.required<string>();

  private readonly downloads = inject(Downloads);

  protected readonly currentId = computed(() => this.downloads.currentId(this.area()));
  protected readonly download = computed(() =>
    this.downloads.list().find(({ area }) => area === this.currentId()),
  );
  protected readonly isRunning = computed(
    () => this.downloads.activity()?.area === this.currentId(),
  );
  /** A download of another area runs. */
  protected readonly isOff = computed(() => this.downloads.activity() !== null);
  /** The router can reuse this component for another area, which nobody was asked about. */
  protected readonly isDeleting = linkedSignal({ source: this.area, computation: () => false });

  protected start(): void {
    void this.downloads.start(this.currentId());
  }

  protected remove(): void {
    this.isDeleting.set(false);
    void this.downloads.remove(this.currentId());
  }

  protected readonly missingText = missingText;
  protected readonly cantRead = CANT_READ;
  protected readonly anotherRuns = ANOTHER_RUNS;
}
