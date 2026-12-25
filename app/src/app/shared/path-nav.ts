import { Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { PathStep } from '../core/api-types';
import { Icon } from './icon';

/** The paths from the top down to the area that contains this page. */
@Component({
  selector: 'app-path-nav',
  imports: [Icon, RouterLink],
  template: `
    <nav aria-label="Path">
      @for (path of paths(); track $index) {
        <ol>
          @for (step of path; track step.id) {
            <li>
              <a class="touch-link" [routerLink]="['/areas', step.id]">{{
                step.name ?? 'Unnamed area'
              }}</a>
              @if (step.has_hazards) {
                <span class="mark warning"><app-icon name="warning" />Hazard</span>
              }
            </li>
          }
        </ol>
      } @empty {
        <a class="touch-link" routerLink="/">Go to the start</a>
      }
    </nav>
  `,
  styles: `
    ol {
      display: flex;
      flex-wrap: wrap;
      font-size: var(--font-small);
    }

    li {
      display: inline-flex;
      align-items: center;
      gap: 0.375rem;
    }

    li + li::before {
      content: '›' / '';
      margin-left: 0.375rem;
      color: var(--color-muted);
    }
  `,
})
export class PathNav {
  readonly paths = input.required<readonly (readonly PathStep[])[]>();
}
