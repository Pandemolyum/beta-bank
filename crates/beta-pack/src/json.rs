//! The JSON format, made from the types of `beta-core`.
//!
//! Every field is always sent. `null` means that the source says nothing.

use std::collections::BTreeMap;

use beta_core::area::{Area, AreaKind, AreaRecord};
use beta_core::grade::Grade;
use beta_core::length::{Covers, Length};
use beta_core::route::{
    Anchor, AnchorKind, Count, CountValue, Hazard, Names, Pitch, Place, PlaceKind, Route,
    RouteRecord, Style, is_dangerous,
};
use beta_core::source::{Source, SourceInfo};
use beta_core::topo::{Marker, Point};
use serde::Serialize;
use serde_json::value::RawValue;
use uuid::Uuid;

use crate::credit::{ATTRIBUTION, Attribution, LICENSE, License, source_url};
use crate::map::MapRow;
use crate::object::Loaded;
use crate::photo::LoadedPhoto;
use crate::tree::{Above, Child, Step};

#[derive(Serialize)]
pub struct Answer<'a> {
    license: License,
    attribution: [Attribution; 2],
    #[serde(flatten)]
    content: Content<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Content<'a> {
    Areas {
        /// The area that the app opens first.
        start: Option<String>,
        areas: Vec<AreaEntry<'a>>,
    },
    Area {
        area: AreaJson<'a>,
    },
    Route {
        route: RouteJson<'a>,
    },
    Photo {
        photo: PhotoJson<'a>,
    },
    Map {
        crags: Vec<CragEntry<'a>>,
        maps: &'a [MapRow],
    },
    Search {
        search: SearchJson<'a>,
    },
}

#[derive(Serialize)]
pub struct AreaJson<'a> {
    pub id: &'a str,
    pub name: Option<&'a str>,
    pub other_names: Vec<&'a str>,
    /// `None` without a tree link.
    pub is_placed: Option<bool>,
    pub paths: Vec<Vec<StepJson<'a>>>,
    pub records: Vec<AreaRecordJson<'a>>,
    pub areas: Vec<AreaEntry<'a>>,
    pub routes: Vec<RouteEntry<'a>>,
    /// Those of the climbs directly in it.
    pub photos: Vec<PhotoJson<'a>>,
}

#[derive(Serialize)]
pub struct RouteJson<'a> {
    pub id: &'a str,
    pub name: Option<&'a str>,
    pub other_names: Vec<&'a str>,
    pub is_placed: Option<bool>,
    pub paths: Vec<Vec<StepJson<'a>>>,
    pub grades: Vec<ListedGrade<'a>>,
    pub grades_conflict: bool,
    pub may_be_closed: bool,
    pub records: Vec<RouteRecordJson<'a>>,
    pub photos: Vec<PhotoJson<'a>>,
}

/// A photo with its credit, and with the lines of all climbs on it. The license of the
/// answer covers the lines, and `license` only the image.
#[derive(Serialize)]
pub struct PhotoJson<'a> {
    file: &'a str,
    source: String,
    source_url: Option<String>,
    /// Plain text.
    author: &'a str,
    license: &'a str,
    license_url: Option<&'a str>,
    uploaded_at: &'a str,
    synced_at: &'a str,
    width: u32,
    height: u32,
    /// From small to large.
    images: Vec<ImageJson<'a>>,
    /// By their first point, from left to right.
    pub lines: Vec<LineJson<'a>>,
}

#[derive(Serialize)]
struct ImageJson<'a> {
    width: u32,
    height: u32,
    url: &'a str,
}

/// `source` and `tag` together identify a line.
#[derive(Serialize)]
pub struct LineJson<'a> {
    climb: ClimbSummary<'a>,
    source: String,
    tag: &'a str,
    /// The photo was replaced after the last edit of the object with the line, so the line
    /// may be in the wrong place.
    is_older_than_photo: bool,
    points: Vec<PointJson>,
}

/// From 0 to 1, or slightly outside.
#[derive(Serialize)]
struct PointJson {
    x: f64,
    y: f64,
    marker: Option<&'static str>,
    is_dotted_after: bool,
}

/// What every list of climbs shows.
#[derive(Serialize)]
pub struct ClimbSummary<'a> {
    id: &'a str,
    pub name: Option<&'a str>,
    grade: Option<GradeJson<'a>>,
    has_other_grades: bool,
    safety: Option<SafetyJson<'a>>,
    styles: Vec<&'a str>,
    may_be_closed: bool,
    has_hazards: bool,
}

