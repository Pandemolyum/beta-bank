import { provideHttpClient, withInterceptors } from '@angular/common/http';
import {
  ApplicationConfig,
  inject,
  provideAppInitializer,
  provideBrowserGlobalErrorListeners,
} from '@angular/core';
import { provideRouter, withComponentInputBinding, withInMemoryScrolling } from '@angular/router';
import { routes } from './app.routes';
import { handleBackButton } from './core/back-button';
import { BetaCore } from './core/beta-core';
import { keepAnswers } from './core/server';

export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    provideHttpClient(withInterceptors([keepAnswers])),
    provideRouter(
      routes,
      withComponentInputBinding(),
      // Works for lists because a kept answer is on the screen before the router scrolls.
      withInMemoryScrolling({ scrollPositionRestoration: 'enabled' }),
    ),
    provideAppInitializer(handleBackButton),
    // Nothing renders or routes until beta-core has loaded or failed.
    provideAppInitializer(() => inject(BetaCore).load()),
  ],
};
