import { TestBed } from '@angular/core/testing';
import { BETA_CORE_LOADER, BetaCore, BetaCoreApi } from './beta-core';

const fakeApi: BetaCoreApi = { coreVersion: () => '1.2.3', buildCommit: () => 'abc123' };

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
});
