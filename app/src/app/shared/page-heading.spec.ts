import { TestBed } from '@angular/core/testing';
import { Title } from '@angular/platform-browser';
import { PageHeading } from './page-heading';

describe('PageHeading', () => {
  it('sets the title, and takes the focus of each new page without scrolling', async () => {
    const focus = vi.spyOn(HTMLElement.prototype, 'focus');
    const fixture = TestBed.createComponent(PageHeading);
    document.body.append(fixture.nativeElement);
    fixture.componentRef.setInput('text', 'Left Side');
    fixture.componentRef.setInput('pageId', 'a1');
    await fixture.whenStable();
    const heading = (fixture.nativeElement as HTMLElement).querySelector('h1');
    expect(heading?.textContent).toBe('Left Side');
    expect(document.activeElement).toBe(heading);
    expect(focus).toHaveBeenLastCalledWith({ preventScroll: true });
    expect(TestBed.inject(Title).getTitle()).toBe('Left Side · Beta Bank');

    // Another area with the same name.
    heading?.blur();
    fixture.componentRef.setInput('pageId', 'a2');
    await fixture.whenStable();
    expect(document.activeElement).toBe(heading);
    focus.mockRestore();
  });
});
