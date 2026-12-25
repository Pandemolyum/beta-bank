import { Location } from '@angular/common';
import { InjectionToken, inject } from '@angular/core';
import { App, AppPlugin } from '@capacitor/app';
import { Capacitor } from '@capacitor/core';

/** The official Capacitor plugin. Tests provide a fake one. */
export const APP_PLUGIN = new InjectionToken<Pick<AppPlugin, 'addListener' | 'minimizeApp'>>(
  'APP_PLUGIN',
  { providedIn: 'root', factory: () => App },
);

/**
 * The back button and the back gesture of Android go back one page. On the first page they put the
 * app into the background. Capacitor does neither by itself. Call it once, at the start.
 */
export function handleBackButton(): void {
  if (!Capacitor.isNativePlatform()) return;
  const app = inject(APP_PLUGIN);
  const location = inject(Location);
  void app.addListener('backButton', ({ canGoBack }) => {
    if (canGoBack) location.back();
    else void app.minimizeApp();
  });
}
