import { HttpTestingController } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { Title } from '@angular/platform-browser';
import { provideRouter, withComponentInputBinding } from '@angular/router';
import { RouterTestingHarness } from '@angular/router/testing';
import cragFile from '../../../../fixtures/api/crag.json';
import longWallFile from '../../../../fixtures/api/long-wall.json';
import regionFile from '../../../../fixtures/api/region.json';
import { AreaAnswer, AreaDetails } from '../core/api-types';
import {
  CONVERSION_PROVIDERS,
  FakeDownloads,
  SERVER_PROVIDERS,
  choose,
  clean,
  loadBetaCore,
  provideBrowserParts,
  spokenText,
  texts,
  visibleText,
} from '../testing';
import { Area } from './area';

const crag: AreaAnswer = cragFile;
const region: AreaAnswer = regionFile;
const longWall: AreaAnswer = longWallFile;

function change(answer: AreaAnswer, area: Partial<AreaDetails>): AreaAnswer {
  return { ...answer, area: { ...answer.area, ...area } };
}

async function open(downloads = new FakeDownloads(false)) {
  provideBrowserParts();
  TestBed.configureTestingModule({
    providers: [
      provideRouter([{ path: 'areas/:id', component: Area }], withComponentInputBinding()),
      ...SERVER_PROVIDERS,
      ...CONVERSION_PROVIDERS,
      downloads.provider,
    ],
  });
  await loadBetaCore();
  const harness = await RouterTestingHarness.create();
  document.body.append(harness.fixture.nativeElement);
  const http = TestBed.inject(HttpTestingController);
  const go = async (answer: AreaAnswer) => {
    await harness.navigateByUrl(`/areas/${answer.area.id}`);
    TestBed.tick();
    http.expectOne(`http://127.0.0.1:3000/v1/areas/${answer.area.id}`).flush(answer);
    await harness.fixture.whenStable();
    return harness.routeNativeElement as HTMLElement;
  };
  return { go, harness, http };
}

async function render(answer: AreaAnswer) {
  return (await open()).go(answer);
}

/** The headings of the lists, each with the names in it. */
function lists(page: HTMLElement) {
  const found: Record<string, string[]> = {};
  let title = '';
  for (const element of page.children) {
    if (element.tagName === 'H2') title = element.textContent ?? '';
    if (element.matches('.rows')) {
      found[title] = [...(found[title] ?? []), ...texts(element.querySelectorAll('.row-name'))];
    }
  }
  return found;
}

const row = (page: HTMLElement, name: string) =>
  [...page.querySelectorAll('.row')].find(
    (row) => row.querySelector('.row-name')?.textContent === name,
  );

