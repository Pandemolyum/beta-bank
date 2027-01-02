import { Location } from '@angular/common';
import {
  Component,
  DOCUMENT,
  DestroyRef,
  ElementRef,
  computed,
  effect,
  inject,
  linkedSignal,
  signal,
  untracked,
  viewChild,
} from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { BetaCore } from '../core/beta-core';
import type { SearchAnswer } from '../core/api-types';
import { Downloads, SearchedDownloads } from '../core/downloads';
import { MAX_TEXT, SearchQuestion, isEmpty, readQuestion, toParams } from '../core/search-question';
import { Server, answerOf, isNoAnswer } from '../core/server';
import { Attribution } from '../shared/attribution';
import { DownloadNote } from '../shared/download-note';
import { elementSize } from '../shared/element-size';
import { KeepFocus } from '../shared/keep-focus';
import { resultCount } from '../shared/labels';
import { Mark } from '../shared/mark';
import { PageHeading } from '../shared/page-heading';
import { SearchFilters } from '../shared/search-filters';
import { SearchResults, countOf } from '../shared/search-results';

/** The address and the server follow this long after the last key. */
const PAUSE_MS = 250;

/** The headings of the two blocks. */
const DOWNLOADS = 'In your downloads';
const SERVER = 'Outside your downloaded areas';

/** What the server is asked. */
interface Asked {
  readonly question: SearchQuestion;
  readonly without: readonly string[];
}

/** What the climber has opened on the page. */
interface View {
  readonly open: readonly string[];
  readonly hasOpenFilters: boolean;
}

/**
 * Finds climbs and areas in the downloads, and below them on the server. The page owns the question,
 * and its address follows. So the back button and a copied address lead to the same results.
 */
@Component({
  selector: 'app-search',
  imports: [
    Attribution,
    DownloadNote,
    KeepFocus,
    Mark,
    PageHeading,
    RouterLink,
    SearchFilters,
    SearchResults,
  ],
  templateUrl: './search.html',
  styleUrl: './search.scss',
})
export class SearchPage {
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly location = inject(Location);
  private readonly downloads = inject(Downloads);
  private readonly core = inject(BetaCore);

  protected readonly maxText = MAX_TEXT;
  protected readonly headings = { downloads: DOWNLOADS, server: SERVER };

  protected readonly question = signal(this.readAddress());
  /** The question that is in the address. */
  private readonly addressed = signal(this.question());
  protected readonly isSettled = computed(
    () => textOf(this.question()) === textOf(this.addressed()),
  );
  private pause: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    const document = inject(DOCUMENT);
    // Before the link that was tapped leads away. So the back button never leads to an older text.
    const leave = (event: Event) => {
      if (event.target instanceof Element && event.target.closest('a')) this.keepAddress();
    };
    document.addEventListener('click', leave, { capture: true });
    inject(DestroyRef).onDestroy(() => {
      clearTimeout(this.pause);
      document.removeEventListener('click', leave, { capture: true });
    });

    this.route.queryParamMap.pipe(takeUntilDestroyed()).subscribe(() => {
      const question = this.readAddress();
      // The page has written it itself. The router cancels an older change for a newer one.
      if (textOf(question) === textOf(this.addressed())) return;
      clearTimeout(this.pause);
      this.question.set(question);
      this.addressed.set(question);
      const { open, hasOpenFilters } = this.savedView();
      this.open.set(open);
      this.hasOpenFilters.set(hasOpenFilters);
    });

