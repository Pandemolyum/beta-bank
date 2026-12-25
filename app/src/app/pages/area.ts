import { Component, LOCALE_ID, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AreaEntry, ClimbEntry } from '../core/api-types';
import { Server } from '../core/server';
import { Attribution } from '../shared/attribution';
import { Icon } from '../shared/icon';
import {
  PLACES,
  STYLES,
  climbCount,
  hazardText,
  isDangerous,
  label,
  sourceNames,
} from '../shared/labels';
import { LoadState } from '../shared/load-state';
import { PageHeading } from '../shared/page-heading';
import { PathNav } from '../shared/path-nav';
import { Sources } from '../shared/sources';
import { Warnings, goneWarning } from '../shared/warnings';

interface Section {
  readonly title: string;
  readonly areas: readonly AreaEntry[];
  readonly climbs: readonly ClimbEntry[];
  /** Areas that are left out, because they are not placed and have no climbs. */
  readonly leftOut: number;
}

@Component({
  selector: 'app-area',
  imports: [Attribution, Icon, LoadState, PageHeading, PathNav, RouterLink, Sources, Warnings],
  templateUrl: './area.html',
  styleUrl: './area.scss',
})
export class Area {
  /** From the address of the page. */
  readonly id = input.required<string>();

  private readonly locale = inject(LOCALE_ID);
  protected readonly resource = inject(Server).area(this.id);
  protected readonly answer = computed(() =>
    this.resource.hasValue() ? this.resource.value() : undefined,
  );

  protected readonly warnings = computed(() => {
    const records = this.answer()?.area.records ?? [];
    const hazards = records.flatMap((record) => record.hazards.map(hazardText));
    return [...new Set([...goneWarning('area', records, this.locale), ...hazards])];
  });

  protected readonly sections = computed(() => {
    const areas = this.answer()?.area.areas ?? [];
    const climbs = this.answer()?.area.routes ?? [];
    const placed = climbs.filter((climb) => climb.is_placed);
    const inOrder = placed.filter((climb) => climb.wall_order !== null);
    const others = placed.filter((climb) => climb.wall_order === null);
    const notPlaced = areas.filter((area) => !area.is_placed);
    const withClimbs = notPlaced.filter((area) => area.climb_count > 0);

    const section = (title: string, content: Partial<Section>): Section => {
      return { title, areas: [], climbs: [], leftOut: 0, ...content };
    };
    const sections = [
      section('Areas', { areas: areas.filter((area) => area.is_placed) }),
      section('Climbs from left to right', { climbs: inOrder }),
      section(inOrder.length ? 'Place along the wall unknown' : 'Climbs', { climbs: others }),
      section('Not sorted into an area yet', {
        areas: withClimbs,
        climbs: climbs.filter((climb) => !climb.is_placed),
        leftOut: notPlaced.length - withClimbs.length,
      }),
    ];
    return sections.filter(
      ({ areas, climbs, leftOut }) => areas.length || climbs.length || leftOut,
    );
  });

  protected readonly descriptions = computed(() => {
    const records = this.answer()?.area.records ?? [];
    return records.filter((record) => record.description !== null);
  });

  protected readonly positions = computed(() => {
    const records = this.answer()?.area.records ?? [];
    return records.flatMap(({ place, source }) => (place ? [{ place, source }] : []));
  });

  protected readonly climbCount = climbCount;
  protected readonly isDangerous = isDangerous;
  protected readonly sourceNames = sourceNames;

  protected styles(climb: ClimbEntry): string {
    return climb.styles.map((style) => label(STYLES, style)).join(', ');
  }

  protected firstClimbs(area: AreaEntry): string {
    const names = area.first_climbs.join(', ');
    return area.climb_count > area.first_climbs.length ? `${names}, …` : names;
  }

  protected placeLabel(what: string): string {
    return label(PLACES, what);
  }
}
