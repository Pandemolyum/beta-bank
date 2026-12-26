import { Component, computed, inject, input } from '@angular/core';
import { Grade } from '../core/api-types';
import { Conversion } from '../core/conversion';
import { GRADE_SYSTEMS, label } from './labels';

/**
 * One grade, in the system that the climber chose. The signs are only for the eye, and a screen
 * reader gets words: "about 5b to 5c French".
 */
@Component({
  selector: 'app-grade-text',
  // `&ngsp;` is a space that Angular keeps between two elements. There is none at the end, because
  // a comma can follow.
  template: `
    @let grade = this.grade();
    @let shown = this.shown();
    @if (shown.kind !== 'converted' || !isShort()) {
      <span>{{ grade.text }}</span>
    }
    @if (shown.kind === 'named' || (shown.kind === 'converted' && !isShort())) {
      &ngsp;<span class="system">{{ systemName(grade.system) }}</span>
    }
    @if (shown.kind === 'converted') {
      @if (!isShort()) {
        &ngsp;
      }
      <span aria-hidden="true">≈</span><span class="visually-hidden">about</span>&ngsp;
      @if (shown.low !== shown.high) {
        <span>{{ shown.low }}</span>&ngsp;<span aria-hidden="true">–</span
        ><span class="visually-hidden">to</span>&ngsp;
      }
      <span>{{ shown.high }}{{ grade.uncertain ? '?' : '' }}</span
      >&ngsp;<span [class]="isShort() ? 'visually-hidden' : 'system'">{{
        systemName(shown.system)
      }}</span>
    }
  `,
  styles: `
    /* So that "V3 V scale" does not read as one text. */
    .system {
      color: var(--color-muted);
      font-size: var(--font-small);
      font-weight: 400;
    }
  `,
})
export class GradeText {
  readonly grade = input.required<Grade>();
  /** For lists: a converted grade without the recorded one and without its system. */
  readonly isShort = input(false);

  private readonly conversion = inject(Conversion);
  protected readonly shown = computed(() => this.conversion.grade(this.grade()));

  protected systemName(system: string): string {
    return label(GRADE_SYSTEMS, system);
  }
}
