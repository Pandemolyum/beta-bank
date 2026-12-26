import { Routes } from '@angular/router';

export const routes: Routes = [
  {
    path: '',
    pathMatch: 'full',
    loadComponent: () => import('./pages/start').then((file) => file.Start),
  },
  { path: 'areas/:id', loadComponent: () => import('./pages/area').then((file) => file.Area) },
  { path: 'climbs/:id', loadComponent: () => import('./pages/climb').then((file) => file.Climb) },
  {
    path: 'settings',
    loadComponent: () => import('./pages/settings').then((file) => file.SettingsPage),
  },
  { path: '**', loadComponent: () => import('./pages/not-found').then((file) => file.NotFound) },
];
