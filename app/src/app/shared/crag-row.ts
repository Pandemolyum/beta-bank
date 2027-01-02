import { Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import type { Crag } from '../map/map-data';
import { AreaRow } from './area-row';
import { DownloadNote } from './download-note';
import { Mark } from './mark';

/** A crag of the map in a list, and what makes it less certain. */
@Component({
  selector: 'app-crag-row',
  imports: [AreaRow, DownloadNote, Mark, RouterLink],
  template: `
    @let crag = this.crag();
    <app-area-row [area]="crag" />
    @if (crag.places_apart !== null || crag.hasNewHazard || crag.downloadedAt) {
      <div class="notes">
        @if (crag.places_apart !== null) {
          <p>
            <app-mark>
              The sources disagree by {{ crag.places_apart }} m about this position.
            </app-mark>
          </p>
        }
        @if (crag.hasNewHazard) {
          <p>
            <app-mark>New hazard since your download.</app-mark>
            <a class="touch-link small" routerLink="/downloads">Update it.</a>
          </p>
        }
        @if (crag.downloadedAt; as downloadedAt) {
          <app-download-note [downloadedAt]="downloadedAt" />
        }
      </div>
    }
  `,
  styles: `
    .notes {
      padding: 0 var(--space) var(--space-small);
    }

    p {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0 0.375rem;
    }

    app-download-note {
      margin-top: 0;
    }
  `,
})
export class CragRow {
  readonly crag = input.required<Crag>();
}
