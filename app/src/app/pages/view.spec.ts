import { Point, Size, View, chooseImage, fit, move, toPhoto, zoom } from './view';

const STAGE: Size = { width: 400, height: 300 };
/** Fills the stage exactly. */
const IMAGE: Size = { width: 400, height: 300 };
/** Only 100 pixels high at scale 1. */
const WIDE: Size = { width: 400, height: 100 };
const WHOLE: View = { scale: 1, x: 0, y: 0 };

function expectClose(found: Point, expected: Point) {
  expect(found.x).toBeCloseTo(expected.x, 9);
  expect(found.y).toBeCloseTo(expected.y, 9);
}

describe('fit', () => {
  it('makes the photo as large as the stage allows', () => {
    expect(fit({ width: 4000, height: 1000 }, STAGE)).toEqual(WIDE);
    expect(fit({ width: 1000, height: 2000 }, STAGE)).toEqual({ width: 150, height: 300 });
  });
});

describe('move', () => {
  it('keeps the place between two fingers between them', () => {
    const before = [
      { x: 180, y: 150 },
      { x: 220, y: 150 },
    ];
    const after = [
      { x: 130, y: 160 },
      { x: 250, y: 160 },
    ];
    const view = move(WHOLE, before, after, STAGE, IMAGE);
    expect(view.scale).toBe(3);
    expectClose(
      toPhoto(view, { x: 190, y: 160 }, IMAGE),
      toPhoto(WHOLE, { x: 200, y: 150 }, IMAGE),
    );
  });

  it('follows one finger, and stops at the edges', () => {
    const view: View = { scale: 2, x: -200, y: -100 };
    const drag = (x: number, y: number) =>
      move(view, [{ x: 100, y: 100 }], [{ x: 100 + x, y: 100 + y }], STAGE, IMAGE);
    expect(drag(30, -20)).toEqual({ scale: 2, x: -170, y: -120 });
    // The image has 800 × 600 pixels, so its corner is between -400 and 0, and -300 and 0.
    expect(drag(999, 999)).toEqual({ scale: 2, x: 0, y: 0 });
    expect(drag(-999, -999)).toEqual({ scale: 2, x: -400, y: -300 });
  });

  it('centres a photo that is smaller than the stage', () => {
    const drag = (view: View) => move(view, [{ x: 0, y: 0 }], [{ x: 50, y: 50 }], STAGE, WIDE);
    expect(drag(WHOLE)).toEqual({ scale: 1, x: 0, y: 100 });
    // Twice as large it is still not as high as the stage, but wider.
    expect(drag({ scale: 2, x: -100, y: 50 })).toEqual({ scale: 2, x: -50, y: 50 });
  });

  it('never zooms out of its limits, or by nothing', () => {
    const at = (gap: number) => [
      { x: 200 - gap / 2, y: 150 },
      { x: 200 + gap / 2, y: 150 },
    ];
    expect(move(WHOLE, at(10), at(400), STAGE, IMAGE).scale).toBe(8);
    expect(move(WHOLE, at(400), at(10), STAGE, IMAGE)).toEqual(WHOLE);
    const { scale, x, y } = move(WHOLE, at(0), at(0), STAGE, IMAGE);
    expect([scale, x, y].every(Number.isFinite)).toBe(true);
  });

  it('ignores a third finger', () => {
    const two = [
      { x: 100, y: 100 },
      { x: 200, y: 200 },
    ];
    const third = [...two, { x: 5, y: 5 }];
    const moved = [...two, { x: 300, y: 5 }];
    expect(move(WHOLE, third, moved, STAGE, IMAGE)).toEqual(WHOLE);
  });
});

describe('zoom', () => {
  it('keeps the position under it, between 1 and 8 times the size', () => {
    const at = { x: 100, y: 200 };
    const view = zoom(WHOLE, 1.5, at, STAGE, IMAGE);
    expect(view.scale).toBe(1.5);
    expectClose(toPhoto(view, at, IMAGE), toPhoto(WHOLE, at, IMAGE));
    expect(zoom(view, 100, at, STAGE, IMAGE).scale).toBe(8);
    expect(zoom(view, 0.01, at, STAGE, IMAGE)).toEqual(WHOLE);
  });
});

describe('chooseImage', () => {
  const images = [960, 1920, 3840].map((width) => ({ width, height: width, url: `${width}` }));
  const choose = (scale: number, pixelRatio: number, width = 400) =>
    chooseImage(images, { scale, x: 0, y: 0 }, { width, height: 300 }, pixelRatio)?.width;

  it('takes the smallest one that is as wide as the screen needs', () => {
    expect(choose(1, 2)).toBe(960);
    expect(choose(2, 2)).toBe(1920);
    expect(choose(4.8, 2)).toBe(3840);
    // Exactly as wide, although 426.67 × 2.25 is a little more than 960.
    expect(choose(1, 2.25, 426.67)).toBe(960);
  });

  it('takes the largest one if none is wide enough', () => {
    expect(choose(8, 3)).toBe(3840);
  });

  it('takes none if a download has no image', () => {
    expect(chooseImage([], WHOLE, IMAGE, 1)).toBeUndefined();
  });
});