/// An area in a path.
#[derive(Serialize)]
pub struct StepJson<'a> {
    id: String,
    name: Option<&'a str>,
    is_placed: bool,
    has_hazards: bool,
}

/// An area in a list.
#[derive(Serialize)]
pub struct AreaEntry<'a> {
    id: &'a str,
    name: Option<&'a str>,
    other_names: Vec<&'a str>,
    kind: Option<&'static str>,
    place: Option<PlaceJson>,
    is_placed: bool,
    /// At any depth.
    climb_count: i64,
    /// The names of the first climbs directly in it, if it is not placed.
    first_climbs: Vec<&'a str>,
    /// Of the area itself.
    has_hazards: bool,
}

/// A point on the map.
#[derive(Serialize)]
pub struct CragEntry<'a> {
    #[serde(flatten)]
    pub area: AreaEntry<'a>,
    /// `Area::places_apart`, in whole metres.
    pub places_apart: Option<u32>,
    /// All areas above, each once and without itself. Sorted.
    pub above: Vec<Uuid>,
}

/// The results of a search.
#[derive(Serialize)]
pub struct SearchJson<'a> {
    /// The area of the limit. `None` if nobody knows it, too.
    pub in_area: Option<InAreaJson<'a>>,
    pub areas: SearchListJson<'a>,
    pub climbs: SearchListJson<'a>,
    /// Areas and climbs that fit only with a typo.
    pub similar: SearchListJson<'a>,
    /// Climbs whose grade or type says too little for the filters.
    pub unclear: SearchListJson<'a>,
}

#[derive(Serialize)]
pub struct InAreaJson<'a> {
    pub id: Uuid,
    pub name: Option<&'a str>,
}

#[derive(Serialize)]
pub struct SearchListJson<'a> {
    /// Of all that fit. `items` has only the first ones.
    pub count: usize,
    pub items: Vec<SearchEntryJson<'a>>,
}

/// Either `climb` or `area` is there, as in every list.
#[derive(Serialize)]
pub struct SearchEntryJson<'a> {
    pub climb: Option<&'a RawValue>,
    pub area: Option<&'a RawValue>,
    /// The other name with the best fit, if it fits better than the name in lists.
    pub other_name: Option<&'a str>,
    /// The two lowest areas of the first path. The lower one is last.
    pub path: &'a RawValue,
    pub has_hazard_above: bool,
}

/// A climb in the list of an area.
#[derive(Serialize)]
pub struct RouteEntry<'a> {
    #[serde(flatten)]
    pub climb: ClimbSummary<'a>,
    other_names: Vec<&'a str>,
    wall_order: Option<i64>,
    is_placed: bool,
}

/// A grade of a climb, with all sources that have it.
#[derive(Serialize)]
pub struct ListedGrade<'a> {
    #[serde(flatten)]
    grade: GradeJson<'a>,
    sources: Vec<String>,
}

/// The fields that the records of areas and climbs share.
#[derive(Serialize)]
struct RecordStart<'a> {
    source: String,
    source_url: Option<String>,
    license: &'a str,
    version: Option<&'a str>,
    synced_at: &'a str,
    missing_since: Option<&'a str>,
    names: NamesJson<'a>,
}

#[derive(Serialize)]
pub struct AreaRecordJson<'a> {
    #[serde(flatten)]
    start: RecordStart<'a>,
    kind: &'static str,
    place: Option<PlaceJson>,
    description: Option<&'a str>,
    hazards: Vec<HazardJson<'a>>,
}

#[derive(Serialize)]
pub struct RouteRecordJson<'a> {
    #[serde(flatten)]
    start: RecordStart<'a>,
    grades: Vec<GradeJson<'a>>,
    styles: Vec<&'a str>,
    length: Option<LengthJson<'a>>,
    bolts: Option<CountJson<'a>>,
    pitch_count: Option<CountJson<'a>>,
    pitches: Vec<PitchJson<'a>>,
    pitches_may_be_missing: bool,
    /// In metres.
    longest_pitch: Option<f64>,
    anchor: Option<AnchorJson<'a>>,
    first_ascent: Option<&'a str>,
    safety: Option<SafetyJson<'a>>,
    description: Option<&'a str>,
    place: Option<PlaceJson>,
    hazards: Vec<HazardJson<'a>>,
}

