import { DOCUMENT, Directive, ElementRef, afterEveryRender, inject } from '@angular/core';

/**
 * A tap can remove the button that was tapped, and the focus with it. The focus then goes to this
 * element, so that a keyboard or a screen reader goes on here and not at the top of the page.
 */
@Directive({
  selector: '[appKeepFocus]',
  host: {
    tabindex: '-1',
    // Nobody can operate it, so it needs no outline.
    '[style.outline]': '"none"',
    '(focusin)': 'hasFocus = true',
    '(focusout)': 'leave($event)',
  },
})
export class KeepFocus {
  protected hasFocus = false;

  constructor() {
    const element = inject<ElementRef<HTMLElement>>(ElementRef).nativeElement;
    const document = inject(DOCUMENT);
    afterEveryRender({
      read: () => {
        if (!this.hasFocus || document.activeElement !== document.body) return;
        element.focus({ preventScroll: true });
      },
    });
  }

  /** Without a new target, the button may only be gone. */
  protected leave({ relatedTarget }: FocusEvent): void {
    if (relatedTarget) this.hasFocus = false;
  }
}
