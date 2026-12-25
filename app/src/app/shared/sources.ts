import { DatePipe } from '@angular/common';
import { Component, input } from '@angular/core';
import { SourceRecord } from '../core/api-types';
import { SourceLink } from './source-link';

/** Where each record comes from. */
@Component({
  selector: 'app-sources',
  imports: [DatePipe, SourceLink],
  template: `
    <h2>Sources</h2>
    <ul>
      @for (record of records(); track record.source) {
        <li>
          <app-source-link [source]="record.source" [url]="record.source_url" />
          <p class="small muted">
            License {{ record.license }}, last sync {{ record.synced_at | date: 'medium' }}
          </p>
        </li>
      }
    </ul>
  `,
})
export class Sources {
  readonly records = input.required<readonly SourceRecord[]>();
}
