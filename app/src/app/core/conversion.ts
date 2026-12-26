import { Service, inject } from '@angular/core';
import { Grade } from './api-types';
import { BetaCore, ShownGrade } from './beta-core';
import { Settings } from './settings';

/** Rounded for display. */
export interface ConvertedLength {
  readonly value: number;
  readonly unit: 'm' | 'ft';
}

/**
 * What to show for a recorded value, with the choices of the climber. `beta-core` has the rules.
 * Both functions read signals, so a page changes at once with a new choice.
 */
@Service()
export class Conversion {
  private readonly core = inject(BetaCore);
  private readonly settings = inject(Settings);

  grade(grade: Grade): ShownGrade {
    const { routeGrades, boulderGrades } = this.settings.choices();
    return this.core.showGrade(grade.system, grade.text, routeGrades, boulderGrades);
  }

  /** `null` if the length stays as recorded. */
  length(text: string): ConvertedLength | null {
    const unit = this.settings.choices().lengthUnit;
    if (unit === null) return null;
    const value = this.core.convertLength(text, unit);
    return value === null ? null : { value, unit };
  }
}
