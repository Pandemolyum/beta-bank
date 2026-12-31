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
import { answerFromDownload } from './core/download-answers';
import { Downloads } from './core/downloads';
import { keepAnswers } from './core/server';
import { Settings } from './core/settings';

export const appConfig: ApplicationConfig = {
  providers: [
    provideBrowserGlobalErrorListeners(),
    provideHttpClient(withInterceptors([answerFromDownload, keepAnswers])),
    provideRouter(
      routes,
      withComponentInputBinding(),
      // Works for lists because a kept answer is on the screen before the router scrolls.
      withInMemoryScrolling({ scrollPositionRestoration: 'enabled' }),
    ),
    provideAppInitializer(handleBackButton),
    // Nothing renders or routes until beta-core has loaded or failed, and the choices are known.
    provideAppInitializer(() => inject(BetaCore).load()),
    provideAppInitializer(() => inject(Settings).load()),
    // Without waiting: the pages wait for it if they need it.
    provideAppInitializer(() => void inject(Downloads).load()),
  ],
};
