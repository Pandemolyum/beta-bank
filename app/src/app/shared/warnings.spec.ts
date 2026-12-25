import { TestBed } from '@angular/core/testing';
import climbFile from '../../../../fixtures/api/climb.json';
import { ClimbRecord } from '../core/api-types';
import { Warnings, goneWarning } from './warnings';

async function render(texts: string[]) {
  const fixture = TestBed.createComponent(Warnings);
  fixture.componentRef.setInput('texts', texts);
  await fixture.whenStable();
  return fixture.nativeElement as HTMLElement;
}

describe('Warnings', () => {
  it('shows all texts in one box', async () => {
    const page = await render(['May be closed', 'Loose rock']);
    expect(page.querySelectorAll('section')).toHaveLength(1);
    const texts = [...page.querySelectorAll('li')].map((li) => li.textContent);
    expect(texts).toEqual(['May be closed', 'Loose rock']);
  });

  it('shows nothing without a warning', async () => {
    const page = await render([]);
    expect(page.children).toHaveLength(0);
  });
});

describe('goneWarning', () => {
  const [osm, openbeta]: ClimbRecord[] = climbFile.route.records;
  const at = (record: ClimbRecord, time: string | null) => ({ ...record, missing_since: time });

  it('has the latest time, because only since then do all sources agree', () => {
    const records = [at(osm, '2026-03-01T12:00:00Z'), at(openbeta, '2026-02-01T12:00:00Z')];
    const [text, ...more] = goneWarning('climb', records, 'en-US');
    expect(text).toMatch(/^No source has this climb any more, since Mar 1, 2026, /);
    expect(more).toEqual([]);
    expect(goneWarning('area', records, 'en-US')[0]).toContain('this area');
  });

  it('is not shown as long as one source has the climb', () => {
    const records = [at(osm, null), at(openbeta, '2026-02-01T12:00:00Z')];
    expect(goneWarning('climb', records, 'en-US')).toEqual([]);
    expect(goneWarning('climb', [], 'en-US')).toEqual([]);
  });
});
