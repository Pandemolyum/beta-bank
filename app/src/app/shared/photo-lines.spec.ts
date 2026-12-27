import { TestBed } from '@angular/core/testing';
import photoFile from '../../../../fixtures/api/photo.json';
import { Photo, PhotoLine } from '../core/api-types';
import { PhotoLines, climbsOn, photoText } from './photo-lines';

const photo: Photo = photoFile.photo;
const [long, right] = photo.lines;

async function render(inputs: Record<string, unknown> = {}) {
  const fixture = TestBed.createComponent(PhotoLines);
  const all = { photo, shownWidth: 400, ...inputs };
  for (const [name, value] of Object.entries(all)) fixture.componentRef.setInput(name, value);
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

const withLines = (lines: PhotoLine[]): Photo => ({ ...photo, lines });
const names = (page: HTMLElement) =>
  [...page.querySelectorAll('.line')].map((line) => line.getAttribute('data-climb'));

describe('PhotoLines', () => {
  it('draws the highlighted lines last, so that they are on top of the others', async () => {
    expect(names(await render())).toEqual([long.climb.id, right.climb.id]);
    const page = await render({ chosen: [long.climb.id] });
    expect(names(page)).toEqual([right.climb.id, long.climb.id]);
    expect(page.querySelectorAll('.chosen')).toHaveLength(1);
  });

  it('has a dark edge below each part, and dots where the tag says so', async () => {
    const page = await render({ photo: withLines([long]) });
    // 0.2,0.9 and 0.4,0.6 and 0.5,0.4 of 4000 × 3000. Then one dotted part.
    const paths = (selector: string) =>
      [...page.querySelectorAll(selector)].map((path) => path.getAttribute('d'));
    const solid = 'M800 2700L1600 1800L2000 1200';
    const dotted = 'M2000 1200L2000 600';
    expect(paths('.course')).toEqual([solid, dotted, 'M2000 600L2000 150']);
    expect(paths('.edge')).toEqual(paths('.course'));
    expect(paths('.course.dotted')).toEqual([dotted]);
    expect(paths('.edge.dotted')).toEqual([dotted]);
  });

  it('has a circle for each marker, with its letter if it is known', async () => {
    const letters = (page: HTMLElement) =>
      [...page.querySelectorAll('.marker')].map((marker) => marker.textContent?.trim());
    expect(letters(await render({ photo: withLines([long]) }))).toEqual(['B', 'P', 'S', 'A']);
    // The first one is unknown.
    expect(letters(await render({ photo: withLines([right]) }))).toEqual(['', 'U']);
  });

  it('draws every marker above all lines, and those of the chosen climb last', async () => {
    const page = await render({ chosen: [long.climb.id] });
    const groups = [...(page.querySelector('svg')?.children ?? [])].map(
      (group) => group.classList.value,
    );
    expect(groups).toEqual(['line', 'line chosen', 'markers', 'markers of-chosen']);
    expect(page.querySelectorAll('.of-chosen .marker')).toHaveLength(4);
  });

  it('keeps the size of a circle on the screen', async () => {
    // One pixel of the screen is 10 and then 2.5 units of the photo.
    for (const [shownWidth, scale] of [
      [400, 'scale(10)'],
      [1600, 'scale(2.5)'],
    ]) {
      const page = await render({ shownWidth });
      const marker = page.querySelector('.marker');
      expect(marker?.getAttribute('transform')).toBe(`translate(1600 1800) ${scale}`);
      expect(marker?.querySelector('circle')?.getAttribute('r')).toBe('8');
    }
  });

  it('shows a line with a single point as a larger circle', async () => {
    const [point] = long.points;
    const page = await render({ photo: withLines([{ ...long, points: [point] }]) });
    expect(page.querySelectorAll('path')).toHaveLength(0);
    expect(page.querySelectorAll('circle')).toHaveLength(1);
    expect(page.querySelector('circle')?.getAttribute('r')).toBe('12');
    expect(page.querySelector('text')).toBeNull();
  });

  it('is hidden from a screen reader', async () => {
    expect((await render()).getAttribute('aria-hidden')).toBe('true');
  });
});

describe('photoText', () => {
  it('counts each climb once', () => {
    expect(photoText(photo)).toBe('Photo with 2 climbs');
    const twice = withLines([long, { ...long, tag: 'wikimedia_commons:3:path' }]);
    expect(climbsOn(twice)).toHaveLength(1);
    expect(photoText(twice)).toBe('Photo with 1 climb');
  });
});