#[derive(Serialize)]
struct NamesJson<'a> {
    main: Option<&'a str>,
    others: &'a [String],
    has_no_name: bool,
}

#[derive(Serialize)]
struct GradeJson<'a> {
    system: &'a str,
    text: &'a str,
    is_readable: bool,
    uncertain: bool,
}

#[derive(Serialize)]
struct LengthJson<'a> {
    text: &'a str,
    metres: Option<f64>,
    unit_stated: bool,
    covers: &'static str,
}

#[derive(Serialize)]
struct CountJson<'a> {
    text: &'a str,
    kind: &'static str,
    value: Option<u32>,
}

#[derive(Serialize)]
struct PitchJson<'a> {
    number: u32,
    grades: Vec<GradeJson<'a>>,
    length: Option<LengthJson<'a>>,
    hazards: Vec<HazardJson<'a>>,
    /// This and the next fields are `None` if the pitch has no object of its own. The
    /// license is that of the record, but the times can differ.
    source: Option<String>,
    source_url: Option<String>,
    version: Option<&'a str>,
    synced_at: Option<&'a str>,
    missing_since: Option<&'a str>,
}

#[derive(Serialize)]
struct SafetyJson<'a> {
    text: &'a str,
    is_dangerous: bool,
}

#[derive(Serialize)]
struct HazardJson<'a> {
    kind: &'a str,
    text: &'a str,
}

#[derive(Serialize)]
struct AnchorJson<'a> {
    tags: &'a BTreeMap<String, String>,
    kind: Option<&'static str>,
    bolt_count: Option<CountJson<'a>>,
    unstable: bool,
}

#[derive(Serialize)]
struct PlaceJson {
    latitude: f64,
    longitude: f64,
    what: &'static str,
}

impl<'a> Answer<'a> {
    pub fn new(content: Content<'a>) -> Answer<'a> {
        Answer {
            license: LICENSE,
            attribution: ATTRIBUTION,
            content,
        }
    }
}

pub fn paths<'a>(above: &Above, areas: &'a BTreeMap<Uuid, Loaded<Area>>) -> Vec<Vec<StepJson<'a>>> {
    let paths = above.paths.iter().map(|path| {
        let steps = path.iter().map(|step| path_step(step, areas));
        steps.collect()
    });
    paths.collect()
}

pub fn path_step<'a>(step: &Step, areas: &'a BTreeMap<Uuid, Loaded<Area>>) -> StepJson<'a> {
    let area = areas.get(&step.id).map(|area| &area.item);
    StepJson {
        id: step.id.to_string(),
        name: area.and_then(Area::name),
        is_placed: step.is_placed,
        has_hazards: area.is_some_and(Area::has_hazards),
    }
}

pub fn area_entry<'a>(
    is_placed: bool,
    area: &'a Area,
    climb_count: i64,
    first_climbs: Vec<&'a str>,
) -> AreaEntry<'a> {
    AreaEntry {
        id: area.id(),
        name: area.name(),
        other_names: area.other_names(),
        kind: area.kind().map(area_kind),
        place: area.place().map(place),
        is_placed,
        climb_count,
        first_climbs,
        has_hazards: area.has_hazards(),
    }
}

pub fn route_entry<'a>(child: &Child, route: &'a Route) -> RouteEntry<'a> {
    RouteEntry {
        climb: climb_summary(route),
        other_names: route.other_names(),
        wall_order: child.wall_order,
        is_placed: child.is_placed,
    }
}

pub(crate) fn climb_summary(route: &Route) -> ClimbSummary<'_> {
    ClimbSummary {
        id: route.id(),
        name: route.name(),
        grade: route.list_grade().map(grade),
        has_other_grades: route.has_other_grades(),
        safety: route.safety().map(safety),
        styles: route.styles().into_iter().map(style).collect(),
        may_be_closed: route.may_be_closed(),
        has_hazards: route.has_hazards(),
    }
}

