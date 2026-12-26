import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { BetaCore, BetaCoreState } from '../core/beta-core';
import { FakePreferences, clean, providePreferences } from '../testing';
import { SettingsPage } from './settings';

const READY: BetaCoreState = { status: 'ready', version: '1.2.3', commit: 'abc123' };

async function render(state = READY, plugin = new FakePreferences()) {
  TestBed.configureTestingModule({
    providers: [
      providePreferences(plugin),
      { provide: BetaCore, useValue: { state: signal(state) } },
    ],
  });
  const fixture = TestBed.createComponent(SettingsPage);
  await fixture.whenStable();
  const page = fixture.nativeElement as HTMLElement;

  const group = (title: string) => {
    const groups = [...page.querySelectorAll('fieldset')];
    const found = groups.find((group) => clean(group.querySelector('legend')) === title);
    return [...(found?.querySelectorAll('label') ?? [])];
  };
  const choose = async (title: string, option: string) => {
    group(title)
      .find((label) => clean(label) === option)
      ?.querySelector('input')
      ?.click();
    await fixture.whenStable();
  };
  /** The chosen option of each group. */
  const chosen = () =>
    [...page.querySelectorAll('fieldset')].map((group) =>
      [...group.querySelectorAll('label')]
        .filter((label) => label.querySelector('input')?.checked)
        .map(clean)
        .join(),
    );
  return { page, plugin, group, choose, chosen };
}

const LENGTH_DEFAULT = 'As recorded In metres if the source gives no unit';

describe('SettingsPage', () => {
  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('has three groups, each with its default', async () => {
    const { page, group, chosen } = await render();
    expect(page.querySelector('h1')?.textContent).toBe('Settings');
    expect(group('Grades of routes').map(clean)).toEqual(['As recorded', 'YDS', 'French', 'UIAA']);
    expect(group('Grades of boulders').map(clean)).toEqual(['As recorded', 'V scale', 'Font']);
    expect(group('Lengths').map(clean)).toEqual([LENGTH_DEFAULT, 'Metres', 'Feet']);
    expect(chosen()).toEqual(['As recorded', 'As recorded', LENGTH_DEFAULT]);
    expect(clean(page)).toContain(
      '≈ marks a grade that Beta Bank converted. One grade can match several in another system.',
    );
    expect(clean(page)).toContain("the tables of OpenBeta's sandbag");
    expect(page.querySelectorAll('.notice')).toHaveLength(0);
  });

  it('stores each choice at once', async () => {
    const { plugin, choose, chosen } = await render();
    await choose('Grades of routes', 'French');
    await choose('Grades of boulders', 'V scale');
    await choose('Lengths', 'Feet');
    expect(chosen()).toEqual(['French', 'V scale', 'Feet']);
    expect(Object.fromEntries(plugin.stored)).toEqual({
      'route-grades': 'french',
      'boulder-grades': 'hueco',
      'length-unit': 'ft',
    });
    await choose('Grades of routes', 'As recorded');
    expect(chosen()).toEqual(['As recorded', 'V scale', 'Feet']);
    expect(plugin.stored.has('route-grades')).toBe(false);
  });

  it('says if a choice could not be stored, until it is', async () => {
    const plugin = new FakePreferences();
    const { page, choose, chosen } = await render(READY, plugin);
    const alert = () => clean(page.querySelector('[role="alert"]'));
    plugin.isBroken = true;
    await choose('Grades of routes', 'French');
    expect(alert()).toBe('Your choice could not be saved. It applies until you close the app.');
    plugin.isBroken = false;
    await choose('Lengths', 'Feet');
    expect(alert()).not.toBe('');
    expect(chosen()).toEqual(['French', 'As recorded', 'Feet']);
    await choose('Grades of routes', 'UIAA');
    await choose('Grades of routes', 'French');
    expect(alert()).toBe('');
  });

  it('works without beta-core, and says what is missing', async () => {
    const { page, plugin, choose } = await render({ status: 'failed', message: 'no network' });
    expect(clean(page.querySelector('.notice'))).toBe(
      "Values can't be converted now, because a part of the app did not load. " +
        'Your choice is still saved.',
    );
    await choose('Grades of routes', 'French');
    expect(plugin.stored.get('route-grades')).toBe('french');
  });
});
