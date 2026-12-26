import { TestBed } from '@angular/core/testing';
import { FakePreferences, providePreferences } from '../testing';
import { Choices, Settings } from './settings';

const DEFAULTS: Choices = { routeGrades: null, boulderGrades: null, lengthUnit: null };

function create(stored: Record<string, string> = {}) {
  const plugin = new FakePreferences(stored);
  TestBed.configureTestingModule({ providers: [providePreferences(plugin)] });
  return { plugin, settings: TestBed.inject(Settings) };
}

describe('Settings', () => {
  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('has the defaults if nothing is stored', async () => {
    const { settings } = create();
    await settings.load();
    expect(settings.choices()).toEqual(DEFAULTS);
    expect(settings.isSaved()).toBe(true);
    expect(console.error).not.toHaveBeenCalled();
  });

  it('reads the stored choices', async () => {
    const { settings } = create({
      'route-grades': 'uiaa',
      'boulder-grades': 'font',
      'length-unit': 'ft',
    });
    await settings.load();
    expect(settings.choices()).toEqual({
      routeGrades: 'uiaa',
      boulderGrades: 'font',
      lengthUnit: 'ft',
    });
  });

  it('ignores an unknown value, but not the others', async () => {
    const { settings, plugin } = create({ 'route-grades': 'ewbank', 'length-unit': 'm' });
    await settings.load();
    expect(settings.choices()).toEqual({ ...DEFAULTS, lengthUnit: 'm' });
    expect(plugin.stored.get('route-grades')).toBe('ewbank');
  });

  it('starts with the defaults if the plugin fails', async () => {
    const { settings, plugin } = create({ 'length-unit': 'ft' });
    plugin.get = () => Promise.reject(new Error('no plugin'));
    await expect(settings.load()).resolves.toBeUndefined();
    expect(settings.choices()).toEqual(DEFAULTS);
    expect(settings.isSaved()).toBe(true);
    expect(console.error).toHaveBeenCalledOnce();
  });

  it.each([
    ['never answers', undefined],
    ['answers after 2 seconds', 2000],
  ])('waits only 1 second for a plugin that %s', async (_, delay) => {
    vi.useFakeTimers();
    const { settings, plugin } = create({ 'route-grades': 'french' });
    plugin.get = () =>
      new Promise((resolve) => {
        if (delay) setTimeout(() => resolve({ value: 'french' }), delay);
      });
    let isDone = false;
    const loading = settings.load().then(() => (isDone = true));

    await vi.advanceTimersByTimeAsync(999);
    expect(isDone).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    await loading;
    expect(settings.choices()).toEqual(DEFAULTS);
    expect(console.error).toHaveBeenCalledOnce();

    await vi.advanceTimersByTimeAsync(5000);
    expect(settings.choices()).toEqual(DEFAULTS);
    expect(plugin.stored.get('route-grades')).toBe('french');
  });

  it('stores a choice, and removes the key for "as recorded"', async () => {
    const { settings, plugin } = create();
    const storing = settings.choose('routeGrades', 'french');
    // It applies before it is stored.
    expect(settings.choices().routeGrades).toBe('french');
    await storing;
    expect([...plugin.stored]).toEqual([['route-grades', 'french']]);

    await settings.choose('routeGrades', null);
    expect(settings.choices()).toEqual(DEFAULTS);
    expect(plugin.stored.size).toBe(0);
  });

  it('is not saved until every choice that failed was stored', async () => {
    const { settings, plugin } = create();
    plugin.isBroken = true;
    await expect(settings.choose('routeGrades', 'french')).resolves.toBeUndefined();
    expect(settings.isSaved()).toBe(false);
    plugin.isBroken = false;
    await settings.choose('lengthUnit', 'ft');
    expect(settings.choices()).toEqual({ ...DEFAULTS, routeGrades: 'french', lengthUnit: 'ft' });
    expect(settings.isSaved()).toBe(false);
    await settings.choose('routeGrades', 'french');
    expect(settings.isSaved()).toBe(true);
  });

  it('counts only the last attempt, also if an earlier one ends after it', async () => {
    const { settings, plugin } = create();
    let fail: (error: Error) => void = () => undefined;
    const set = plugin.set;
    plugin.set = () => new Promise((_, reject) => (fail = reject));
    const first = settings.choose('routeGrades', 'french');
    plugin.set = set;
    await settings.choose('routeGrades', 'uiaa');
    fail(new Error('full'));
    await first;
    expect(settings.isSaved()).toBe(true);
  });
});
