import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import areasFile from '../../../../fixtures/api/areas.json';
import { AreasAnswer } from '../core/api-types';
import { keepAnswers } from '../core/server';
import { Start } from './start';

const URL = 'http://127.0.0.1:3000/v1/areas';

async function render(answer: AreasAnswer) {
  TestBed.configureTestingModule({
    providers: [
      provideRouter([]),
      provideHttpClient(withInterceptors([keepAnswers])),
      provideHttpClientTesting(),
    ],
  });
  const navigate = vi.spyOn(TestBed.inject(Router), 'navigate').mockResolvedValue(true);
  const fixture = TestBed.createComponent(Start);
  TestBed.tick();
  TestBed.inject(HttpTestingController).expectOne(URL).flush(answer);
  await fixture.whenStable();
  return { page: fixture.nativeElement as HTMLElement, navigate };
}

describe('Start', () => {
  it('opens the start area in place of itself', async () => {
    const { navigate } = await render(areasFile);
    const id = areasFile.start;
    expect(navigate).toHaveBeenCalledExactlyOnceWith(['/areas', id], { replaceUrl: true });
  });

  it('lists the areas at the top if there is no start area', async () => {
    const { page, navigate } = await render({ ...areasFile, start: null });
    expect(navigate).not.toHaveBeenCalled();
    expect(page.querySelector('h1')?.textContent).toBe('Areas');
    const link = page.querySelector('.rows a');
    expect(link?.textContent).toContain('USA');
    expect(link?.getAttribute('href')).toBe(`/areas/${areasFile.areas[0].id}`);
    expect(page.textContent).toContain('© OpenStreetMap contributors');
  });

  it('says that there is no data yet', async () => {
    const { page } = await render({ ...areasFile, start: null, areas: [] });
    expect(page.querySelector('h1')?.textContent).toBe('No data yet');
  });
});
