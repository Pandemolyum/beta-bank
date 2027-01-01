import { Component, ElementRef, computed, inject, signal } from '@angular/core';
import { Downloads, sourceOf } from '../core/downloads';
import { Attribution } from '../shared/attribution';
import { DownloadProgress } from '../shared/download-progress';
import { DownloadRow } from '../shared/download-row';
import { KeepFocus } from '../shared/keep-focus';
import { ANOTHER_RUNS, sizeText } from '../shared/labels';
import { Mark } from '../shared/mark';
import { PageHeading } from '../shared/page-heading';

/** The areas on the phone, with their size, to update and to delete them. */
@Component({
  selector: 'app-downloads',
  imports: [Attribution, DownloadProgress, DownloadRow, KeepFocus, Mark, PageHeading],
  templateUrl: './downloads.html',
  styleUrl: './downloads.scss',
})
export class DownloadsPage {
  protected readonly downloads = inject(Downloads);
  private readonly page = inject<ElementRef<HTMLElement>>(ElementRef).nativeElement;

  /** The area whose "Delete" was tapped, and asks once more. */
  protected readonly deleting = signal<string | null>(null);

  protected readonly source = computed(() => sourceOf(this.downloads.list()));

  protected start(area: string): void {
    this.deleting.set(null);
    void this.downloads.start(area);
  }

  protected remove(area: string): void {
    this.deleting.set(null);
    void this.downloads.remove(area);
    // The download will be gone, and the focus with it.
    this.page.querySelector('h1')?.focus();
  }

  protected readonly sizeText = sizeText;
  protected readonly anotherRuns = ANOTHER_RUNS;
}
