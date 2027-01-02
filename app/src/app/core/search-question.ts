import type { ParamMap } from '@angular/router';
import { VALUES } from './settings';

/** What a climber searches for. It is in the address of the page. */
export interface SearchQuestion {
  readonly q: string;
  /** The ID of an area, in lower case. */
  readonly in: string | null;
  /** As in the answers of the API, such as `top_rope`. */
  readonly types: readonly string[];
  readonly routes: GradeRange | null;
  readonly boulders: GradeRange | null;
  readonly topo: boolean;
}

/** An end that is `null` is open. Never both. */
export interface GradeRange {
  readonly system: string;
  readonly from: string | null;
  readonly to: string | null;
}

/** Nothing is asked. */
export const NO_QUESTION: SearchQuestion = {
  q: '',
  in: null,
  types: [],
  routes: null,
  boulders: null,
  topo: false,
};

/** Longer texts are not read. */
export const MAX_TEXT = 100;

/** The types that a filter can have, in the order of its boxes. */
export const TYPES: readonly string[] = [
  ...['sport', 'trad', 'boulder', 'top_rope', 'alpine'],
  ...['ice', 'mixed', 'aid', 'deep_water', 'snow'],
];

const UUID = /^[\da-f]{8}(-[\da-f]{4}){3}-[\da-f]{12}$/i;

/** All grades of a system, from easy to hard. Empty for an unknown one. */
type Steps = (system: string) => readonly string[];

/** Drops what it can't read, because an address can have any text. */
export function readQuestion(params: ParamMap, steps: Steps): SearchQuestion {
  const area = params.get('in');
  const types = params.get('types')?.split(',') ?? [];
  return {
    q: (params.get('q') ?? '').slice(0, MAX_TEXT),
    in: area && UUID.test(area) ? area.toLowerCase() : null,
    types: TYPES.filter((type) => types.includes(type)),
    routes: readRange(params.get('routes'), VALUES.routeGrades, steps),
    boulders: readRange(params.get('boulders'), VALUES.boulderGrades, steps),
    topo: params.get('topo') === 'true',
  };
}

/** From a text such as `yds:5.10a:5.11a`. One of the grades can be empty. */
function readRange(
  text: string | null,
  systems: readonly string[],
  steps: Steps,
): GradeRange | null {
  const [system, from, to, ...rest] = text?.split(':') ?? [];
  if (to === undefined || rest.length || !systems.includes(system) || !(from || to)) return null;
  const grades = steps(system);
  const first = from ? grades.indexOf(from) : 0;
  const last = to ? grades.indexOf(to) : grades.length - 1;
  if (first < 0 || last < first) return null;
  return { system, from: from || null, to: to || null };
}

/** For the address, the request and the package. Leaves out what is not set. */
export function toParams(question: SearchQuestion): Record<string, string> {
  const range = (range: GradeRange | null) =>
    range && `${range.system}:${range.from ?? ''}:${range.to ?? ''}`;
  const params = {
    q: question.q,
    in: question.in,
    types: question.types.join(','),
    routes: range(question.routes),
    boulders: range(question.boulders),
    topo: question.topo && 'true',
  };
  return Object.fromEntries(
    Object.entries(params).filter((param): param is [string, string] => !!param[1]),
  );
}

/** The part of an address after `?`. Two questions with the same text are the same. */
export function textOf(question: SearchQuestion): string {
  return new URLSearchParams(toParams(question)).toString();
}

/** There is no letter or digit in the text, and no filter. The limit does not count. */
export function isEmpty(question: SearchQuestion): boolean {
  return !/[\p{Alphabetic}\p{N}]/u.test(question.q) && filterCount(question) === 0;
}

/** How many of the four filters are set. */
export function filterCount({ types, routes, boulders, topo }: SearchQuestion): number {
  return [types.length > 0, routes, boulders, topo].filter(Boolean).length;
}
