import { Component, input } from '@angular/core';
import { Photo } from '../core/api-types';

/** Every photo must have this wherever it is shown, because its license asks for it. */
@Component({
  selector: 'app-photo-credit',
  template: `
    <p class="small muted">
      "<a class="touch-link" [href]="photo().source_url" target="_blank" rel="noopener">{{
        photo().file
      }}</a
      >" by {{ photo().author }},
      <!-- With its comma, which would otherwise start the next line. -->
      <span class="license">
        @if (photo().license_url; as url) {
          <a class="touch-link" [href]="url" target="_blank" rel="noopener">{{
            photo().license
          }}</a>,
        } @else {
          {{ photo().license }},
        }
      </span>
      via Wikimedia Commons. May be resized.
    </p>
  `,
  styles: `
    .license {
      display: inline-block;
    }
  `,
})
export class PhotoCredit {
  readonly photo = input.required<Photo>();
}
