import { HttpTestingController } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import type { CragEntry, MapAnswer } from '../core/api-types';
import {
  FakeDownloads,
  SERVER_PROVIDERS,
  fakeContents,
  fakeCrag,
  fakeDownload,
  fakeMap,
  mapName,
} from '../testing';
import { MapData } from './map-data';

const OLD = '2027-01-01T10:00:00.000Z';
const NEW = '2027-01-02T10:00:00.000Z';

function load(downloads = new FakeDownloads()) {
  TestBed.configureTestingModule({ providers: [...SERVER_PROVIDERS, downloads.provider] });
  const data = TestBed.runInInjectionContext(() => TestBed.inject(MapData).load());
  TestBed.tick();
  const request = TestBed.inject(HttpTestingController).expectOne('http://127.0.0.1:3000/v1/map');
  const answer = async (crags: readonly CragEntry[], maps: MapAnswer['maps'] = []) => {
    const { license, attribution } = fakeContents();
    request.flush({ license, attribution, crags, maps } satisfies MapAnswer);
    await vi.waitFor(() => expect(data.resource.hasValue()).toBe(true));
  };
  return { data, answer, downloads };
}

const download = (area: string, crags: readonly CragEntry[], time: string) =>
  fakeDownload({ area, crags }, {}, time);

describe('MapData', () => {
  it('takes a crag from the newest download that has it', async () => {
    const downloads = new FakeDownloads();
    downloads.list.set([
      download('a', [fakeCrag('1', { name: 'New' })], NEW),
      download('b', [fakeCrag('1', { name: 'Old' }), fakeCrag('2')], OLD),
    ]);
    const { data, answer } = load(downloads);
    const names = () => data.crags().map(({ name, downloadedAt }) => [name, downloadedAt]);
    const stored = [
      ['New', NEW],
      ['Crag 2', OLD],
    ];
    // At once, without the server.
    expect(names()).toEqual(stored);
    await answer([fakeCrag('1', { name: 'Server' }), fakeCrag('3')]);
    expect(names()).toEqual([...stored, ['Crag 3', null]]);
  });

  it('leaves out downloads that it can not read, or that have no crags', () => {
    const downloads = new FakeDownloads();
    downloads.list.set([
      fakeDownload({ crags: [fakeCrag('1')] }, { state: 'unreadable' }),
      fakeDownload({ area: 'b', crags: undefined, maps: undefined }),
      fakeDownload({ area: 'c' }, { state: 'unreadable', info: undefined }),
    ]);
    expect(load(downloads).data.crags()).toEqual([]);
  });

  it.each([
    ['only the server', true, false, true],
    ['both', true, true, false],
    ['only the download', false, true, false],
    ['none', false, false, false],
  ])('knows a new hazard if %s has one', async (_, onServer, inDownload, expected) => {
    const downloads = new FakeDownloads();
    downloads.list.set([download('a', [fakeCrag('1', { has_hazards: inDownload })], NEW)]);
    const { data, answer } = load(downloads);
    expect(data.crags()[0].hasNewHazard).toBe(false);
    await answer([fakeCrag('1', { has_hazards: onServer })]);
    const [crag] = data.crags();
    expect(crag.hasNewHazard).toBe(expected);
    // The rest is still that of the download.
    expect([crag.has_hazards, crag.downloadedAt]).toEqual([inDownload, NEW]);
  });

  it('has the files on the phone first', async () => {
    const downloads = new FakeDownloads();
    const [name, other] = [mapName('gorge'), fakeMap(mapName('lana'))];
    downloads.maps.set([name]);
    const { data, answer } = load(downloads);
    expect(data.files()).toEqual([{ isOnPhone: true, name }]);
    await answer([], [other]);
    expect(data.files()).toEqual([
      { isOnPhone: true, name },
      { isOnPhone: false, file: other },
    ]);
  });
});
