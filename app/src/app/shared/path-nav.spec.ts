import { TestBed } from '@angular/core/testing';
import { provideRouter } from '@angular/router';
import climbFile from '../../../../fixtures/api/climb.json';
import { PathStep } from '../core/api-types';
import { PathNav } from './path-nav';

async function render(paths: readonly (readonly PathStep[])[]) {
  TestBed.configureTestingModule({ providers: [provideRouter([])] });
  const fixture = TestBed.createComponent(PathNav);
  fixture.componentRef.setInput('paths', paths);
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

const texts = (elements: Iterable<Element>) => [...elements].map((e) => e.textContent?.trim());

describe('PathNav', () => {
  const path: PathStep[] = climbFile.route.paths[0];

  it('links to each area, and marks one with a hazard', async () => {
    const page = await render([path]);
    expect(texts(page.querySelectorAll('a'))).toEqual([
      'USA',
      'Kentucky',
      'Red River Gorge',
      'Long Wall',
      'Made-up Wall',
    ]);
    expect(page.querySelector('a')?.getAttribute('href')).toBe(`/areas/${path[0].id}`);
    const marked = [...page.querySelectorAll('li')].filter((li) => li.querySelector('.mark'));
    expect(texts(marked)).toEqual([expect.stringMatching(/^Made-up Wall\s*Hazard$/)]);
  });

  it('gives each path its own line', async () => {
    const other = [path[0], { ...path[1], name: null }];
    const page = await render([path, other]);
    const lines = [...page.querySelectorAll('ol')].map((ol) => ol.querySelectorAll('a').length);
    expect(lines).toEqual([5, 2]);
    expect(page.textContent).toContain('Unnamed area');
  });

  it('links to the start if there is no path', async () => {
    const page = await render([]);
    expect(texts(page.querySelectorAll('a'))).toEqual(['Go to the start']);
    expect(page.querySelector('a')?.getAttribute('href')).toBe('/');
  });
});
