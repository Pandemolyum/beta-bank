import { Location, formatDate } from '@angular/common';
import {
  Component,
  DestroyRef,
  ElementRef,
  LOCALE_ID,
  computed,
  effect,
  inject,
  input,
  linkedSignal,
  signal,
  untracked,
  viewChild,
} from '@angular/core';
import { RouterLink } from '@angular/router';
import type { MapFile, Place } from '../core/api-types';
import { Downloads, sourceOf } from '../core/downloads';
import { readMapName } from '../core/map-name';
import { answerOf, isNoAnswer } from '../core/server';
import { Settings } from '../core/settings';
import { Crag, MapData } from '../map/map-data';
import { MapTiles } from '../map/map-tiles';
import { MAP_VIEW, MapProblem, MapViewApi, View } from '../map/map-view';
import { Attribution } from '../shared/attribution';
import { CragRow } from '../shared/crag-row';
import { elementSize } from '../shared/element-size';
import { NO_MAP } from '../shared/labels';
import { LoadState } from '../shared/load-state';
import { Mark } from '../shared/mark';
import { PageHeading } from '../shared/page-heading';

/** The page waits for the list of downloads, but not longer. */
const LIST_TIMEOUT_MS = 3000;

const LABEL = 'Map of the crags. All crags are also in the lists of areas.';

/** Why the map does not show the position of the climber. */
const POSITION_TEXTS: Partial<Record<MapProblem, string>> = {
  'not allowed':
    'Beta Bank may not use your location. You can allow it in the settings of your phone.',
  'no position':
    'Your position is not known yet. Check that the location of your phone is on, and that Beta Bank may use the precise location.',
};

/** The crags as points on a map with roads, paths and cliffs. */
@Component({
  selector: 'app-map',
  imports: [Attribution, CragRow, LoadState, Mark, PageHeading, RouterLink],
  templateUrl: './map.html',
  styleUrl: './map.scss',
})
export class MapPage {
  /** The ID of the chosen area, from the address of the page. */
  readonly area = input<string>();

  private readonly downloads = inject(Downloads);
  private readonly tiles = inject(MapTiles);
  private readonly createView = inject(MAP_VIEW);
  private readonly choices = inject(Settings).choices;
  private readonly location = inject(Location);
  private readonly locale = inject(LOCALE_ID);

  private readonly data = inject(MapData).load();
  protected readonly resource = this.data.resource;
  private readonly answer = answerOf(this.resource);

  private readonly container = viewChild<ElementRef<HTMLElement>>('map');
  private readonly credit = viewChild<ElementRef<HTMLElement>>('credit');
  /** The scale is above it. */
  protected readonly creditSize = elementSize(this.credit);

  private readonly view = signal<MapViewApi | undefined>(undefined);
  private readonly problem = signal<MapProblem | undefined>(undefined);
  protected readonly isNotDrawn = computed(() => this.problem() === 'not drawn');
  protected readonly positionNote = computed(() => {
    const problem = this.problem();
    return problem && POSITION_TEXTS[problem];
  });

  constructor() {
    const destroyed = inject(DestroyRef);
    const timer = setTimeout(() => this.hasWaited.set(true), LIST_TIMEOUT_MS);
    const online = () => this.reconnect();
    window.addEventListener('online', online);
    destroyed.onDestroy(() => {
      clearTimeout(timer);
      window.removeEventListener('online', online);
      this.tiles.clear();
    });

    // First, so that the map finds its first tiles.
    effect(() => {
      this.tiles.use(this.data.files());
      untracked(this.view)?.reloadTiles();
    });
    effect((onCleanup) => {
      const container = this.container()?.nativeElement;
      const start = this.start();
      if (!container || !start) return;
      let isGone = false;
      onCleanup(() => {
        isGone = true;
        untracked(this.view)?.remove();
        this.view.set(undefined);
      });
      untracked(() => this.draw(container, start)).then(
        (view) => (isGone ? view.remove() : this.view.set(view)),
        (error: unknown) => {
          console.error(error);
          if (!isGone) this.problem.set('not drawn');
        },
      );
    });
    effect(() => this.view()?.setCrags(this.data.crags()));
  }

  private draw(container: HTMLElement, start: View | readonly Crag[]): Promise<MapViewApi> {
    return this.createView({
      container,
      start,
      label: LABEL,
      unit: this.choices().lengthUnit ?? 'm',
      tile: (zoom, x, y) => this.tiles.tile(zoom, x, y),
      chosen: (ids) => this.chosenIds.set(ids),
      moved: (view) => this.remember(view),
      failed: (problem) => this.problem.set(problem),
      located: () => this.problem.set(undefined),
    });
  }

  /** There is a network again. */
  private reconnect(): void {
    if (this.resource.error()) this.resource.reload();
    this.view()?.reloadTiles();
  }

  // ---------- The first view ----------

  private readonly hasWaited = signal(false);
  /** In a browser, there are no downloads to wait for. */
  private readonly isListKnown = computed(
    () =>
      !this.downloads.isAvailable || this.downloads.listState() !== 'reading' || this.hasWaited(),
  );

