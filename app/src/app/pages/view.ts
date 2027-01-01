// The calculations for zooming and moving a photo. All positions are in CSS pixels from the top
// left corner of the stage, which is the part of the viewer with the photo.
import { Image } from '../core/api-types';

export interface Point {
  readonly x: number;
  readonly y: number;
}

export interface Size {
  readonly width: number;
  readonly height: number;
}

/** x and y: the top left corner of the image. */
export interface View {
  readonly scale: number;
  readonly x: number;
  readonly y: number;
}

/** From the whole photo to 8 times that size. */
const MIN_SCALE = 1;
const MAX_SCALE = 8;

/** The size of the image at scale 1, where the photo just fits into the stage. */
export function fit(photo: Size, stage: Size): Size {
  const factor = Math.min(stage.width / photo.width, stage.height / photo.height);
  return { width: photo.width * factor, height: photo.height * factor };
}

/**
 * Follows one or two fingers. The place of the photo between two fingers stays between them. More
 * fingers are ignored. `before` and `after` have the same fingers in the same order.
 */
export function move(
  view: View,
  before: readonly Point[],
  after: readonly Point[],
  stage: Size,
  image: Size,
): View {
  const [from, to] = [middle(before), middle(after)];
  const factor = distance(after) / distance(before);
  const scale = limit(view.scale * factor);
  const ratio = scale / view.scale;
  const x = to.x - (from.x - view.x) * ratio;
  const y = to.y - (from.y - view.y) * ratio;
  return inside({ scale, x, y }, stage, image);
}

/** Zooms around a position. */
export function zoom(view: View, factor: number, at: Point, stage: Size, image: Size): View {
  const scale = limit(view.scale * factor);
  const ratio = scale / view.scale;
  const x = at.x - (at.x - view.x) * ratio;
  const y = at.y - (at.y - view.y) * ratio;
  return inside({ scale, x, y }, stage, image);
}

/** The position on the photo, from 0 to 1. */
export function toPhoto(view: View, at: Point, image: Size): Point {
  return {
    x: (at.x - view.x) / (image.width * view.scale),
    y: (at.y - view.y) / (image.height * view.scale),
  };
}

/**
 * The smallest image that is as wide as the screen needs, or else the largest one. `undefined` if
 * there is none.
 */
export function chooseImage(
  images: readonly Image[],
  view: View,
  image: Size,
  pixelRatio: number,
): Image | undefined {
  // Rounded, because 426.67 CSS pixels with a ratio of 2.25 are 960 pixels of the screen.
  const needed = Math.round(image.width * view.scale * pixelRatio);
  return images.find(({ width }) => width >= needed) ?? images.at(-1);
}

/** No empty space next to a photo that is larger than the stage. A smaller one is centred. */
function inside(view: View, stage: Size, image: Size): View {
  const place = (start: number, size: number, room: number) =>
    size <= room ? (room - size) / 2 : Math.min(0, Math.max(room - size, start));
  return {
    scale: view.scale,
    x: place(view.x, image.width * view.scale, stage.width),
    y: place(view.y, image.height * view.scale, stage.height),
  };
}

function limit(scale: number): number {
  return Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale));
}

function middle([first, second = first]: readonly Point[]): Point {
  return { x: (first.x + second.x) / 2, y: (first.y + second.y) / 2 };
}

/** At least 1, so that two fingers at the same place don't divide by 0. */
function distance([first, second]: readonly Point[]): number {
  return second ? Math.max(1, Math.hypot(first.x - second.x, first.y - second.y)) : 1;
}
