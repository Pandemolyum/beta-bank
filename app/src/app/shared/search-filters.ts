import { Component, computed, inject, model } from '@angular/core';
import { BetaCore } from '../core/beta-core';
import { GradeRange, SearchQuestion, TYPES, filterCount } from '../core/search-question';
import { Settings } from '../core/settings';
import { KeepFocus } from './keep-focus';
import { GRADE_SYSTEMS, STYLES, label } from './labels';

/** What a filter for grades uses if the climber has chosen no system. */
const DEFAULT_SYSTEMS = { routes: 'yds', boulders: 'hueco' } as const;

type Kind = 'routes' | 'boulders';
type End = 'from' | 'to';

/** The filters of a search. The page gets each change as a new question. */
@Component({
  selector: 'app-search-filters',
  imports: [KeepFocus],
  templateUrl: './search-filters.html',
  styleUrl: './search-filters.scss',
})
export class SearchFilters {
  readonly question = model.required<SearchQuestion>();
  readonly isOpen = model(false);

  private readonly core = inject(BetaCore);
  private readonly choices = inject(Settings).choices;

  protected readonly count = computed(() => filterCount(this.question()));
  protected readonly types = TYPES.map((name) => ({ name, text: label(STYLES, name) }));

  protected readonly ranges = computed(() => {
    const { routeGrades, boulderGrades } = this.choices();
    const range = (kind: Kind, title: string, chosen: string | null) => {
      const current = this.question()[kind];
      // A filter that is set keeps its system, also if the climber changes the settings.
      const system = current?.system ?? chosen ?? DEFAULT_SYSTEMS[kind];
      const steps = this.core.gradeSteps(system);
      const ends = (['from', 'to'] as const).map((end) => ({ end, grade: current?.[end] ?? null }));
      return { kind, title, system, systemName: label(GRADE_SYSTEMS, system), steps, ends };
    };
    const ranges = [
      range('routes', 'Routes', routeGrades),
      range('boulders', 'Boulders', boulderGrades),
    ];
    // Without beta-core, nobody knows the grades.
    return ranges.filter(({ steps }) => steps.length);
  });

  protected toggleType(type: string): void {
    const { types } = this.question();
    const isChosen = types.includes(type);
    const next = TYPES.filter((other) => (other === type ? !isChosen : types.includes(other)));
    this.change({ types: next });
  }

  protected toggleTopo(): void {
    this.change({ topo: !this.question().topo });
  }

  /** An empty text opens the end. */
  protected chooseGrade(
    { kind, system, steps }: { kind: Kind; system: string; steps: readonly string[] },
    end: End,
    grade: string,
  ): void {
    const range: GradeRange = {
      ...(this.question()[kind] ?? { system, from: null, to: null }),
      [end]: grade || null,
    };
    const { from, to } = range;
    if (from === null && to === null) return this.change({ [kind]: null });
    // The end that the climber did not just change moves.
    const isWrong = from !== null && to !== null && steps.indexOf(to) < steps.indexOf(from);
    this.change({ [kind]: isWrong ? { system, from: grade, to: grade } : range });
  }

  /** Keeps the text and the limit. */
  protected clear(): void {
    this.change({ types: [], routes: null, boulders: null, topo: false });
  }

  private change(change: Partial<SearchQuestion>): void {
    this.question.update((question) => ({ ...question, ...change }));
  }
}