describe('Area', () => {
  it('lists the climbs from left to right, and then the others', async () => {
    const page = await render(crag);
    expect(page.querySelector('h1')?.textContent).toBe('Made-up Wall');
    expect(lists(page)).toEqual({
      'Climbs from left to right': ['Left', 'Right', 'With a Point'],
      'Place along the wall unknown': ['Long', 'Nobody Graded This'],
    });
    expect(texts(page.querySelectorAll('app-warnings li'))).toEqual(['Loose rock']);
    expect(page.textContent).toContain('37.70030, -83.70030');
    expect(page.querySelector('app-sources a')?.textContent).toBe('OpenStreetMap relation 102');
    expect(page.querySelector('app-attribution')?.textContent).toContain('OpenStreetMap');
  });

  it('has one list if all climbs have an order, or none', async () => {
    const { go } = await open();
    const [ordered, others] = [crag.area.routes.slice(0, 3), crag.area.routes.slice(3)];
    let page = await go(change(crag, { id: 'a1', routes: ordered }));
    expect(Object.keys(lists(page))).toEqual(['Climbs from left to right']);
    page = await go(change(crag, { id: 'a2', routes: others }));
    expect(Object.keys(lists(page))).toEqual(['Climbs']);
  });

  it('shows one grade, and marks what a climber must know', async () => {
    const page = await render(crag);
    const parts = (name: string) => ({
      grade: row(page, name)?.querySelector('.grade')?.textContent?.replace(/\s+/g, ' ').trim(),
      details: texts(row(page, name)?.querySelectorAll('.row-details > *') ?? []),
    });
    expect(parts('Left')).toEqual({ grade: '5.9', details: ['Sport', 'May be closed'] });
    expect(parts('Right')).toEqual({ grade: '5.10a', details: ['Sport'] });
    expect(parts('With a Point')).toEqual({
      grade: expect.stringMatching(/^5\.6 ?\+ ?and other grades$/),
      details: ['Sport'],
    });
    expect(parts('Long').details).toEqual(['R', 'Sport', 'May be closed', 'Hazard']);
    expect(parts('Nobody Graded This')).toEqual({ grade: undefined, details: [] });
    expect(row(page, 'Left')?.getAttribute('href')).toBe(`/climbs/${crag.area.routes[0].id}`);
  });

  it('shows an unknown style and a harmless rating with their own text', async () => {
    const safety = { text: 'PG', is_dangerous: false };
    const climb = { ...crag.area.routes[0], styles: ['via_ferrata'], safety, name: null };
    const page = await render(change(crag, { routes: [climb] }));
    const details = row(page, 'Unnamed climb')?.querySelector('.row-details');
    expect(texts(details?.children ?? [])).toEqual(['PG', 'via ferrata', 'May be closed']);
    expect(details?.querySelectorAll('app-mark')).toHaveLength(1);
  });

  it('lists areas with their number of climbs and hazards', async () => {
    const page = await render(longWall);
    expect(lists(page)).toEqual({ Areas: ['Made-up Wall'] });
    const details = row(page, 'Made-up Wall')?.querySelectorAll('.row-details > *');
    expect(texts(details ?? [])).toEqual(['5 climbs', 'Hazard']);
  });

  it('has a section for what is not placed', async () => {
    const climb = { ...crag.area.routes[4], is_placed: false };
    const page = await render(change(region, { routes: [climb] }));
    expect(lists(page)).toEqual({
      Areas: ['Long Wall', 'Other Wall'],
      'Not sorted into an area yet': ['Far Wall', 'Nobody Graded This'],
    });
    expect(row(page, 'Long Wall')?.textContent).toContain('5 climbs');
    expect(row(page, 'Far Wall')?.querySelector('.first-climbs')?.textContent).toBe('Far Climb');
    expect(page.textContent).toContain('1 more area has no recorded climbs');
    expect(page.textContent).not.toContain('Empty Wall');
  });

  it('counts the areas that are left out, and shortens the names of climbs', async () => {
    const [placed, , empty, far] = region.area.areas;
    const areas = [
      { ...placed, climb_count: 0 },
      { ...far, climb_count: 4, first_climbs: ['A', 'B', 'C'] },
      empty,
      { ...empty, id: 'e2' },
    ];
    const page = await render(change(region, { areas }));
    expect(page.textContent).toContain('2 more areas have no recorded climbs');
    expect(row(page, 'Far Wall')?.querySelector('.first-climbs')?.textContent).toBe('A, B, C, …');
    // A placed area is always listed.
    expect(row(page, 'Long Wall')?.textContent).toContain('No climbs recorded');
  });

  it('has no such section if everything is placed', async () => {
    const areas = region.area.areas.filter((area) => area.is_placed);
    const page = await render(change(region, { areas }));
    expect(page.textContent).not.toContain('Not sorted');
    expect(page.textContent).not.toContain('no recorded climbs');
  });

  it('says if there are no climbs, no name and no path', async () => {
    const empty = change(crag, { name: null, paths: [], areas: [], routes: [] });
    const page = await render(empty);
    expect(page.querySelector('h1')?.textContent).toBe('Unnamed area');
    expect(page.querySelector('.no-climbs')?.textContent).toBe('No climbs recorded');
    expect(page.querySelector('app-path-nav')?.textContent).toContain('Go to the start');
  });

  it('says that the area is gone, before its hazards', async () => {
    const record = { ...crag.area.records[0], description: 'North side.' };
    const records = [
      { ...record, missing_since: '2026-02-01T12:00:00Z' },
      { ...record, source: 'osm/node/1', missing_since: '2026-03-01T12:00:00Z' },
    ];
    const page = await render(change(crag, { records, other_names: ['Old Wall'] }));
    expect(texts(page.querySelectorAll('app-warnings li'))).toEqual([
      expect.stringMatching(/^No source has this area any more, since Mar 1, 2026/),
      'Loose rock',
    ]);
    expect(page.textContent).toContain('Also called: Old Wall');
    expect(texts(page.querySelectorAll('.source-text'))).toEqual(['North side.', 'North side.']);
  });

  it('shows the content, the title and the focus of an area inside it', async () => {
    const { go, harness, http } = await open();
    await go(longWall);
    const inside = change(crag, { name: 'Long Wall' });
    const page = await go(inside);
    const heading = page.querySelector('h1');
    expect(lists(page)['Climbs from left to right']).toHaveLength(3);
    expect(document.activeElement).toBe(heading);

    // Back, with an answer that was kept. Both have the same name, but the focus moves again.
    heading?.blur();
    await harness.navigateByUrl(`/areas/${longWall.area.id}`);
    await harness.fixture.whenStable();
    http.expectNone(`http://127.0.0.1:3000/v1/areas/${longWall.area.id}`);
    expect(lists(page)).toEqual({ Areas: ['Made-up Wall'] });
    expect(document.activeElement).toBe(page.querySelector('h1'));
    expect(TestBed.inject(Title).getTitle()).toBe('Long Wall · Beta Bank');
  });

  const grades = (page: HTMLElement) => [...page.querySelectorAll('.grade')].map(visibleText);

  it('has no converted grade and no line about them without a choice', async () => {
    const page = await render(crag);
    expect(grades(page)).toEqual(['5.9', '5.10a', '5.6 +', '5.7 +']);
    expect(page.querySelector('.converted')).toBeNull();
  });

  it('shows converted grades, and says to which systems', async () => {
    const { go } = await open();
    await choose({ routeGrades: 'french' });
    const page = await go(crag);
    // The made-up beta-core can't convert 5.10a.
    expect(grades(page)).toEqual(['≈ 5b – 5c', '5.10a YDS', '≈ 4a – 4b +', '≈ 4b – 4c +']);
    expect(spokenText(row(page, 'Long')?.querySelector('.grade'))).toBe(
      'about 4b to 4c French and other grades',
    );
    const line = page.querySelector('.converted');
    expect(visibleText(line)).toBe(
      '≈ Converted to French (routes). The page of each climb shows the recorded grade. ' +
        'Change the settings',
    );
    expect(line?.querySelector('a')?.getAttribute('href')).toBe('/settings');
    // Above the first section.
    expect(line?.nextElementSibling?.tagName).toBe('H2');
  });

  it('changes with a new choice, without a request', async () => {
    const { go, harness, http } = await open();
    const page = await go(crag);
    await choose({ routeGrades: 'french', boulderGrades: 'font' });
    await harness.fixture.whenStable();
    expect(grades(page)[0]).toBe('≈ 5b – 5c');
    expect(visibleText(page.querySelector('.converted'))).toMatch(
      /^≈ Converted to French \(routes\) and Font \(boulders\)\. /,
    );
    await choose({ routeGrades: 'uiaa', boulderGrades: null });
    await harness.fixture.whenStable();
    expect(grades(page)[0]).toBe('≈ 5+ – 6');
    http.verify();
  });

  it('has no line if no grade is converted', async () => {
    const { go } = await open();
    await choose({ routeGrades: 'yds', boulderGrades: 'font' });
    const page = await go(crag);
    expect(grades(page)[0]).toBe('5.9');
    expect(page.querySelector('.converted')).toBeNull();
  });

  it('has the photos of its climbs after the lists', async () => {
    const page = await render(crag);
    const titles = [...page.querySelectorAll('h2')].map((title) => title.textContent);
    expect(titles.slice(0, 4)).toEqual([
      'Climbs from left to right',
      'Place along the wall unknown',
      'Photos',
      'Position',
    ]);
    const previews = [...page.querySelectorAll('app-photo-preview')];
    const links = previews.map((preview) => preview.querySelector('a')?.getAttribute('href'));
    expect(links).toEqual([
      '/photo?file=Made-up%20Wall.jpg',
      '/photo?file=Long,%20from%20below.jpg',
    ]);
    expect(previews.map((preview) => preview.querySelectorAll('.chosen').length)).toEqual([0, 0]);
    // Only the second photo is newer than the last edit of a climb.
    const warnings = previews.map((preview) => visibleText(preview.querySelector('app-mark')));
    expect(warnings).toEqual([
      '',
      'This photo is newer than some of its lines. They may be in the wrong place.',
    ]);
  });

  it('can be downloaded in the app, with the ID of the answer', async () => {
    const downloads = new FakeDownloads();
    const { go } = await open(downloads);
    const page = await go(crag);
    const section = page.querySelector('app-download-area');
    // Below the warnings and the link to the map, and above the lists.
    const link = section?.previousElementSibling;
    expect(clean(link)).toBe('Map Search in this area');
    expect(link?.previousElementSibling?.tagName).toBe('APP-WARNINGS');
    section?.querySelector('button')?.click();
    expect(downloads.start).toHaveBeenCalledExactlyOnceWith(crag.area.id);
  });

  it('has a link to its map, with the ID of the answer', async () => {
    const page = await render(crag);
    const links = [...page.querySelectorAll('a')].filter((link) => link.textContent === 'Map');
    expect(links.map((link) => link.getAttribute('href'))).toEqual([`/map?area=${crag.area.id}`]);
  });

  it('has a link to a search in it, with the ID of the answer', async () => {
    const page = await render(crag);
    const links = [...page.querySelectorAll('a')];
    const link = links.find((link) => clean(link) === 'Search in this area');
    expect(link?.getAttribute('href')).toBe(`/search?in=${crag.area.id}`);
  });

  it('has no button for a download in a browser', async () => {
    const page = await render(crag);
    expect(page.querySelector('app-download-area')).toBeNull();
    expect(page.querySelector('app-download-note')).toBeNull();
  });

  it('has no section for photos without one', async () => {
    const page = await render(longWall);
    expect(page.textContent).not.toContain('Photos');
  });

  it('says if there is no such area', async () => {
    const { harness, http } = await open();
    await harness.navigateByUrl('/areas/x');
    TestBed.tick();
    http
      .expectOne('http://127.0.0.1:3000/v1/areas/x')
      .flush({ error: 'not found' }, { status: 404, statusText: 'Not Found' });
    await harness.fixture.whenStable();
    const heading = harness.routeNativeElement?.querySelector('h1');
    expect(heading?.textContent).toBe('No area found at this address');
  });
});
