import { Component, computed, input, output } from '@angular/core';
import { SearchAnswer, SearchList } from '../core/api-types';
import { KeepFocus } from './keep-focus';
import { endOfList, showAllText } from './labels';
import { SearchRow } from './search-row';

/** How many entries of a list are shown, if it must not push better results far down. */
const FIRST_ENTRIES = 3;

type ListName = keyof Omit<SearchAnswer['search'], 'in_area'>;

/** In the order of the page. */
const LISTS: readonly { name: ListName; title: string; isShort: boolean }[] = [
  { name: 'areas', title: 'Areas', isShort: false },
  { name: 'climbs', title: 'Climbs', isShort: false },
  { name: 'similar', title: 'Similar names', isShort: true },
  { name: 'unclear', title: 'Unclear grade or type', isShort: true },
];

/** Of all lists together. */
export function countOf({ search }: SearchAnswer): number {
  return LISTS.reduce((sum, { name }) => sum + search[name].count, 0);
}

/** The lists of the downloads, or those of the server. */
@Component({
  selector: 'app-search-results',
  imports: [KeepFocus, SearchRow],
  template: `
    @for (list of lists(); track list.name) {
      <section appKeepFocus>
        @if (isInBlock()) {
          <h3>{{ list.title }} ({{ list.count }})</h3>
        } @else {
          <h2>{{ list.title }} ({{ list.count }})</h2>
        }
        <ul class="rows">
          @for (entry of list.entries; track (entry.climb ?? entry.area)?.id) {
            <li><app-search-row [entry]="entry" /></li>
          }
        </ul>
        @if (list.button) {
          <p class="end">
            <button type="button" (click)="opened.emit(list.name)">{{ list.button }}</button>
          </p>
        } @else if (list.end) {
          <p class="end small muted">{{ list.end }}</p>
        }
      </section>
    } @empty {
      <p class="nothing">No results</p>
    }
  `,
  styles: `
    h3 {
      margin-top: var(--space);
    }

    .end,
    .nothing {
      margin-top: var(--space-small);
    }
  `,
})
export class SearchResults {
  readonly answer = input.required<SearchAnswer>();
  /** The block has a heading of its own. */
  readonly isInBlock = input(false);
  /** The short lists that the climber has opened. */
  readonly open = input<readonly string[]>([]);

  /** The name of a short list that must be shown as a whole. */
  readonly opened = output<string>();

  protected readonly lists = computed(() => {
    const search = this.answer().search;
    return LISTS.filter(({ name }) => search[name].count > 0).map(({ name, title, isShort }) => {
      const { count, items }: SearchList = search[name];
      const isCut = isShort && count > FIRST_ENTRIES && !this.open().includes(name);
      return {
        name,
        title,
        count,
        entries: isCut ? items.slice(0, FIRST_ENTRIES) : items,
        button: isCut ? showAllText(count, items.length) : '',
        end: count > items.length ? endOfList(count, items.length) : '',
      };
    });
  });
}