/// `climbs` are those with a line on this file.
pub fn photo<'a>(
    file: &'a str,
    loaded: &'a LoadedPhoto,
    climbs: impl Iterator<Item = &'a Loaded<Route>>,
) -> PhotoJson<'a> {
    let LoadedPhoto { photo, images } = loaded;
    let mut lines: Vec<LineJson> = climbs
        .flat_map(|climb| lines(file, loaded, climb))
        .collect();
    // Two climbs can begin at the same point.
    lines.sort_by(|a, b| {
        let x = |line: &LineJson| line.points.first().map_or(0.0, |point| point.x);
        let rest = |line: &LineJson<'a>| (line.climb.name, line.climb.id, line.tag);
        x(a).total_cmp(&x(b)).then_with(|| rest(a).cmp(&rest(b)))
    });
    PhotoJson {
        file,
        source: photo.info.source.to_string(),
        source_url: source_url(&photo.info.source),
        author: &photo.author,
        license: &photo.info.license,
        license_url: photo.license_url.as_deref(),
        uploaded_at: photo.info.version.as_deref().unwrap_or_default(),
        synced_at: &photo.info.synced_at,
        width: photo.width,
        height: photo.height,
        images: images
            .iter()
            .map(|image| ImageJson {
                width: image.width,
                height: image.height,
                url: &image.url,
            })
            .collect(),
        lines,
    }
}

/// The readable lines of a climb on this file.
fn lines<'a>(
    file: &'a str,
    loaded: &'a LoadedPhoto,
    climb: &'a Loaded<Route>,
) -> impl Iterator<Item = LineJson<'a>> {
    let records = climb.item.records().iter();
    let lines = records.flat_map(|record| record.topo_lines.iter().map(move |line| (record, line)));
    lines
        .filter(move |(_, line)| line.photo.as_deref() == Some(file))
        .filter_map(move |(record, line)| {
            let edited_at = climb.edited_at.get(&record.info.source);
            Some(LineJson {
                climb: climb_summary(&climb.item),
                source: record.info.source.to_string(),
                tag: &line.tag,
                is_older_than_photo: edited_at.is_some_and(|time| loaded.photo.is_newer_than(time)),
                points: line.path.as_ref()?.points().iter().map(point).collect(),
            })
        })
}

fn point(point: &Point) -> PointJson {
    PointJson {
        x: point.x.number(),
        y: point.y.number(),
        marker: point.marker.as_ref().map(|marker| match marker {
            Marker::Bolt => "bolt",
            Marker::Anchor => "anchor",
            Marker::Piton => "piton",
            Marker::Sling => "sling",
            Marker::Unfinished => "unfinished",
            Marker::Other(_) => "other",
        }),
        is_dotted_after: point.dotted_after,
    }
}

/// Each grade once, with all its sources.
pub fn grades(route: &Route) -> Vec<ListedGrade<'_>> {
    let grades = route.distinct_grades().into_iter();
    grades
        .map(|(sources, value)| ListedGrade {
            grade: grade(value),
            sources: sources.into_iter().map(Source::to_string).collect(),
        })
        .collect()
}

pub fn area_records(area: &Loaded<Area>) -> Vec<AreaRecordJson<'_>> {
    let records = area.item.records().iter();
    records
        .map(|record| area_record(record, &area.missing_since))
        .collect()
}

pub fn route_records(route: &Loaded<Route>) -> Vec<RouteRecordJson<'_>> {
    let records = route.item.records().iter();
    records
        .map(|record| route_record(record, &route.missing_since))
        .collect()
}

fn area_record<'a>(
    record: &'a AreaRecord,
    missing_since: &'a BTreeMap<Source, String>,
) -> AreaRecordJson<'a> {
    AreaRecordJson {
        start: record_start(&record.info, &record.names, missing_since),
        kind: area_kind(record.kind),
        place: record.place.as_ref().map(place),
        description: record.description.as_deref(),
        hazards: record.hazards.iter().map(hazard).collect(),
    }
}

fn route_record<'a>(
    record: &'a RouteRecord,
    missing_since: &'a BTreeMap<Source, String>,
) -> RouteRecordJson<'a> {
    RouteRecordJson {
        start: record_start(&record.info, &record.names, missing_since),
        grades: record.grades.iter().map(grade).collect(),
        styles: record.styles.iter().map(style).collect(),
        length: record.length.as_ref().map(length),
        bolts: record.bolts.as_ref().map(count),
        pitch_count: record.pitch_count.as_ref().map(count),
        pitches: record
            .pitches
            .iter()
            .map(|value| pitch(value, missing_since))
            .collect(),
        pitches_may_be_missing: record.pitches_may_be_missing,
        longest_pitch: record.longest_pitch(),
        anchor: record.anchor.as_ref().map(anchor),
        first_ascent: record.first_ascent.as_deref(),
        safety: record.safety.as_deref().map(safety),
        description: record.description.as_deref(),
        place: record.place.as_ref().map(place),
        hazards: record.hazards.iter().map(hazard).collect(),
    }
}

