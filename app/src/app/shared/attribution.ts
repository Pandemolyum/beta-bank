import { Component, input } from '@angular/core';
import { Answer } from '../core/api-types';

/** Every page with data must show this, because the data is under the ODbL. */
@Component({
  selector: 'app-attribution',
  template: `
    <p class="small muted">
      Data from
      @for (credit of answer().attribution; track credit.url) {
        <a class="touch-link" [href]="credit.url" target="_blank" rel="noopener">{{
          credit.text
        }}</a>{{ $last ? '' : ', ' }}
      }
      under the license
      <a class="touch-link" [href]="answer().license.url" target="_blank" rel="noopener">{{
        answer().license.name
      }}</a>
    </p>
  `,
  styles: `
    p {
      margin-top: var(--space);
    }
  `,
})
export class Attribution {
  readonly answer = input.required<Answer>();
}
