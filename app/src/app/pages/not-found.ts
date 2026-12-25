import { Component } from '@angular/core';
import { RouterLink } from '@angular/router';
import { PageHeading } from '../shared/page-heading';

@Component({
  selector: 'app-not-found',
  imports: [PageHeading, RouterLink],
  template: `
    <app-page-heading text="Page not found" />
    <p><a class="touch-link" routerLink="/">Go to the start</a></p>
  `,
})
export class NotFound {}