fn record_start<'a>(
    info: &'a SourceInfo,
    names: &'a Names,
    missing_since: &'a BTreeMap<Source, String>,
) -> RecordStart<'a> {
    RecordStart {
        source: info.source.to_string(),
        source_url: source_url(&info.source),
        license: &info.license,
        version: info.version.as_deref(),
        synced_at: &info.synced_at,
        missing_since: missing_since.get(&info.source).map(String::as_str),
        names: NamesJson {
            main: names.main.as_deref(),
            others: &names.others,
            has_no_name: names.has_no_name,
        },
    }
}

fn grade(grade: &Grade) -> GradeJson<'_> {
    GradeJson {
        system: grade.system().name(),
        text: grade.text(),
        is_readable: grade.rows().is_some(),
        uncertain: grade.uncertain(),
    }
}

fn length(length: &Length) -> LengthJson<'_> {
    LengthJson {
        text: &length.text,
        metres: length.metres,
        unit_stated: length.unit.is_some(),
        covers: match length.covers {
            Covers::WholeRoute => "whole_route",
            Covers::NotStated => "not_stated",
        },
    }
}

fn count(count: &Count) -> CountJson<'_> {
    let (kind, value) = match count.value {
        CountValue::Number(number) => ("number", Some(number)),
        CountValue::SomeNumber => ("some", None),
        CountValue::Unreadable => ("unreadable", None),
    };
    CountJson {
        text: &count.text,
        kind,
        value,
    }
}

fn pitch<'a>(pitch: &'a Pitch, missing_since: &'a BTreeMap<Source, String>) -> PitchJson<'a> {
    let info = pitch.info.as_ref();
    PitchJson {
        number: pitch.number,
        grades: pitch.grades.iter().map(grade).collect(),
        length: pitch.length.as_ref().map(length),
        hazards: pitch.hazards.iter().map(hazard).collect(),
        source: info.map(|info| info.source.to_string()),
        source_url: info.and_then(|info| source_url(&info.source)),
        version: info.and_then(|info| info.version.as_deref()),
        synced_at: info.map(|info| info.synced_at.as_str()),
        missing_since: info
            .and_then(|info| missing_since.get(&info.source))
            .map(String::as_str),
    }
}

fn safety(text: &str) -> SafetyJson<'_> {
    SafetyJson {
        text,
        is_dangerous: is_dangerous(text),
    }
}

fn hazard(hazard: &Hazard) -> HazardJson<'_> {
    HazardJson {
        kind: &hazard.kind,
        text: &hazard.text,
    }
}

fn anchor(anchor: &Anchor) -> AnchorJson<'_> {
    AnchorJson {
        tags: &anchor.tags,
        kind: anchor.kind.as_ref().map(|kind| match kind {
            AnchorKind::Bolted => "bolted",
            AnchorKind::Sling => "sling",
            AnchorKind::Tree => "tree",
            AnchorKind::TradGear => "trad_gear",
            AnchorKind::Missing => "missing",
            // Its text is in the tags. A free text "missing" must not look like
            // the warning.
            AnchorKind::Other(_) => "other",
        }),
        bolt_count: anchor.bolt_count.as_ref().map(count),
        unstable: anchor.unstable,
    }
}

fn place(place: &Place) -> PlaceJson {
    PlaceJson {
        latitude: place.latitude,
        longitude: place.longitude,
        what: match place.what {
            PlaceKind::Start => "start",
            PlaceKind::Top => "top",
            PlaceKind::Centre => "centre",
            PlaceKind::ItsArea => "its_area",
        },
    }
}

fn style(style: &Style) -> &str {
    style.name()
}

fn area_kind(kind: AreaKind) -> &'static str {
    match kind {
        AreaKind::Area => "area",
        AreaKind::Crag => "crag",
        AreaKind::Boulder => "boulder",
    }
}

#[cfg(test)]
mod tests {
    use beta_core::osm::{self, OsmObject, OsmRecord};
    use beta_core::source::OsmKind;
    use serde_json::{Value, json};

    use super::*;

