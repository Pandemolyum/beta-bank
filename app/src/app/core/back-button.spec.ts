import { Location } from '@angular/common';
import { TestBed } from '@angular/core/testing';
import { BackButtonListener } from '@capacitor/app';
import { Capacitor } from '@capacitor/core';
import { APP_PLUGIN, handleBackButton } from './back-button';

function start(isNative: boolean) {
  vi.spyOn(Capacitor, 'isNativePlatform').mockReturnValue(isNative);
  const app = { addListener: vi.fn(), minimizeApp: vi.fn().mockResolvedValue(undefined) };
  app.addListener.mockResolvedValue({ remove: vi.fn() });
  TestBed.configureTestingModule({ providers: [{ provide: APP_PLUGIN, useValue: app }] });
  const back = vi.spyOn(TestBed.inject(Location), 'back').mockImplementation(() => undefined);
  TestBed.runInInjectionContext(handleBackButton);
  return { app, back };
}

describe('handleBackButton', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('goes back one page, or puts the app into the background', () => {
    const { app, back } = start(true);
    expect(app.addListener).toHaveBeenCalledExactlyOnceWith('backButton', expect.any(Function));
    const press = app.addListener.mock.calls[0][1] as BackButtonListener;

    press({ canGoBack: true });
    expect(back).toHaveBeenCalledOnce();
    expect(app.minimizeApp).not.toHaveBeenCalled();

    press({ canGoBack: false });
    expect(back).toHaveBeenCalledOnce();
    expect(app.minimizeApp).toHaveBeenCalledOnce();
  });

  it('leaves the browser alone', () => {
    expect(start(false).app.addListener).not.toHaveBeenCalled();
  });
});
