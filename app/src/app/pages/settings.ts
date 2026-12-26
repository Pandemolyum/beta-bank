import { Component, computed, inject } from '@angular/core';
import { BetaCore } from '../core/beta-core';
import { Choices, Settings } from '../core/settings';
import { GRADE_SYSTEMS, label } from '../shared/labels';
import { PageHeading } from '../shared/page-heading';

interface Option<Value> {
  readonly value: Value;
  readonly text: string;
  readonly hint?: string;
}

/** Radio buttons for one choice. The first option is the default. */
interface Group {
  readonly name: string;
  readonly title: string;
  readonly options: readonly (Omit<Option<unknown>, 'value'> & {
    readonly isChosen: () => boolean;
    readonly choose: () => void;
  })[];
}

@Component({
  selector: 'app-settings',
  imports: [PageHeading],
  templateUrl: './settings.html',
  styleUrl: './settings.scss',
})
export class SettingsPage {
  private readonly settings = inject(Settings);
  private readonly core = inject(BetaCore);

  protected readonly isSaved = this.settings.isSaved;
  protected readonly canConvert = computed(() => this.core.state().status === 'ready');

  protected readonly groups: readonly Group[] = [
    this.group('routeGrades', 'Grades of routes', [
      { value: null, text: 'As recorded' },
      ...(['yds', 'french', 'uiaa'] as const).map(gradeSystem),
    ]),
    this.group('boulderGrades', 'Grades of boulders', [
      { value: null, text: 'As recorded' },
      ...(['hueco', 'font'] as const).map(gradeSystem),
    ]),
    this.group('lengthUnit', 'Lengths', [
      { value: null, text: 'As recorded', hint: 'In metres if the source gives no unit' },
      { value: 'm', text: 'Metres' },
      { value: 'ft', text: 'Feet' },
    ]),
  ];

  private group<Name extends keyof Choices>(
    name: Name,
    title: string,
    options: readonly Option<Choices[Name]>[],
  ): Group {
    return {
      name,
      title,
      options: options.map(({ value, text, hint }) => ({
        text,
        hint,
        isChosen: () => this.settings.choices()[name] === value,
        choose: () => void this.settings.choose(name, value),
      })),
    };
  }
}

function gradeSystem<Value extends string>(value: Value): Option<Value> {
  return { value, text: label(GRADE_SYSTEMS, value) };
}
