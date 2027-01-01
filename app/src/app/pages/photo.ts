import { Location } from '@angular/common';
import {
  Component,
  ElementRef,
  InjectionToken,
  afterNextRender,
  computed,
  effect,
  inject,
  input,
  linkedSignal,
  signal,
  viewChild,
} from '@angular/core';
import { Router } from '@angular/router';
import { Photo, Image as PhotoImage } from '../core/api-types';
import { BetaCore } from '../core/beta-core';
import { downloadedAtOf } from '../core/download-answers';
import { Server, answerOf } from '../core/server';
import { Attribution } from '../shared/attribution';
import { ClimbRow } from '../shared/climb-row';
import { DownloadNote } from '../shared/download-note';
import { elementSize } from '../shared/element-size';
import { MARKERS } from '../shared/labels';
import { LoadState } from '../shared/load-state';
import { Mark } from '../shared/mark';
import { PageHeading } from '../shared/page-heading';
import { PhotoCredit } from '../shared/photo-credit';
import { PhotoLines, climbsOn, photoText } from '../shared/photo-lines';
import { LINES_WARNING, NOT_LOADED, NO_IMAGE } from '../shared/photo-preview';
import { Point, Size, View, chooseImage, fit, move, toPhoto, zoom } from './view';

/** Loads an image, so that it can be shown at once. Tests provide a fake one. */
export const IMAGE_LOADER = new InjectionToken<(url: string) => Promise<void>>('IMAGE_LOADER', {
  providedIn: 'root',
  factory: () => (url: string) => {
    const image = new Image();
    // As in the templates. Another request would not use the image that the browser already has.
    image.crossOrigin = 'anonymous';
    image.referrerPolicy = 'no-referrer';
    image.src = url;
    return image.decode();
  },
});

// How exactly a finger can hit something, in CSS pixels.
/** A tap chooses lines up to this distance. */
const NEAR = 24;
/** A tap also chooses the lines that are at most this much farther than the nearest one. */
const NEARLY_AS_NEAR = 8;
/** A finger that moves more than this does not tap. */
const TAP = 8;

const ZOOM_STEP = 1.5;
const KEY_STEP = 48;
/** How far an arrow key moves the photo. The view goes in the direction of the arrow. */
const KEYS: ReadonlyMap<string, Point> = new Map([
  ['ArrowLeft', { x: KEY_STEP, y: 0 }],
  ['ArrowRight', { x: -KEY_STEP, y: 0 }],
  ['ArrowUp', { x: 0, y: KEY_STEP }],
  ['ArrowDown', { x: 0, y: -KEY_STEP }],
]);

const START: View = { scale: 1, x: 0, y: 0 };
const CORNER: Point = { x: 0, y: 0 };

/** One large photo with the lines of its climbs. */
@Component({
  selector: 'app-photo',
  imports: [
    Attribution,
    ClimbRow,
    DownloadNote,
    LoadState,
    Mark,
    PageHeading,
    PhotoCredit,
    PhotoLines,
  ],
  templateUrl: './photo.html',
  styleUrl: './photo.scss',
})
export class PhotoPage {
  /** The name of the file, from the address of the page. */
  readonly file = input('');
  /** The IDs of the chosen climbs with commas between them, from the address. */
  readonly climb = input<string>();

  private readonly core = inject(BetaCore);
  private readonly loadImage = inject(IMAGE_LOADER);
  private readonly location = inject(Location);
  private readonly router = inject(Router);
  protected readonly resource = inject(Server).photo(this.file);
  protected readonly answer = answerOf(this.resource);
  protected readonly downloadedAt = downloadedAtOf(this.resource);
  private readonly photo = computed(() => this.answer()?.photo);

  private readonly dialog = viewChild.required<ElementRef<HTMLDialogElement>>('dialog');
  private readonly stageElement = viewChild<ElementRef<HTMLElement>>('stage');
  private readonly list = viewChild<ElementRef<HTMLElement>>('list');
  private readonly stage = elementSize(this.stageElement);

  constructor() {
    // Before the heading takes the focus, because opening a dialog moves it too.
    afterNextRender({ write: () => this.dialog().nativeElement.showModal() });
    effect(() => this.loadLarger());
  }

  // ---------- The climbs ----------

  protected readonly climbs = computed(() => {
    const photo = this.photo();
    if (!photo) return [];
    const older = photo.lines.filter((line) => line.is_older_than_photo);
    const ids = new Set(older.map((line) => line.climb.id));
    return climbsOn(photo).map((climb) => ({ climb, isWarned: ids.has(climb.id) }));
  });

