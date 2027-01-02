import { Routes } from '@angular/router';

export const routes: Routes = [
  {
    path: '',
    pathMatch: 'full',
    loadComponent: () => import('./pages/start').then((file) => file.Start),
  },
  { path: 'areas/:id', loadComponent: () => import('./pages/area').then((file) => file.Area) },
  { path: 'climbs/:id', loadComponent: () => import('./pages/climb').then((file) => file.Climb) },
  // The name of the file is not a part of the path, because many web servers treat a path that ends
  // in `.jpg` as a file.
  { path: 'photo', loadComponent: () => import('./pages/photo').then((file) => file.PhotoPage) },
  // The chosen area is a parameter, because the map also works without one.
  { path: 'map', loadComponent: () => import('./pages/map').then((file) => file.MapPage) },
  // The question is in the parameters.
  { path: 'search', loadComponent: () => import('./pages/search').then((file) => file.SearchPage) },
  {
    path: 'settings',
    loadComponent: () => import('./pages/settings').then((file) => file.SettingsPage),
  },
  {
    path: 'downloads',
    loadComponent: () => import('./pages/downloads').then((file) => file.DownloadsPage),
  },
  { path: '**', loadComponent: () => import('./pages/not-found').then((file) => file.NotFound) },
];
