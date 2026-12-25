import { Routes } from '@angular/router';

export const routes: Routes = [
  {
    path: '',
    pathMatch: 'full',
    loadComponent: () => import('./pages/start').then((file) => file.Start),
  },
  { path: '**', loadComponent: () => import('./pages/not-found').then((file) => file.NotFound) },
];