  /** The IDs of the chosen climbs that are on the photo. */
  protected readonly chosen = computed(() => {
    const ids = new Set(this.climb()?.split(','));
    const climbs = this.climbs().map(({ climb }) => climb.id);
    return climbs.filter((id) => ids.has(id));
  });

  /** The chosen climbs, or all of them without a choice. */
  protected readonly listed = computed(() => {
    const chosen = this.chosen();
    if (!chosen.length) return this.climbs();
    return this.climbs().filter(({ climb }) => chosen.includes(climb.id));
  });

  protected readonly warning = computed(() =>
    this.climbs().some(({ isWarned }) => isWarned) ? LINES_WARNING : undefined,
  );

  /** Such as "B bolt, S sling". Only the markers that are on the photo. */
  protected readonly markers = computed(() => {
    const points = this.photo()?.lines.flatMap((line) => line.points) ?? [];
    const found = new Set(points.map((point) => point.marker));
    const markers = [...MARKERS].filter(([marker]) => found.has(marker));
    return markers.map(([, [letter, name]]) => `${letter} ${name}`).join(', ');
  });

  protected readonly text = computed(() => {
    const photo = this.photo();
    return photo ? photoText(photo) : '';
  });

  protected choose(ids: readonly string[]): void {
    void this.router.navigate([], {
      queryParams: { climb: ids.join(',') || null },
      queryParamsHandling: 'merge',
      // Going back leads to the page before the photo, and not to an earlier choice.
      replaceUrl: true,
      state: this.location.getState() ?? undefined,
    });
  }

  protected chooseAll(): void {
    this.choose([]);
    // The button is gone, and with it the focus.
    this.list()?.nativeElement.focus();
  }

  /** Chooses the climbs with a line near this position, or none. */
  private tap(at: Point): void {
    const photo = this.photo();
    if (!photo) return;
    const [view, image] = [this.view(), this.imageSize()];
    const size = { width: image.width * view.scale, height: image.height * view.scale };
    const position = toPhoto(view, at, image);
    const lines = photo.lines.flatMap((line) => {
      const distance = this.core.lineDistance(line.points, position, size);
      return distance === null ? [] : [{ id: line.climb.id, distance }];
    });
    // Without beta-core, nobody knows what is near.
    if (!lines.length) return;
    const nearest = Math.min(...lines.map(({ distance }) => distance));
    const limit = Math.min(NEAR, nearest + NEARLY_AS_NEAR);
    const near = lines.filter(({ distance }) => distance <= limit);
    this.choose([...new Set(near.map(({ id }) => id))]);
  }

  // ---------- The view ----------

  /** The size of the photo at scale 1. */
  protected readonly imageSize = computed<Size>(() => {
    const photo = this.photo();
    return photo ? fit(photo, this.stage()) : { width: 0, height: 0 };
  });

  /** Starts with the whole photo. If the stage changes, its middle stays in the middle. */
  protected readonly view = linkedSignal<{ photo?: Photo; stage: Size; image: Size }, View>({
    source: () => ({ photo: this.photo(), stage: this.stage(), image: this.imageSize() }),
    computation: ({ photo, stage, image }, previous) => {
      if (!previous || previous.source.photo !== photo || !previous.source.image.width) {
        return zoom(START, 1, CORNER, stage, image);
      }
      const { scale } = previous.value;
      const middle = toPhoto(previous.value, centre(previous.source.stage), previous.source.image);
      const { x, y } = centre(stage);
      const view = {
        scale,
        x: x - middle.x * image.width * scale,
        y: y - middle.y * image.height * scale,
      };
      return zoom(view, 1, CORNER, stage, image);
    },
  });

  protected readonly transform = computed(() => {
    const { scale, x, y } = this.view();
    return `translate(${x}px, ${y}px) scale(${scale})`;
  });

  /** Around the middle of the stage. */
  protected zoomBy(factor: number): void {
    const stage = this.stage();
    this.view.update((view) => zoom(view, factor, centre(stage), stage, this.imageSize()));
  }

  protected zoomIn(): void {
    this.zoomBy(ZOOM_STEP);
  }

  protected zoomOut(): void {
    this.zoomBy(1 / ZOOM_STEP);
  }

