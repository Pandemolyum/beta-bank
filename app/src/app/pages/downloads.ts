import { Component } from '@angular/core';
import { PageHeading } from '../shared/page-heading';

/** The areas on the phone. */
@Component({
  selector: 'app-downloads',
  imports: [PageHeading],
  template: `<app-page-heading text="Downloads" />`,
})
export class DownloadsPage {}
