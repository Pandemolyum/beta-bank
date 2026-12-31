import { Component, LOCALE_ID, computed, inject, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AreaEntry, ClimbEntry } from '../core/api-types';
import { Conversion } from '../core/conversion';
import { downloadedAtOf } from '../core/download-answers';
import { Downloads } from '../core/downloads';
import { Server, answerOf } from '../core/server';
import { Settings } from '../core/settings';
import { AreaRow } from '../shared/area-row';
import { Attribution } from '../shared/attribution';
import { ClimbRow } from '../shared/climb-row';
import {
  GRADE_SYSTEMS,
  PLACES,
  hazardText,
  label,
  positionText,
  sourceNames,
} from '../shared/labels';
import { DownloadArea } from '../shared/download-area';
import { DownloadNote } from '../shared/download-note';
import { LoadState } from '../shared/load-state';
import { PageHeading } from '../shared/page-heading';
import { PathNav } from '../shared/path-nav';
import { PhotoPreview } from '../shared/photo-preview';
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
  imports: [
    AreaRow,
    Attribution,
    ClimbRow,
    DownloadArea,
    DownloadNote,
    LoadState,
    PageHeading,
    PathNav,
    PhotoPreview,
    RouterLink,
    Sources,
    Warnings,
  ],
  templateUrl: './area.html',
  styleUrl: './area.scss',
})
export class Area {
  /** From the address of the page. */
  readonly id = input.required<string>();

  private readonly conversion = inject(Conversion);
  private readonly choices = inject(Settings).choices;
  private readonly locale = inject(LOCALE_ID);
  protected readonly resource = inject(Server).area(this.id);
  protected readonly answer = answerOf(this.resource);
  protected readonly downloadedAt = downloadedAtOf(this.resource);
  protected readonly canDownload = inject(Downloads).isAvailable;

  private readonly records = computed(() => this.answer()?.area.records ?? []);

  protected readonly warnings = computed(() => {
    const records = this.records();
    const hazards = records.flatMap((record) => record.hazards.map(hazardText));
    return [...goneWarning('area', records, this.locale), ...hazards];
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

  /** Such as "French (routes) and Font (boulders)". Empty if no grade in the lists is converted. */
  protected readonly convertedTo = computed(() => {
    const climbs = this.answer()?.area.routes ?? [];
    const isConverted = ({ grade }: ClimbEntry) =>
      grade !== null && this.conversion.grade(grade).kind === 'converted';
    if (!climbs.some(isConverted)) return '';
    const { routeGrades, boulderGrades } = this.choices();
    const systems = [
      ...(routeGrades ? [`${label(GRADE_SYSTEMS, routeGrades)} (routes)`] : []),
      ...(boulderGrades ? [`${label(GRADE_SYSTEMS, boulderGrades)} (boulders)`] : []),
    ];
    return systems.join(' and ');
  });

  protected readonly descriptions = computed(() =>
    this.records().filter((record) => record.description !== null),
  );

  protected readonly positions = computed(() =>
    this.records().flatMap(({ place, source }) => (place ? [{ place, source }] : [])),
  );

  protected readonly positionText = positionText;
  protected readonly sourceNames = sourceNames;

  protected placeLabel(what: string): string {
    return label(PLACES, what);
  }
}