  /** The ID as in the downloads. */
  private readonly areaId = computed(() => this.area()?.toLowerCase());

  /** Those of the chosen area. */
  private readonly ownCrags = computed(() => {
    const area = this.areaId();
    if (!area) return [];
    return this.data.crags().filter(({ id, above }) => id === area || above.includes(area));
  });

  /** What the map would start with now. `undefined` if it must wait. */
  private readonly nextStart = computed<View | readonly Crag[] | undefined>(() => {
    if (!this.isListKnown()) return undefined;
    const own = this.ownCrags();
    const isOnPhone = own.some(({ downloadedAt }) => downloadedAt !== null);
    const hasFailed = this.resource.error() !== undefined && !this.resource.isLoading();
    if (!isOnPhone && !this.answer() && !hasFailed) return undefined;
    const crags = own.length ? own : this.data.crags();
    if (hasFailed && !crags.length) return undefined;
    return this.savedView() ?? crags;
  });

  /** Never changes for the same area, so that the view stays when the server answers later. */
  protected readonly start = linkedSignal<
    { area: string | undefined; next: View | readonly Crag[] | undefined },
    View | readonly Crag[] | undefined
  >({
    source: () => ({ area: this.areaId(), next: this.nextStart() }),
    computation: ({ area, next }, previous) =>
      previous?.value && previous.source.area === area ? previous.value : next,
  });

  /** Without any crag, the usual error is shown in place of the map. */
  protected readonly hasProblem = computed(
    () =>
      !this.start() &&
      this.isListKnown() &&
      this.resource.error() !== undefined &&
      !this.resource.isLoading(),
  );

  // ---------- The back button ----------

  /** From the state of the history, if the climber comes back. */
  private savedView(): View | undefined {
    const { view } = (this.location.getState() ?? {}) as { view?: Partial<View> };
    const isView = [view?.latitude, view?.longitude, view?.zoom].every(Number.isFinite);
    return isView ? (view as View) : undefined;
  }

  /** Not in the address, which must never contain a position. */
  private remember(view: View): void {
    const state = this.location.getState() as object | null;
    this.location.replaceState(this.location.path(), '', { ...state, view });
  }

  // ---------- The crags ----------

  private readonly chosenIds = signal<readonly string[]>([]);
  /** Those near the last tap. */
  protected readonly chosen = computed(() => {
    const ids = this.chosenIds();
    return this.data.crags().filter(({ id }) => ids.includes(id));
  });

  // ---------- The texts ----------

  /** What the climber must know about the map of the chosen area. */
  protected readonly mapNote = computed(() => {
    const area = this.areaId();
    if (!area) return undefined;
    // The newest one is first.
    const inside = this.downloads
      .list()
      .filter(({ state, info }) => state !== 'unreadable' && info?.contents.ids.includes(area));
    if (inside.some(({ mapCount }) => mapCount)) return undefined;
    const answer = this.answer();
    const isOnServer = this.ownCrags().some(({ place }) =>
      answer?.maps.some((file) => isOn(place, file)),
    );
    const [download] = inside;
    if (download?.mapCount === null) {
      const name = download.info?.contents.name ?? 'this area';
      return { text: `Your download of ${name} has no map yet.`, canUpdate: true };
    }
    if (!isOnServer && this.ownCrags().length && (answer || download)) return { text: NO_MAP };
    if (this.downloads.isAvailable && !download) {
      return { text: 'This map needs a network. Download this area to use it offline.' };
    }
    return undefined;
  });

  /** If only the downloads are on the map, although it may be needed for more. */
  protected readonly serverNote = computed(() => {
    const error = this.resource.error();
    if (!error || this.resource.isLoading()) return undefined;
    const reason = isNoAnswer(error) ? "Can't reach the server." : 'The server has a problem.';
    return `${reason} The map shows only your downloads.`;
  });

  protected readonly isWithoutCrags = computed(
    () => !!this.areaId() && !!this.answer() && !this.ownCrags().length,
  );

  /** Of the oldest map that is drawn. */
  protected readonly mapDate = computed(() => {
    const names = this.data
      .files()
      .map((source) => readMapName(source.isOnPhone ? source.name : source.file.name));
    // The phone is first, and its map is drawn in place of that of the server.
    const times = new Map<string, string>();
    for (const name of names) {
      if (name && !times.has(name.region)) times.set(name.region, name.time);
    }
    const [oldest] = [...times.values()].sort();
    if (!oldest) return undefined;
    const day = `${oldest.slice(0, 4)}-${oldest.slice(4, 6)}-${oldest.slice(6, 8)}T00:00:00Z`;
    return formatDate(day, 'd MMM y', this.locale, 'UTC');
  });

  /** For the crags, from the server or a download. */
  protected readonly source = computed(() => this.answer() ?? sourceOf(this.downloads.list()));
}

function isOn({ latitude, longitude }: Place, { south, west, north, east }: MapFile): boolean {
  return latitude >= south && latitude <= north && longitude >= west && longitude <= east;
}
