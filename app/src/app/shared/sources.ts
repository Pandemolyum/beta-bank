import { DatePipe } from '@angular/common';
import { Component, computed, input } from '@angular/core';
import { SourceRecord } from '../core/api-types';
import { sourceNames } from './labels';

/** Where each record comes from. */
@Component({
  selector: 'app-sources',
  imports: [DatePipe],
  template: `
    <h2>Sources</h2>
    <ul>
      @for (entry of entries(); track entry.record.source) {
        <li>
          @if (entry.record.source_url; as url) {
            <a class="touch-link" [href]="url" target="_blank" rel="noopener">{{ entry.name }}</a>
          } @else {
            {{ entry.name }}
          }
          <p class="small muted">
            License {{ entry.record.license }}, last sync
            {{ entry.record.synced_at | date: 'medium' }}
          </p>
        </li>
      }
    </ul>
  `,
})
export class Sources {
  readonly records = input.required<readonly SourceRecord[]>();

  protected readonly entries = computed(() =>
    this.records().map((record) => {
      // Such as `osm/node/1` or `openbeta/climb/<uuid>`. Only the numbers of OSM say something.
      const [source, kind, id] = record.source.split('/');
      const parts = [sourceNames([source]), kind, source === 'osm' ? id : undefined];
      return { record, name: parts.filter((part) => part).join(' ') };
    }),
  );
}
