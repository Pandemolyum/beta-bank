import { TestBed } from '@angular/core/testing';
import { Grade } from '../core/api-types';
import { Choices } from '../core/settings';
import { CONVERSION_PROVIDERS, choose, loadBetaCore, spokenText, visibleText } from '../testing';
import { GradeText } from './grade-text';

const FRENCH_AND_FONT: Partial<Choices> = { routeGrades: 'french', boulderGrades: 'font' };

function grade(system: string, text: string): Grade {
  return { system, text, is_readable: true, uncertain: text.endsWith('?') };
}

async function render(grade: Grade, isShort: boolean, choices: Partial<Choices>) {
  TestBed.configureTestingModule({ providers: CONVERSION_PROVIDERS });
  await loadBetaCore();
  await choose(choices);
  const fixture = TestBed.createComponent(GradeText);
  fixture.componentRef.setInput('grade', grade);
  fixture.componentRef.setInput('isShort', isShort);
  await fixture.whenStable();
  return fixture;
}

describe('GradeText', () => {
  // The table of docs/designs/phase-1e-grade-system-and-units.md.
  it.each([
    ['yds', '5.9', '≈ 5b – 5c', '5.9 YDS ≈ 5b – 5c French'],
    ['yds', '5.12a', '≈ 7a+', '5.12a YDS ≈ 7a+ French'],
    ['yds', '5.9?', '≈ 5b – 5c?', '5.9? YDS ≈ 5b – 5c? French'],
    ['hueco', 'V3', '≈ 5C+ – 6A+', 'V3 V scale ≈ 5C+ – 6A+ Font'],
    ['french', '7a+', '7a+', '7a+'],
    ['yds', '3rd', '3rd YDS', '3rd YDS'],
    ['saxon', 'VI', 'VI saxon', 'VI saxon'],
  ])('shows %s %s with French and Font', async (system, text, short, complete) => {
    const fixture = await render(grade(system, text), true, FRENCH_AND_FONT);
    expect(visibleText(fixture.nativeElement)).toBe(short);
    fixture.componentRef.setInput('isShort', false);
    await fixture.whenStable();
    expect(visibleText(fixture.nativeElement)).toBe(complete);
  });

  it.each([
    ['yds', '5.9', 'about 5b to 5c French', '5.9 YDS about 5b to 5c French'],
    ['yds', '5.12a', 'about 7a+ French', '5.12a YDS about 7a+ French'],
    ['yds', '5.9?', 'about 5b to 5c? French', '5.9? YDS about 5b to 5c? French'],
    ['hueco', 'V3', 'about 5C+ to 6A+ Font', 'V3 V scale about 5C+ to 6A+ Font'],
    ['french', '7a+', '7a+', '7a+'],
    ['yds', '3rd', '3rd YDS', '3rd YDS'],
    ['saxon', 'VI', 'VI saxon', 'VI saxon'],
  ])('has words for %s %s for a screen reader', async (system, text, short, complete) => {
    const fixture = await render(grade(system, text), true, FRENCH_AND_FONT);
    expect(spokenText(fixture.nativeElement)).toBe(short);
    fixture.componentRef.setInput('isShort', false);
    await fixture.whenStable();
    expect(spokenText(fixture.nativeElement)).toBe(complete);
  });

  it.each([true, false])('names the system if only the other kind was chosen', async (isShort) => {
    const { nativeElement } = await render(grade('hueco', 'V3'), isShort, {
      routeGrades: 'french',
    });
    expect(visibleText(nativeElement)).toBe('V3 V scale');
  });

  it.each([
    ['yds', '5.9'],
    ['hueco', 'V3'],
    ['yds', '3rd'],
    ['saxon', 'VI'],
  ])('shows only the text of %s %s if nothing was chosen', async (system, text) => {
    for (const isShort of [true, false]) {
      TestBed.resetTestingModule();
      const { nativeElement } = await render(grade(system, text), isShort, {});
      // Without a space around it, because a comma can follow.
      expect(nativeElement.textContent).toBe(text);
    }
  });

  it('changes with a new choice', async () => {
    const fixture = await render(grade('yds', '5.9'), true, { routeGrades: 'french' });
    await choose({ routeGrades: 'uiaa' });
    await fixture.whenStable();
    expect(visibleText(fixture.nativeElement)).toBe('≈ 5+ – 6');
  });
});
