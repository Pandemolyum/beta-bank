import { Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { ClimbSummary } from '../core/api-types';
import { GradeText } from './grade-text';
import { Icon } from './icon';
import { styleNames } from './labels';
import { Mark } from './mark';

/** A climb in a list. What is inside the element comes after the other marks. */
@Component({
  selector: 'app-climb-row',
  imports: [GradeText, Icon, Mark, RouterLink],
  template: `
    @let climb = this.climb();
    <a class="row" [routerLink]="['/climbs', climb.id]">
      <span class="row-text">
        <span class="row-name" [class.stand-in]="climb.name === null">{{
          climb.name ?? 'Unnamed climb'
        }}</span>
        <span class="row-details">
          @if (climb.safety?.is_dangerous) {
            <app-mark>{{ climb.safety?.text }}</app-mark>
          } @else if (climb.safety) {
            <span>{{ climb.safety.text }}</span>
          }
          @if (climb.styles.length) {
            <span>{{ styleNames(climb.styles) }}</span>
          }
          @if (climb.may_be_closed) {
            <app-mark>May be closed</app-mark>
          }
          @if (climb.has_hazards) {
            <app-mark>Hazard</app-mark>
          }
          <ng-content />
        </span>
      </span>
      @if (climb.grade; as grade) {
        <span class="grade">
          <app-grade-text [grade]="grade" [isShort]="true" />&ngsp;
          @if (climb.has_other_grades) {
            <!-- Apart from the grade, because "5.9+" is a grade of its own. -->
            <span class="more" aria-hidden="true">+</span>
            <span class="visually-hidden">and other grades</span>
          }
        </span>
      }
      <app-icon class="next" name="next" />
    </a>
  `,
  styles: `
    .grade {
      display: inline-flex;
      align-items: center;
      gap: 0.375rem;
      font-weight: 600;
    }

    .more {
      padding: 0 0.3125rem;
      border: 1px solid var(--color-border);
      border-radius: var(--radius);
      color: var(--color-muted);
      font-size: var(--font-small);
    }
  `,
})
export class ClimbRow {
  readonly climb = input.required<ClimbSummary>();

  protected readonly styleNames = styleNames;
}
