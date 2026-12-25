import { Component, input } from '@angular/core';

/** Always next to a text that says the same, so a screen reader skips it. Drawn for this project. */
@Component({
  selector: 'app-icon',
  host: { 'aria-hidden': 'true' },
  template: `
    <svg viewBox="0 0 24 24" width="1em" height="1em" focusable="false">
      @switch (name()) {
        @case ('danger') {
          <path fill="currentColor" d="M8 2h8l6 6v8l-6 6H8l-6-6V8z" />
          <path class="inside" d="M12 6.5v7M12 16.5v1" />
        }
        @case ('warning') {
          <path fill="currentColor" d="M12 2 23 21.5H1z" />
          <path class="inside" d="M12 9v6M12 17.5v1" />
        }
        @case ('next') {
          <path class="line" d="m9 5 7 7-7 7" />
        }
      }
    </svg>
  `,
  styles: `
    :host {
      display: inline-flex;
      flex: none;
    }

    path {
      stroke-linejoin: round;
      stroke-linecap: round;
    }

    .inside {
      stroke: var(--color-surface);
      stroke-width: 2.5;
    }

    .line {
      fill: none;
      stroke: currentColor;
      stroke-width: 2.5;
    }
  `,
})
export class Icon {
  readonly name = input.required<'danger' | 'warning' | 'next'>();
}
