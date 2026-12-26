import { TestBed } from '@angular/core/testing';
import { CONVERSION_PROVIDERS, choose, loadBetaCore } from '../testing';
import { Conversion } from './conversion';

const GRADE = { system: 'yds', text: '5.9', is_readable: true, uncertain: false };

describe('Conversion', () => {
  let conversion: Conversion;

  beforeEach(() => {
    TestBed.configureTestingModule({ providers: CONVERSION_PROVIDERS });
    conversion = TestBed.inject(Conversion);
  });

  it('changes nothing without a choice', async () => {
    await loadBetaCore();
    expect(conversion.grade(GRADE)).toEqual({ kind: 'recorded' });
    expect(conversion.length('30')).toBeNull();
  });

  it('converts to what was chosen', async () => {
    await loadBetaCore();
    await choose({ routeGrades: 'french', lengthUnit: 'ft' });
    const french = { kind: 'converted', system: 'french', low: '5b', high: '5c' };
    expect(conversion.grade(GRADE)).toEqual(french);
    expect(conversion.length('30')).toEqual({ value: 98, unit: 'ft' });
    await choose({ lengthUnit: 'm' });
    expect(conversion.length('30')).toBeNull();
    expect(conversion.length('50 ft')).toEqual({ value: 15.2, unit: 'm' });
  });

  it('names the system of each grade without beta-core', async () => {
    await choose({ boulderGrades: 'font', lengthUnit: 'ft' });
    expect(conversion.grade(GRADE)).toEqual({ kind: 'named' });
    expect(conversion.length('30')).toBeNull();
  });
});
