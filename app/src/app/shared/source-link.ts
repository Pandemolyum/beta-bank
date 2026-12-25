import { Component, computed, input } from '@angular/core';
import { objectName } from './labels';

/** The name of an object of a source, with a link to its page if it has one. */
@Component({
  selector: 'app-source-link',
  template: `
    @if (url(); as url) {
      <a class="touch-link" [href]="url" target="_blank" rel="noopener">{{ name() }}</a>
    } @else {
      {{ name() }}
    }
  `,
})
export class SourceLink {
  /** Such as `osm/node/1`. */
  readonly source = input.required<string>();
  readonly url = input.required<string | null>();

  protected readonly name = computed(() => objectName(this.source()));
}
