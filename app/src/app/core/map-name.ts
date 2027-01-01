/** A region, the time of the OSM data as 14 digits in UTC, and the SHA-256 value of the content. */
const MAP_NAME = /^([a-z0-9-]+)_(\d{14})_([0-9a-f]{64})\.pmtiles$/;

export interface MapName {
  readonly region: string;
  /** Two of them can be compared as texts. */
  readonly time: string;
  readonly digits: string;
}

/** From `<region>_<time>_<SHA-256>.pmtiles`. `undefined` for any other text. */
export function readMapName(name: string): MapName | undefined {
  const [, region, time, digits] = MAP_NAME.exec(name) ?? [];
  return region && time && digits ? { region, time, digits } : undefined;
}

/** The newest of these files for each region, by the region. */
export function newestMaps(names: Iterable<string>): ReadonlyMap<string, string> {
  const newest = new Map<string, string>();
  // Of the same region, the names are in the order of their times.
  for (const name of [...names].sort()) {
    const region = readMapName(name)?.region;
    if (region) newest.set(region, name);
  }
  return newest;
}
