import {
  Component,
  ElementRef,
  afterRenderEffect,
  effect,
  inject,
  input,
  viewChild,
} from '@angular/core';
import { Title } from '@angular/platform-browser';

/** The only `h1` of a page. Also sets the title, and moves the focus to the new page. */
@Component({
  selector: 'app-page-heading',
  template: `<h1 #heading tabindex="-1" [class.stand-in]="isStandIn()">{{ text() }}</h1>`,
  styles: `
    .stand-in {
      font-style: italic;
    }
  `,
})
export class PageHeading {
  readonly text = input.required<string>();
  /** The text is ours, such as "Unnamed climb", and not a name. */
  readonly isStandIn = input(false);
  /** Two pages can have the same text, so this says that it is another page. */
  readonly pageId = input<string>();

  private readonly heading = viewChild.required<ElementRef<HTMLElement>>('heading');

  constructor() {
    const title = inject(Title);
    effect(() => title.setTitle(`${this.text()} · Beta Bank`));
    // So that a screen reader reads the new page. Without `preventScroll`, the back button would
    // not lead to the old position in a list.
    afterRenderEffect(() => {
      this.text();
      this.pageId();
      this.heading().nativeElement.focus({ preventScroll: true });
    });
  }
}
