// Helpers for the tests. The app never imports this file.
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { BETA_CORE_LOADER, BetaCore, BetaCoreApi } from './core/beta-core';
import { keepAnswers } from './core/server';
import { Choices, PREFERENCES_PLUGIN, Settings } from './core/settings';

/** Requests as in the app, but answered by the test. */
export const SERVER_PROVIDERS = [
  provideHttpClient(withInterceptors([keepAnswers])),
  provideHttpClientTesting(),
];

/** Stores the settings in memory. */
export class FakePreferences {
  readonly stored: Map<string, string>;
  /** Nothing can be stored or removed. */
  isBroken = false;

  constructor(stored: Record<string, string> = {}) {
    this.stored = new Map(Object.entries(stored));
  }

  get = async ({ key }: { key: string }) => ({ value: this.stored.get(key) ?? null });

  set = async ({ key, value }: { key: string; value: string }) => {
    if (this.isBroken) throw new Error('disk full');
    this.stored.set(key, value);
  };

  remove = async ({ key }: { key: string }) => {
    if (this.isBroken) throw new Error('disk full');
    this.stored.delete(key);
  };
}

export const providePreferences = (plugin: FakePreferences) => ({
  provide: PREFERENCES_PLUGIN,
  useValue: plugin,
});

/** What the made-up `beta-core` can convert. Real results of the tables. */
const GRADES = new Map([
  ['yds 5.6 to french', ['4a', '4b']],
  ['yds 5.7 to french', ['4b', '4c']],
  ['yds 5.9 to french', ['5b', '5c']],
  ['yds 5.9? to french', ['5b', '5c']],
  ['yds 5.12a to french', ['7a+', '7a+']],
  ['yds 5.9 to uiaa', ['5+', '6']],
  ['hueco V3 to font', ['5C+', '6A+']],
]);

const LENGTHS = new Map([
  ['30 to ft', 98],
  ['18.29 to ft', 60],
  ['30 m to ft', 98],
  ['50 ft to m', 15.2],
  ['30.48 m to ft', 100],
]);

/** Calls `free` for each object that the app frees. No line has a distance unless a test says so. */
export function fakeBetaCore(
  free: () => void = () => undefined,
  lineDistance: BetaCoreApi['lineDistance'] = () => undefined,
): BetaCoreApi {
  return {
    lineDistance,
    coreVersion: () => '1.2.3',
    buildCommit: () => 'abc123',
    showGrade: (system, text, ...chosen) => {
      const systems = chosen.filter((other) => other !== undefined);
      const target = systems.find((other) => GRADES.has(`${system} ${text} to ${other}`));
      const isRecorded = !systems.length || systems.includes(system);
      if (target === undefined || isRecorded) return { isNamed: !isRecorded, free };
      const converted = GRADES.get(`${system} ${text} to ${target}`);
      return { system: target, converted, isNamed: false, free };
    },
    readLength: (text) => ({ convertTo: (unit) => LENGTHS.get(`${text} to ${unit}`), free }),
  };
}

/** The made-up `beta-core`, and settings in memory. */
export const CONVERSION_PROVIDERS = [
  { provide: BETA_CORE_LOADER, useValue: async () => fakeBetaCore() },
  { provide: PREFERENCES_PLUGIN, useFactory: () => new FakePreferences() },
];

export const loadBetaCore = () => TestBed.inject(BetaCore).load();

export async function choose(choices: Partial<Choices>): Promise<void> {
  const settings = TestBed.inject(Settings);
  const { routeGrades, boulderGrades, lengthUnit } = { ...settings.choices(), ...choices };
  await settings.choose('routeGrades', routeGrades);
  await settings.choose('boulderGrades', boulderGrades);
  await settings.choose('lengthUnit', lengthUnit);
}

/**
 * Stand-ins for what jsdom does not have: opening a dialog, capturing a pointer, and the size of an
 * element, which is the same for all elements. Returns a function that changes this size.
 */
export function provideBrowserParts(
  size = { width: 400, height: 300 },
): (size: { width: number; height: number }) => void {
  let current = size;
  const observers = new Set<() => void>();
  class FakeResizeObserver implements ResizeObserver {
    private readonly report: () => void;

    constructor(callback: ResizeObserverCallback) {
      const entry = () => ({ contentRect: current }) as ResizeObserverEntry;
      this.report = () => callback([entry()], this);
    }

    observe(): void {
      observers.add(this.report);
      this.report();
    }

    unobserve(): void {
      this.disconnect();
    }

    disconnect(): void {
      observers.delete(this.report);
    }
  }
  globalThis.ResizeObserver = FakeResizeObserver;
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  HTMLElement.prototype.setPointerCapture = () => undefined;
  return (size) => {
    current = size;
    observers.forEach((report) => report());
  };
}

/** The text without the elements that match, with exactly the spaces that the page has. */
function textWithout(selector: string, element?: Element | null): string {
  const copy = element?.cloneNode(true) as Element | undefined;
  copy?.querySelectorAll(selector).forEach((found) => found.remove());
  return (copy?.textContent ?? '').replace(/\s+/g, ' ').trim();
}

/** Only what is on the screen. */
export const visibleText = (element?: Element | null) => textWithout('.visually-hidden', element);

/** Only what a screen reader reads. */
export const spokenText = (element?: Element | null) =>
  textWithout('[aria-hidden="true"]', element);

/** The text as a reader sees it: with a space between two elements. */
export function clean(element?: Element | null): string {
  if (!element) return '';
  const nodes = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  const texts: string[] = [];
  while (nodes.nextNode()) texts.push(nodes.currentNode.textContent ?? '');
  return texts.join(' ').replace(/\s+/g, ' ').replaceAll(' ,', ',').trim();
}

export const texts = (elements: Iterable<Element>) => [...elements].map(clean);
