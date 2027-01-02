import { DOCUMENT, InjectionToken, Service, Signal, inject, signal } from '@angular/core';
import init, {
  LengthReading,
  buildCommit,
  coreVersion,
  gradeSteps,
  lineDistance,
  showGrade,
} from '../../wasm/beta-core/beta_core';

/** The functions the app uses from the `beta-core` WASM package. */
export interface BetaCoreApi {
  coreVersion(): string;
  buildCommit(): string;
  gradeSteps(system: string): string[];
  showGrade(
    system: string,
    text: string,
    routes?: string,
    boulders?: string,
  ): {
    readonly system?: string;
    readonly converted?: string[];
    readonly isNamed: boolean;
    free(): void;
  };
  /** `LengthReading.read` of the package. */
  readLength(
    text: string,
  ): { convertTo(unit: string): number | undefined; free(): void } | undefined;
  lineDistance(
    points: Float64Array,
    x: number,
    y: number,
    width: number,
    height: number,
  ): number | undefined;
}

/** What to show for a grade: its text, a converted grade, or its text with its system. */
export type ShownGrade =
  | { readonly kind: 'recorded' }
  | {
      readonly kind: 'converted';
      readonly system: string;
      readonly low: string;
      readonly high: string;
    }
  | { readonly kind: 'named' };

export type BetaCoreState =
  { status: 'ready'; version: string; commit: string } | { status: 'failed'; message: string };

/** Loads the WASM package from a URL. Tests provide a fake one. */
export const BETA_CORE_LOADER = new InjectionToken<(url: URL) => Promise<BetaCoreApi>>(
  'BETA_CORE_LOADER',
  {
    providedIn: 'root',
    factory: () => async (url: URL) => {
      await init({ module_or_path: url });
      const readLength = LengthReading.read;
      return { coreVersion, buildCommit, gradeSteps, showGrade, readLength, lineDistance };
    },
  },
);

/** Owns the `beta-core` WASM package. No other file may import this package from `src/wasm`. */
@Service()
export class BetaCore {
  private readonly loader = inject(BETA_CORE_LOADER);
  private readonly document = inject(DOCUMENT);

  // No screen sees this start value, because the app initializer waits for load().
  private readonly currentState = signal<BetaCoreState>({
    status: 'failed',
    message: 'not loaded yet',
  });
  readonly state: Signal<BetaCoreState> = this.currentState.asReadonly();

  /** Only if `state` is ready. */
  private readonly api = signal<BetaCoreApi | undefined>(undefined);

  /** Loads the package and updates `state`. Never throws. */
  async load(): Promise<void> {
    try {
      const url = new URL('wasm/beta_core_bg.wasm', this.document.baseURI);
      const api = await this.loader(url);
      this.currentState.set({
        status: 'ready',
        version: api.coreVersion(),
        commit: api.buildCommit(),
      });
      this.api.set(api);
    } catch (error) {
      console.error(error);
      if (error instanceof Error) {
        this.currentState.set({ status: 'failed', message: error.message });
      } else {
        this.currentState.set({ status: 'failed', message: String(error) });
      }
    }
  }

  /**
   * `null` means that nothing was chosen. Never throws. Without the package, each grade has the
   * name of its system as soon as any system was chosen.
   */
  showGrade(
    system: string,
    text: string,
    routes: string | null,
    boulders: string | null,
  ): ShownGrade {
    const isChosen = routes !== null || boulders !== null;
    return this.read<ShownGrade>({ kind: isChosen ? 'named' : 'recorded' }, (api) => {
      const shown = api.showGrade(system, text, routes ?? undefined, boulders ?? undefined);
      try {
        const { system: target, converted } = shown;
        if (target !== undefined && converted) {
          const [low, high] = converted;
          return { kind: 'converted', system: target, low, high };
        }
        return { kind: shown.isNamed ? 'named' : 'recorded' };
      } finally {
        shown.free();
      }
    });
  }

  /**
   * All grades of a system, from easy to hard. Empty for an unknown one, and if the package is not
   * loaded. Never throws.
   */
  gradeSteps(system: string): readonly string[] {
    return this.read<readonly string[]>([], (api) => api.gradeSteps(system));
  }

  /** Rounded for display. `null` if the length stays as recorded. Never throws. */
  convertLength(text: string, unit: string): number | null {
    return this.read<number | null>(null, (api) => {
      const length = api.readLength(text);
      try {
        return length?.convertTo(unit) ?? null;
      } finally {
        length?.free();
      }
    });
  }

  /**
   * The distance from a position to a line on a photo of this size. The points and the position are
   * from 0 to 1. `null` if the package is not loaded, or if there is no distance. Never throws.
   */
  lineDistance(
    points: readonly { readonly x: number; readonly y: number }[],
    at: { readonly x: number; readonly y: number },
    size: { readonly width: number; readonly height: number },
  ): number | null {
    const numbers = new Float64Array(points.flatMap(({ x, y }) => [x, y]));
    return this.read<number | null>(
      null,
      (api) => api.lineDistance(numbers, at.x, at.y, size.width, size.height) ?? null,
    );
  }

  /** `fallback` if the package is not loaded, or if a call throws. */
  private read<Result>(fallback: Result, call: (api: BetaCoreApi) => Result): Result {
    const api = this.api();
    if (!api) return fallback;
    try {
      return call(api);
    } catch (error) {
      console.error(error);
      return fallback;
    }
  }
}