    fn json(value: impl Serialize) -> Value {
        serde_json::to_value(value).unwrap()
    }

    /// The JSON of a point in OSM with these tags.
    fn climb(climbing: &str, tags: &[(&str, &str)]) -> Value {
        let kind = [("climbing", climbing)];
        let tags = tags.iter().chain(&kind);
        let object = OsmObject {
            kind: OsmKind::Node,
            id: 1,
            version: 1,
            latitude: 37.7,
            longitude: -83.7,
            tags: tags.map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            parents: Vec::new(),
            members: Vec::new(),
            has_unread_lines: false,
        };
        match osm::read(&object, "2026-01-01T00:00:00Z") {
            Some(OsmRecord::Route(record)) => json(route_record(&record, &BTreeMap::new())),
            other => panic!("not a climb: {other:?}"),
        }
    }

    #[test]
    fn a_free_text_does_not_look_like_a_missing_anchor() {
        let kind = |tag: (&str, &str)| climb("route_bottom", &[tag])["anchor"]["kind"].clone();
        assert_eq!(kind(("climbing:hazard:missing_anchor", "yes")), "missing");
        assert_eq!(kind(("climbing:anchor", "missing")), "other");
        assert_eq!(kind(("climbing:anchor", "bolted")), "bolted");
        assert_eq!(kind(("climbing:anchor", "textile")), "sling");
        assert_eq!(kind(("climbing:anchor", "tree")), "tree");
        assert_eq!(kind(("climbing:anchor", "trad")), "trad_gear");
        assert_eq!(kind(("climbing:chains", "yes")), json!(null));

        let tags = [
            ("climbing:anchor", "missing"),
            ("climbing:bolts", "2"),
            ("climbing:hazard:unstable_anchor", "yes"),
        ];
        let top = climb("route_top", &tags);
        let expected = json!({
            "tags": BTreeMap::from(tags),
            "kind": "other",
            "bolt_count": { "text": "2", "kind": "number", "value": 2 },
            "unstable": true
        });
        assert_eq!(top["anchor"], expected);
        assert_eq!(top["place"]["what"], "top");
    }

    #[test]
    fn a_count_says_if_it_is_a_number() {
        for (text, kind, value) in [
            ("no", "number", json!(0)),
            ("12", "number", json!(12)),
            ("yes", "some", json!(null)),
            ("many", "unreadable", json!(null)),
        ] {
            let bolts = &climb("route_bottom", &[("climbing:bolts", text)])["bolts"];
            let expected = json!({ "text": text, "kind": kind, "value": value });
            assert_eq!(*bolts, expected);
        }
        assert_eq!(climb("route_bottom", &[])["bolts"], json!(null));
    }

    #[test]
    fn a_length_says_what_it_covers() {
        let tags = [("climbing:length", "30 m"), ("climbing:pitches", "1")];
        let expected = json!({
            "text": "30 m", "metres": 30.0, "unit_stated": true, "covers": "whole_route"
        });
        assert_eq!(climb("route_bottom", &tags)["length"], expected);
    }

    #[test]
    fn systems_and_styles_have_fixed_texts() {
        for (key, system) in [
            ("yds_class", "yds"),
            ("hueco", "hueco"),
            ("french", "french"),
            ("fb", "font"),
            ("uiaa", "uiaa"),
            ("saxon", "saxon"),
        ] {
            let key = format!("climbing:grade:{key}");
            let grades = &climb("route_bottom", &[(&key, "x?")])["grades"];
            let expected = json!([{
                "system": system, "text": "x?", "is_readable": false, "uncertain": true
            }]);
            assert_eq!(*grades, expected);
        }
        let styles = [
            (Style::Sport, "sport"),
            (Style::Trad, "trad"),
            (Style::Boulder, "boulder"),
            (Style::TopRope, "top_rope"),
            (Style::Alpine, "alpine"),
            (Style::Ice, "ice"),
            (Style::Mixed, "mixed"),
            (Style::Aid, "aid"),
            (Style::DeepWater, "deep_water"),
            (Style::Snow, "snow"),
            (Style::Other("via ferrata".to_string()), "via ferrata"),
        ];
        for (value, text) in &styles {
            assert_eq!(style(value), *text);
        }
        let kinds = [AreaKind::Area, AreaKind::Crag, AreaKind::Boulder].map(area_kind);
        assert_eq!(kinds, ["area", "crag", "boulder"]);
    }
}