  protected press(event: KeyboardEvent): void {
    const step = KEYS.get(event.key);
    if (!step) return;
    event.preventDefault();
    this.view.update((view) => move(view, [CORNER], [step], this.stage(), this.imageSize()));
  }

  // ---------- The fingers ----------

  /** Where each finger is on the stage, by the ID of its pointer. */
  private readonly fingers = new Map<number, Point>();
  /**
   * The view and the fingers when the last finger came or left. Each movement is calculated from
   * there. Otherwise a photo that is centred for a moment, because it is smaller than the stage,
   * would no longer be under the fingers.
   */
  private gesture: { readonly view: View; readonly fingers: readonly Point[] } | undefined;
  /** Where the only finger started, as long as it can still be a tap. */
  private tapStart: Point | undefined;
  private readonly isMoving = signal(false);

  protected down(event: PointerEvent): void {
    if (event.button !== 0) return;
    this.stageElement()?.nativeElement.setPointerCapture(event.pointerId);
    const at = this.position(event);
    this.fingers.set(event.pointerId, at);
    this.tapStart = this.fingers.size === 1 ? at : undefined;
    this.startGesture();
    this.isMoving.set(true);
  }

  protected drag(event: PointerEvent): void {
    if (!this.fingers.has(event.pointerId)) return;
    const at = this.position(event);
    const start = this.tapStart;
    if (start && Math.hypot(at.x - start.x, at.y - start.y) > TAP) this.tapStart = undefined;
    this.fingers.set(event.pointerId, at);
    // A finger always moves a little during a tap.
    if (this.tapStart || !this.gesture) return;
    const { view, fingers } = this.gesture;
    const now = [...this.fingers.values()];
    this.view.set(move(view, fingers, now, this.stage(), this.imageSize()));
  }

  protected up(event: PointerEvent): void {
    if (!this.fingers.delete(event.pointerId)) return;
    this.startGesture();
    if (this.fingers.size) return;
    this.isMoving.set(false);
    const start = this.tapStart;
    this.tapStart = undefined;
    if (start && event.type === 'pointerup') this.tap(this.position(event));
  }

  private startGesture(): void {
    this.gesture = { view: this.view(), fingers: [...this.fingers.values()] };
  }

  private position(event: PointerEvent): Point {
    const box = this.stageElement()?.nativeElement.getBoundingClientRect();
    return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) };
  }

  // ---------- The image ----------

  /** Starts with that of the preview, which the browser already has. */
  protected readonly shown = linkedSignal<PhotoImage | undefined>(() => this.photo()?.images.at(0));
  /** The address of the last image that failed. */
  protected readonly failed = signal<string | undefined>(undefined);

  /** The image that the screen needs. It does not change during a gesture. */
  private readonly needed = linkedSignal<PhotoImage | undefined, PhotoImage | undefined>({
    source: () => {
      const images = this.photo()?.images;
      if (this.isMoving() || !images || !this.stage().width) return undefined;
      return chooseImage(images, this.view(), this.imageSize(), devicePixelRatio);
    },
    computation: (image, previous) => image ?? previous?.value,
  });

  /** The old image stays until the larger one is there, and also if that one fails. */
  private loadLarger(): void {
    const needed = this.needed();
    const photo = this.photo();
    if (!needed || !photo?.images.includes(needed)) return;
    if (needed.width <= (this.shown()?.width ?? 0)) return;
    this.loadImage(needed.url).then(
      () => {
        const isLarger = needed.width > (this.shown()?.width ?? 0);
        if (this.photo() === photo && isLarger) this.shown.set(needed);
      },
      () => undefined,
    );
  }

  /** In place of an image, or empty if there is one. */
  protected readonly imageProblem = computed(() => {
    const image = this.shown();
    if (!image) return NO_IMAGE;
    return this.failed() === image.url ? NOT_LOADED : '';
  });

  // ---------- Closing ----------

  private isClosing = false;

  /** Escape. The browser must not close the dialog, because the page would then be empty. */
  protected cancel(event: Event): void {
    event.preventDefault();
    this.close();
  }

  /** Goes to the page before, or to the start if this is the first page. */
  protected close(): void {
    if (this.isClosing) return;
    this.isClosing = true;
    const state = this.location.getState() as { hasPageBefore?: boolean } | null;
    if (state?.hasPageBefore) this.location.back();
    else void this.router.navigateByUrl('/');
  }
}

function centre({ width, height }: Size): Point {
  return { x: width / 2, y: height / 2 };
}
