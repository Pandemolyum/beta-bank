import { Component, computed, input } from '@angular/core';
import { ClimbSummary, Photo, PhotoLine } from '../core/api-types';
import { MARKERS } from './labels';

/** Each climb on the photo once, in the order of the lines. */
export function climbsOn(photo: Photo): ClimbSummary[] {
  return [...new Map(photo.lines.map(({ climb }) => [climb.id, climb])).values()];
}

/** The text of the image. The lines are hidden from a screen reader. */
export function photoText(photo: Photo): string {
  const count = climbsOn(photo).length;
  return count === 1 ? 'Photo with 1 climb' : `Photo with ${count} climbs`;
}

/**
 * The lines of all climbs, as a layer of its own over the image. The photo and the lines have
 * different licenses, so they are never merged into one file.
 */
@Component({
  selector: 'app-photo-lines',
  host: { '[style.--scale]': 'scale()', 'aria-hidden': 'true' },
  template: `
    <svg
      [attr.viewBox]="'0 0 ' + photo().width + ' ' + photo().height"
      preserveAspectRatio="none"
      focusable="false"
    >
      @for (line of lines(); track line.key) {
        <g class="line" [class.chosen]="line.isChosen" [attr.data-climb]="line.climb">
          @for (part of line.parts; track $index) {
            <path class="edge" [class.dotted]="part.isDotted" [attr.d]="part.path" />
          }
          @for (part of line.parts; track $index) {
            <path class="course" [class.dotted]="part.isDotted" [attr.d]="part.path" />
          }
        </g>
      }
      <!-- Above all lines, so that no line of another climb hides a bolt or an anchor. -->
      @for (line of lines(); track line.key) {
        <g [class]="line.isChosen ? 'markers of-chosen' : 'markers'">
          @for (circle of line.circles; track $index) {
            <g class="marker" [attr.transform]="circle.place + ' scale(' + pixel() + ')'">
              <circle [attr.r]="circle.radius" />
              @if (circle.letter) {
                <text y="0.35em">{{ circle.letter }}</text>
              }
            </g>
          }
        </g>
      }
    </svg>
  `,
  // `non-scaling-stroke` keeps the width of a line independent of the viewBox, but not of the CSS
  // zoom of the layer. So the widths are divided by it.
  styles: `
    :host,
    svg {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
    }

    :host {
      pointer-events: none;
    }

    svg {
      display: block;
      overflow: visible;
    }

    .line,
    .markers {
      --width: var(--line-width);
      --color: var(--line-color);
    }

    .chosen,
    .of-chosen {
      --width: var(--line-chosen-width);
      --color: var(--line-chosen-color);
    }

    path {
      fill: none;
      stroke-linecap: round;
      stroke-linejoin: round;
      vector-effect: non-scaling-stroke;
    }

    .edge {
      stroke: var(--line-edge-color);
      stroke-width: calc((var(--width) + 2 * var(--line-edge-width)) / var(--scale));
    }

    .course {
      stroke: var(--color);
      stroke-width: calc(var(--width) / var(--scale));
    }

    /* Round ends make a dot of each dash without a length. */
    .dotted {
      stroke-dasharray: 0 calc((var(--width) + 5px) / var(--scale));
    }

    circle {
      fill: var(--color);
      stroke: var(--line-edge-color);
      stroke-width: var(--line-edge-width);
    }

    text {
      fill: var(--line-text-color);
      font-size: 11px;
      font-weight: 700;
      text-anchor: middle;
    }
  `,
})
export class PhotoLines {
  readonly photo = input.required<Photo>();
  /** The IDs of the climbs whose lines are highlighted. */
  readonly chosen = input<readonly string[]>([]);
  /** The width of the photo in pixels of the screen, with the zoom. */
  readonly shownWidth = input.required<number>();
  /** The CSS zoom of the layer. */
  readonly scale = input(1);

  /** One pixel of the screen in the units of the photo. */
  protected readonly pixel = computed(() => {
    const width = this.shownWidth();
    return width > 0 ? this.photo().width / width : 0;
  });

  protected readonly lines = computed(() => {
    const photo = this.photo();
    const chosen = new Set(this.chosen());
    const lines = photo.lines.map((line) => ({
      key: `${line.source} ${line.tag}`,
      climb: line.climb.id,
      isChosen: chosen.has(line.climb.id),
      parts: parts(line, photo),
      circles: circles(line, photo),
    }));
    // The highlighted lines are the last ones, so that no other line covers a part that they
    // share.
    return [...lines.filter((line) => !line.isChosen), ...lines.filter((line) => line.isChosen)];
  });
}

/** The line in parts that are all dotted or not at all. */
function parts({ points }: PhotoLine, photo: Photo) {
  const parts: { isDotted: boolean; path: string }[] = [];
  const place = (index: number) =>
    `${points[index].x * photo.width} ${points[index].y * photo.height}`;
  for (let index = 1; index < points.length; index++) {
    const isDotted = points[index - 1].is_dotted_after;
    const last = parts.at(-1);
    if (last?.isDotted === isDotted) last.path += `L${place(index)}`;
    else parts.push({ isDotted, path: `M${place(index - 1)}L${place(index)}` });
  }
  return parts;
}

/** Sizes in pixels of the screen. */
const MARKER_RADIUS = 8;
/** A line with one point has nothing else to show. */
const SINGLE_RADIUS = 12;

function circles({ points }: PhotoLine, photo: Photo) {
  const isSingle = points.length === 1;
  return points.flatMap(({ x, y, marker }) =>
    marker === null && !isSingle
      ? []
      : [
          {
            place: `translate(${x * photo.width} ${y * photo.height})`,
            radius: isSingle ? SINGLE_RADIUS : MARKER_RADIUS,
            letter: marker === null ? undefined : MARKERS.get(marker)?.[0],
          },
        ],
  );
}
