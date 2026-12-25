import { Component, input } from '@angular/core';
import { Icon } from './icon';

/**
 * A short text with its icon, so that the color is never the only sign. `danger` is red and only
 * for "Not confirmed". Real dangers are a `warning`.
 */
@Component({
  selector: 'app-mark',
  imports: [Icon],
  host: { '[class]': 'kind()' },
  template: `<app-icon [name]="kind()" /><span><ng-content /></span>`,
  styles: `
    :host {
      display: inline-flex;
      align-items: baseline;
      gap: 0.25rem;
      font-size: var(--font-small);
      font-weight: 600;
    }

    :host(.danger) {
      color: var(--color-danger);
    }

    :host(.warning) {
      color: var(--color-warning);
    }

    app-icon {
      position: relative;
      top: 0.125em;
    }
  `,
})
export class Mark {
  readonly kind = input<'warning' | 'danger'>('warning');
}
