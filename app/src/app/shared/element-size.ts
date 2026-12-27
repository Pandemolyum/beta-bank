import { ElementRef, Signal, effect, signal } from '@angular/core';

/** The size of an element in CSS pixels, also after it changed. 0 until it is known. */
export function elementSize(
  element: Signal<ElementRef<HTMLElement> | undefined>,
): Signal<{ readonly width: number; readonly height: number }> {
  const size = signal({ width: 0, height: 0 });
  effect((onCleanup) => {
    const found = element()?.nativeElement;
    if (!found) return;
    const observer = new ResizeObserver(([{ contentRect }]) => {
      size.set({ width: contentRect.width, height: contentRect.height });
    });
    observer.observe(found);
    onCleanup(() => observer.disconnect());
  });
  return size.asReadonly();
}
