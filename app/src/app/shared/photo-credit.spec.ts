import { TestBed } from '@angular/core/testing';
import photoFile from '../../../../fixtures/api/photo.json';
import { Photo } from '../core/api-types';
import { visibleText } from '../testing';
import { PhotoCredit } from './photo-credit';

const photo: Photo = photoFile.photo;

async function render(changes: Partial<Photo> = {}) {
  const fixture = TestBed.createComponent(PhotoCredit);
  fixture.componentRef.setInput('photo', { ...photo, ...changes });
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

const links = (page: HTMLElement) =>
  [...page.querySelectorAll('a')].map((link) => link.getAttribute('href'));

describe('PhotoCredit', () => {
  it('has the author, and links to the photo and to its license', async () => {
    const page = await render();
    expect(visibleText(page)).toBe(
      '"Made-up Wall.jpg" by Nobody & Sons, CC BY-SA 4.0, via Wikimedia Commons. May be resized.',
    );
    expect(links(page)).toEqual([
      'https://commons.wikimedia.org/wiki/File:Made-up_Wall.jpg',
      'https://creativecommons.org/licenses/by-sa/4.0',
    ]);
  });

  it('shows a license without an address as text', async () => {
    const page = await render({ license_url: null });
    expect(visibleText(page)).toContain('CC BY-SA 4.0,');
    expect(links(page)).toHaveLength(1);
  });

  it('never reads an author as HTML', async () => {
    const page = await render({ author: '<img src=x onerror=alert(1)>' });
    expect(page.querySelector('img')).toBeNull();
    expect(page.textContent).toContain('<img src=x onerror=alert(1)>');
  });
});