    // Also an empty question, so that the index is there before the first key.
    effect(() => {
      const question = this.question();
      const result = this.downloads.search(question);
      untracked(() => {
        if (!(result instanceof Promise)) return this.found.set({ question, result });
        void result.then((result) => {
          if (this.question() === question) this.found.set({ question, result });
        });
      });
    });
  }

  // ---------- The question ----------

  protected typed(q: string): void {
    this.ask({ ...this.question(), q });
    this.pause = setTimeout(() => this.writeAddress(), PAUSE_MS);
  }

  /** A filter or the limit. */
  protected chosen(question: SearchQuestion): void {
    this.ask(question);
    this.writeAddress();
  }

  protected searchEverywhere(): void {
    this.chosen({ ...this.question(), in: null });
  }

  private ask(question: SearchQuestion): void {
    clearTimeout(this.pause);
    this.question.set(question);
    this.open.set([]);
  }

  private readAddress(): SearchQuestion {
    const { queryParamMap } = this.route.snapshot;
    return readQuestion(queryParamMap, (system) => this.core.gradeSteps(system));
  }

  private writeAddress(): void {
    const question = this.question();
    if (textOf(question) === textOf(this.addressed())) return;
    this.addressed.set(question);
    void this.router.navigate([], {
      relativeTo: this.route,
      queryParams: toParams(question),
      replaceUrl: true,
      // The router would go to the top after each change.
      scroll: 'manual',
      // It replaces the whole state.
      state: this.view(),
    });
  }

  /**
   * With what is open now. At once, and without the router, which already goes to another page. The
   * server is not asked, because the page that comes back asks it.
   */
  private keepAddress(): void {
    const queryParams = toParams(this.question());
    const tree = this.router.createUrlTree([], { relativeTo: this.route, queryParams });
    this.saveView(this.router.serializeUrl(tree));
  }

  // ---------- The downloads ----------

  /** The last result of the downloads, and its question. */
  private readonly found = signal<
    { readonly question: SearchQuestion; readonly result: SearchedDownloads | null } | undefined
  >(undefined);

  /** `undefined` while the index is made. `null` if there are no downloads. */
  protected readonly searched = computed(() => {
    const found = this.found();
    if (found?.question === this.question()) return found.result;
    return this.downloads.isAvailable ? undefined : null;
  });

  // ---------- The server ----------

  private readonly asked = computed<Asked | undefined>(
    () => {
      const question = this.addressed();
      const found = this.found();
      // The downloads say first if the server is needed, and what it can leave out.
      if (!found || found.question.in !== question.in || isEmpty(question)) return undefined;
      if (found.result?.isComplete) return undefined;
      // The server can know the area under a newer ID, and would leave out all of it.
      const isUnknown = !!question.in && !found.result?.answer?.search.in_area;
      return { question, without: isUnknown ? [] : (found.result?.areas ?? []) };
    },
    { equal: isSame },
  );
  protected readonly resource = inject(Server).search(this.asked);
  private readonly answer = answerOf(this.resource);

  /** Never older results: while it is asked, there is no answer. */
  protected readonly server = computed(() => {
    const isAsked = this.isSettled() && !!this.asked();
    if (!isAsked || this.resource.isLoading()) return { isWorking: true };
    const error = this.resource.error();
    if (error) {
      const problem = isNoAnswer(error) ? "Can't reach the server." : 'The server has a problem.';
      return { problem };
    }
    return { answer: this.answer() };
  });

  private readonly serverBlock = viewChild<ElementRef<HTMLElement>>('serverBlock');
  private readonly serverSize = elementSize(this.serverBlock);
  /**
   * While the server is asked, its block stays as high as its last results. Otherwise the page would
   * get shorter, and the browser would move it.
   */
  protected readonly keptHeight = linkedSignal<
    { isWorking: boolean; height: number },
    number | null
  >({
    source: () => ({
      isWorking: !!this.server().isWorking,
      height: this.serverSize().height,
    }),
    computation: ({ isWorking }, previous) => {
      if (!isWorking) return null;
      return previous?.source.isWorking ? previous.value : (previous?.source.height ?? null);
    },
  });

  // ---------- What the page shows ----------

  protected readonly isNothingAsked = computed(() => isEmpty(this.question()));

  /** Nobody knows the area of the limit. */
  protected readonly isNowhere = computed(() => {
    const answer = this.server().answer;
    const isUnknown = !!this.question().in && !!answer && !answer.search.in_area;
    return isUnknown && !this.searched()?.answer?.search.in_area;
  });

  /**
   * The downloads have nothing to say if only the server can know the area. It is then asked for
   * everything, so its results can also be in a downloaded area.
   */
  protected readonly hasDownloads = computed(() => {
    const searched = this.searched();
    if (searched === null) return false;
    const answer = searched?.answer;
    return !(this.question().in && answer && !answer.search.in_area);
  });

  protected readonly hasServer = computed(() => {
    const searched = this.searched();
    // As long as the index is made, nobody knows if the limit needs the server.
    return searched === undefined ? !this.question().in : !searched?.isComplete;
  });
  protected readonly hasHeadings = computed(() => this.hasDownloads() && this.hasServer());

  /** The name of the limit, as soon as one of the two knows it. */
  protected readonly limitName = computed(() => {
    const answers = [this.searched()?.answer, this.server().answer];
    return answers.find((answer) => answer?.search.in_area)?.search.in_area?.name ?? 'this area';
  });

  /** For screen readers. Follows the address, so that it is not read after each key. */
  protected readonly spoken = linkedSignal<{ isSettled: boolean; text: string }, string>({
    source: () => ({ isSettled: this.isSettled(), text: this.counts() }),
    computation: ({ isSettled, text }, previous) => (isSettled ? text : (previous?.value ?? '')),
  });

  private readonly counts = computed(() => {
    if (this.isNothingAsked() || this.isNowhere()) return '';
    const text = (block: string, answer: SearchAnswer | null | undefined) =>
      answer ? [`${this.hasHeadings() ? `${block}: ` : ''}${resultCount(countOf(answer))}`] : [];
    return [
      ...text(DOWNLOADS, this.hasDownloads() ? this.searched()?.answer : undefined),
      ...text(SERVER, this.hasServer() ? this.server().answer : undefined),
    ].join('. ');
  });

  /** For the names and grades on the page. */
  protected readonly source = computed(() => this.searched()?.answer ?? this.server().answer);

  // ---------- What is open ----------

  // In the state of the history. Otherwise the page would have another height after going back, and
  // other results at the old position.

  /** Such as `server similar`. */
  protected readonly open = signal(this.savedView().open);
  protected readonly hasOpenFilters = signal(this.savedView().hasOpenFilters);
  protected readonly openInDownloads = computed(() => this.openIn('downloads'));
  protected readonly openInServer = computed(() => this.openIn('server'));

  protected openList(block: 'downloads' | 'server', list: string): void {
    this.open.update((open) => [...open, `${block} ${list}`]);
    this.saveView();
  }

  protected toggleFilters(isOpen: boolean): void {
    this.hasOpenFilters.set(isOpen);
    this.saveView();
  }

  private openIn(block: string): readonly string[] {
    const lists = this.open().map((name) => name.split(' '));
    return lists.filter(([other]) => other === block).map(([, list]) => list);
  }

  private view(): View {
    return { open: this.open(), hasOpenFilters: this.hasOpenFilters() };
  }

  /** The rest of the state is that of the router. */
  private saveView(address = this.location.path()): void {
    const state = this.location.getState() as object | null;
    this.location.replaceState(address, '', { ...state, ...this.view() });
  }

  private savedView(): View {
    const state = (this.location.getState() ?? {}) as Partial<Record<keyof View, unknown>>;
    const open = Array.isArray(state.open) ? state.open : [];
    return {
      open: open.filter((name) => typeof name === 'string'),
      hasOpenFilters: state.hasOpenFilters === true,
    };
  }
}

/** Two questions with the same text are the same. */
function textOf(question: SearchQuestion): string {
  return new URLSearchParams(toParams(question)).toString();
}

/** So that a new answer of the downloads does not ask the server again. */
function isSame(one: Asked | undefined, other: Asked | undefined): boolean {
  if (!one || !other) return one === other;
  return (
    textOf(one.question) === textOf(other.question) && one.without.join() === other.without.join()
  );
}
