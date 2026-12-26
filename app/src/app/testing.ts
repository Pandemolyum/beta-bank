// Helpers for the tests. The app never imports this file.
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { keepAnswers } from './core/server';
import { PREFERENCES_PLUGIN } from './core/settings';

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

/** The text as a reader sees it: with a space between two elements. */
export function clean(element?: Element | null): string {
  if (!element) return '';
  const nodes = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  const texts: string[] = [];
  while (nodes.nextNode()) texts.push(nodes.currentNode.textContent ?? '');
  return texts.join(' ').replace(/\s+/g, ' ').replaceAll(' ,', ',').trim();
}

export const texts = (elements: Iterable<Element>) => [...elements].map(clean);
