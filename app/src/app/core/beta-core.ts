import { DOCUMENT, InjectionToken, Service, Signal, inject, signal } from '@angular/core';
import init, { buildCommit, coreVersion } from '../../wasm/beta-core/beta_core';

/** The functions the app uses from the `beta-core` WASM package. */
export interface BetaCoreApi {
  coreVersion(): string;
  buildCommit(): string;
}

export type BetaCoreState =
  { status: 'ready'; version: string; commit: string } | { status: 'failed'; message: string };

/** Loads the WASM package from a URL. Tests provide a fake one. */
export const BETA_CORE_LOADER = new InjectionToken<(url: URL) => Promise<BetaCoreApi>>(
  'BETA_CORE_LOADER',
  {
    providedIn: 'root',
    factory: () => async (url: URL) => {
      await init({ module_or_path: url });
      return { coreVersion, buildCommit };
    },
  },
);

/** Owns the `beta-core` WASM package. No other file may import from `src/wasm`. */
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
    } catch (error) {
      console.error(error);
      if (error instanceof Error) {
        this.currentState.set({ status: 'failed', message: error.message });
      } else {
        this.currentState.set({ status: 'failed', message: String(error) });
      }
    }
  }
}
