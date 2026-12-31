import { Component, ElementRef, computed, input, linkedSignal, viewChild } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Photo } from '../core/api-types';
import { elementSize } from './element-size';
import { Mark } from './mark';
import { PhotoCredit } from './photo-credit';
import { PhotoLines, photoText } from './photo-lines';

export const NOT_LOADED = 'This photo could not be loaded.';
/** Our server had no copy of it. */
export const NO_IMAGE = 'There is no image of this photo in your download.';
export const LINES_WARNING =
  'This photo is newer than some of its lines. They may be in the wrong place.';

/** A photo with its lines on the page of a climb or an area. A tap opens the viewer. */
@Component({
  selector: 'app-photo-preview',
  imports: [Mark, PhotoCredit, PhotoLines, RouterLink],
  template: `
    @let image = photo().images.at(0);
    <a
      #link
      routerLink="/photo"
      [queryParams]="{ file: photo().file, climb: climb() }"
      [state]="{ hasPageBefore: true }"
      [style.aspect-ratio]="photo().width + ' / ' + photo().height"
    >
      @if (!image || hasFailed()) {
        <span class="not-loaded">{{ image ? notLoaded : noImage }}</span>
        <span class="visually-hidden">{{ text() }}</span>
      } @else {
        <img
          crossorigin="anonymous"
          referrerpolicy="no-referrer"
          loading="lazy"
          [width]="image.width"
          [height]="image.height"
          [alt]="text()"
          [src]="image.url"
          (error)="hasFailed.set(true)"
        />
        <app-photo-lines [photo]="photo()" [chosen]="chosen()" [shownWidth]="size().width" />
      }
    </a>
    @if (warning(); as warning) {
      <p>
        <app-mark>{{ warning }}</app-mark>
      </p>
    }
    <app-photo-credit [photo]="photo()" />
  `,
  styles: `
    :host {
      display: block;
      margin-bottom: var(--space);
    }

    a {
      position: relative;
      display: block;
      min-height: var(--touch-height);
      border-radius: var(--radius);
      background: var(--color-border);
      color: var(--color-text);
    }

    /* Only the image has round corners. A marker at its edge must not be cut off. */
    img {
      display: block;
      width: 100%;
      height: 100%;
      border-radius: var(--radius);
    }

    .not-loaded {
      position: absolute;
      inset: 0;
      display: flex;
      align-items: center;
      justify-content: center;
      padding: var(--space-small);
      text-align: center;
    }

    p {
      margin-top: var(--space-small);
    }
  `,
})
export class PhotoPreview {
  readonly photo = input.required<Photo>();
  /** The ID of the climb whose page this is, or `null` on the page of an area. */
  readonly climb = input.required<string | null>();

  private readonly link = viewChild<unknown, ElementRef<HTMLElement>>('link', { read: ElementRef });
  protected readonly size = elementSize(this.link);
  /** Another photo gets a new try. */
  protected readonly hasFailed = linkedSignal({
    source: () => this.photo().images.at(0)?.url,
    computation: () => false,
  });

  protected readonly text = computed(() => photoText(this.photo()));
  protected readonly chosen = computed(() => {
    const climb = this.climb();
    return climb === null ? [] : [climb];
  });

  protected readonly warning = computed(() => {
    const climb = this.climb();
    const older = this.photo().lines.filter((line) => line.is_older_than_photo);
    if (climb === null) return older.length ? LINES_WARNING : undefined;
    // The lines of other climbs have their warning on their own pages and in the viewer.
    return older.some((line) => line.climb.id === climb)
      ? 'This photo is newer than the last edit of this climb. The line may be in the wrong place.'
      : undefined;
  });

  protected readonly notLoaded = NOT_LOADED;
  protected readonly noImage = NO_IMAGE;
}
