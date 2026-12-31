import { DatePipe } from '@angular/common';
import { Component, computed, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Download } from '../core/downloads';
import { Icon } from './icon';
import { CANT_READ, climbCount, missingText, sizeText } from './labels';
import { Mark } from './mark';

/** A download in a list. Leads to its area. */
@Component({
  selector: 'app-download-row',
  imports: [DatePipe, Icon, Mark, RouterLink],
  template: `
    @let info = this.info();
    <a class="row" [routerLink]="['/areas', download().area]">
      <span class="row-text">
        <span class="row-name" [class.stand-in]="!info?.contents?.name">{{
          info ? (info.contents.name ?? 'Unnamed area') : 'Unknown area'
        }}</span>
        <span class="row-details">
          @if (info) {
            <span>{{ climbCount(info.contents.climb_count) }}</span>
            <span>{{ info.downloaded_at | date: 'd MMM y' }}</span>
            <span>{{ size() }}</span>
          }
          @switch (download().state) {
            @case ('complete') {
              <span>Complete</span>
            }
            @case ('incomplete') {
              <app-mark>{{ missingText(download().missing.count) }}</app-mark>
            }
            @case ('unreadable') {
              <app-mark>{{ cantRead }}</app-mark>
            }
          }
        </span>
      </span>
      <app-icon class="next" name="next" />
    </a>
  `,
})
export class DownloadRow {
  readonly download = input.required<Download>();

  /** Only if the pages can use the download. */
  protected readonly info = computed(() => {
    const { state, info } = this.download();
    return state === 'unreadable' ? undefined : info;
  });

  /** Of what is on the phone. */
  protected readonly size = computed(() => {
    const { info, missing } = this.download();
    const images = info?.contents.images ?? [];
    const bytes = images.reduce((sum, image) => sum + image.bytes, info?.pack_bytes ?? 0);
    return sizeText(bytes - missing.bytes);
  });

  protected readonly climbCount = climbCount;
  protected readonly missingText = missingText;
  protected readonly cantRead = CANT_READ;
}
