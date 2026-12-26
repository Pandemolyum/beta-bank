import { TestBed } from '@angular/core/testing';
import { fakeBetaCore } from '../testing';
import { BETA_CORE_LOADER, BetaCore, BetaCoreApi } from './beta-core';

const fakeApi = fakeBetaCore();

function createService(loader: (url: URL) => Promise<BetaCoreApi>): BetaCore {
  TestBed.configureTestingModule({
    providers: [{ provide: BETA_CORE_LOADER, useValue: loader }],
  });
  return TestBed.inject(BetaCore);
}

describe('BetaCore', () => {
  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('is not ready before load()', () => {
    const service = createService(async () => fakeApi);
    expect(service.state()).toEqual({ status: 'failed', message: 'not loaded yet' });
  });

  it('is ready after the package loads', async () => {
    const service = createService(async () => fakeApi);
    await service.load();
    expect(service.state()).toEqual({ status: 'ready', version: '1.2.3', commit: 'abc123' });
  });

  it('asks for the .wasm file relative to the base address, not the current page', async () => {
    const base = document.createElement('base');
    base.href = 'https://example.test/app/';
    document.head.append(base);
    try {
      const loader = vi.fn<(url: URL) => Promise<BetaCoreApi>>().mockResolvedValue(fakeApi);
      await createService(loader).load();
      expect(loader.mock.calls[0][0].href).toBe('https://example.test/app/wasm/beta_core_bg.wasm');
    } finally {
      base.remove();
    }
  });

  it('logs the error and fails without throwing when the loader rejects', async () => {
    const error = new Error('no network');
    const service = createService(() => Promise.reject(error));
    await expect(service.load()).resolves.toBeUndefined();
    expect(service.state()).toEqual({ status: 'failed', message: 'no network' });
    expect(console.error).toHaveBeenCalled();
  });

  it('turns a thrown value that is not an Error into text', async () => {
    const service = createService(() => Promise.reject('plain text'));
    await service.load();
    expect(service.state()).toEqual({ status: 'failed', message: 'plain text' });
  });

  it('fails without throwing when a package function throws', async () => {
    const service = createService(async () => ({
      ...fakeApi,
      coreVersion: () => {
        throw new Error('unreachable');
      },
    }));
    await expect(service.load()).resolves.toBeUndefined();
    expect(service.state()).toEqual({ status: 'failed', message: 'unreachable' });
  });

  const FRENCH = { kind: 'converted', system: 'french', low: '5b', high: '5c' };

  it('copies each result and frees the object', async () => {
    const free = vi.fn();
    const service = createService(async () => fakeBetaCore(free));
    await service.load();
    expect(service.showGrade('yds', '5.9', 'french', null)).toEqual(FRENCH);
    expect(service.showGrade('yds', '3rd', 'french', null)).toEqual({ kind: 'named' });
    expect(service.showGrade('yds', '5.9', null, null)).toEqual({ kind: 'recorded' });
    expect(free).toHaveBeenCalledTimes(3);
    expect(service.convertLength('30', 'ft')).toBe(98);
    expect(service.convertLength('30', 'm')).toBeNull();
    expect(free).toHaveBeenCalledTimes(5);
  });

  it('does not convert a length that beta-core can not read', async () => {
    const service = createService(async () => ({ ...fakeApi, readLength: () => undefined }));
    await service.load();
    expect(service.convertLength('zero', 'ft')).toBeNull();
    expect(console.error).not.toHaveBeenCalled();
  });

  it('names the system of a grade if the package is not loaded', () => {
    const service = createService(async () => fakeApi);
    expect(service.showGrade('yds', '5.9', 'french', null)).toEqual({ kind: 'named' });
    expect(service.showGrade('yds', '5.9', null, 'font')).toEqual({ kind: 'named' });
    expect(service.showGrade('yds', '5.9', null, null)).toEqual({ kind: 'recorded' });
    expect(service.convertLength('30', 'ft')).toBeNull();
  });

  it('does the same if a call throws, and frees what it can', async () => {
    const free = vi.fn();
    const fail = () => {
      throw new Error('unreachable');
    };
    const showGrade = vi.fn<BetaCoreApi['showGrade']>().mockImplementation(fail);
    const service = createService(async () => ({
      ...fakeApi,
      showGrade,
      readLength: () => ({ convertTo: fail, free }),
    }));
    await service.load();
    expect(service.showGrade('yds', '5.9', 'french', null)).toEqual({ kind: 'named' });
    expect(service.showGrade('yds', '5.9', null, null)).toEqual({ kind: 'recorded' });
    expect(free).not.toHaveBeenCalled();
    expect(service.convertLength('30', 'ft')).toBeNull();
    expect(free).toHaveBeenCalledOnce();
    expect(console.error).toHaveBeenCalledTimes(3);
  });
});
