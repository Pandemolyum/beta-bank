import { InjectionToken, Service, Signal, computed, inject, signal } from '@angular/core';
import { Preferences, PreferencesPlugin } from '@capacitor/preferences';

/** What a climber can choose, in the order of the settings page. The names are those of `beta-core`. */
export const VALUES = {
  routeGrades: ['yds', 'french', 'uiaa'],
  boulderGrades: ['hueco', 'font'],
  lengthUnit: ['m', 'ft'],
} as const;

/** What a climber wants to see. `null` means as recorded. */
export interface Choices {
  readonly routeGrades: (typeof VALUES.routeGrades)[number] | null;
  readonly boulderGrades: (typeof VALUES.boulderGrades)[number] | null;
  readonly lengthUnit: (typeof VALUES.lengthUnit)[number] | null;
}

const DEFAULTS: Choices = { routeGrades: null, boulderGrades: null, lengthUnit: null };

const KEYS: Record<keyof Choices, string> = {
  routeGrades: 'route-grades',
  boulderGrades: 'boulder-grades',
  lengthUnit: 'length-unit',
};

/** The start of the app waits for the stored choices, but not longer. */
const TIMEOUT_MS = 1000;

/** The official Capacitor plugin. Tests provide a fake one. */
export const PREFERENCES_PLUGIN = new InjectionToken<
  Pick<PreferencesPlugin, 'get' | 'set' | 'remove'>
>('PREFERENCES_PLUGIN', { providedIn: 'root', factory: () => Preferences });

/** The choices of the climber, stored on the phone or in the browser. */
@Service()
export class Settings {
  private readonly plugin = inject(PREFERENCES_PLUGIN);

  private readonly currentChoices = signal(DEFAULTS);
  readonly choices: Signal<Choices> = this.currentChoices.asReadonly();

  /** The choices whose last attempt to store them failed. */
  private readonly failed = signal<ReadonlySet<keyof Choices>>(new Set());
  readonly isSaved = computed(() => this.failed().size === 0);

  private readonly lastAttempts = new Map<keyof Choices, symbol>();

  /** Reads the stored choices. Never throws, and takes at most a second. Call it once. */
  async load(): Promise<void> {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const timeout = new Promise<never>((_, reject) => {
      const error = new Error(`No stored settings after ${TIMEOUT_MS} ms`);
      timer = setTimeout(() => reject(error), TIMEOUT_MS);
    });
    try {
      // A later answer is ignored, so that a page never changes by itself.
      this.currentChoices.set(await Promise.race([this.readAll(), timeout]));
    } catch (error) {
      console.error(error);
    } finally {
      clearTimeout(timer);
    }
  }

  /** Applies a choice at once, and then stores it. Never throws. */
  async choose<Name extends keyof Choices>(name: Name, value: Choices[Name]): Promise<void> {
    this.currentChoices.update((choices) => ({ ...choices, [name]: value }));
    const attempt = Symbol();
    this.lastAttempts.set(name, attempt);
    let isStored = false;
    try {
      const key = KEYS[name];
      // Without a key, a later change of the default also applies here.
      await (value === null ? this.plugin.remove({ key }) : this.plugin.set({ key, value }));
      isStored = true;
    } catch (error) {
      console.error(error);
    }
    if (this.lastAttempts.get(name) !== attempt) return;
    this.failed.update((failed) => {
      const others = [...failed].filter((other) => other !== name);
      return new Set(isStored ? others : [...others, name]);
    });
  }

  private async readAll(): Promise<Choices> {
    const [routeGrades, boulderGrades, lengthUnit] = await Promise.all([
      this.read('routeGrades', VALUES.routeGrades),
      this.read('boulderGrades', VALUES.boulderGrades),
      this.read('lengthUnit', VALUES.lengthUnit),
    ]);
    return { routeGrades, boulderGrades, lengthUnit };
  }

  /** An unknown value counts as "as recorded". A newer version of the app can have stored it. */
  private async read<Value extends string>(
    name: keyof Choices,
    known: readonly Value[],
  ): Promise<Value | null> {
    const { value } = await this.plugin.get({ key: KEYS[name] });
    return known.find((other) => other === value) ?? null;
  }
}
