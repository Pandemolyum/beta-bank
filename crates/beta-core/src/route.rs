//! A route, and what each source says about it.

use std::collections::{BTreeMap, BTreeSet};

use crate::grade::Grade;
use crate::length::Length;
use crate::source::{self, Record, Source, SourceInfo};
use crate::topo::TopoPath;

/// Our own ID, and the records that describe the route.
///
/// If sources disagree, all their values are returned. Only lists choose one name,
/// with [`Route::name`].
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    id: String,
    records: Vec<RouteRecord>,
}

/// What one source says about a route.
///
/// A field that is `None` or empty is not recorded. A value that is recorded
/// but unreadable keeps its text.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteRecord {
    pub info: SourceInfo,
    pub names: Names,
    pub grades: Vec<Grade>,
    pub styles: BTreeSet<Style>,
    pub length: Option<Length>,
    pub bolts: Option<Count>,
    pub pitch_count: Option<Count>,
    /// Only pitches that the source describes one by one.
    pub pitches: Vec<Pitch>,
    /// The source names a part of the route that we did not get. It could be a
    /// pitch that is not in `pitches`.
    pub pitches_may_be_missing: bool,
    pub anchor: Option<Anchor>,
    pub first_ascent: Option<String>,
    pub safety: Option<String>,
    pub description: Option<String>,
    pub place: Option<Place>,
    pub hazards: Vec<Hazard>,
    pub parents: Vec<ParentLink>,
    pub topo_lines: Vec<TopoLine>,
}

/// Never an ID: many routes share their name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub main: Option<String>,
    pub others: Vec<String>,
    /// The source says that there is no name. Different from a missing name.
    pub has_no_name: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Style {
    Sport,
    Trad,
    Boulder,
    TopRope,
    Alpine,
    Ice,
    Mixed,
    Aid,
    DeepWater,
    Snow,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Count {
    pub text: String,
    pub value: CountValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountValue {
    /// 0 means that there are none.
    Number(u32),
    /// At least one, but the source does not say how many.
    SomeNumber,
    Unreadable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pitch {
    /// Set if the source has a separate object for the pitch.
    pub info: Option<SourceInfo>,
    /// Starts at 1.
    pub number: u32,
    pub grades: Vec<Grade>,
    pub length: Option<Length>,
    pub hazards: Vec<Hazard>,
}

/// A danger that the source names. No hazard means only that the source names none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hazard {
    /// The last part of the tag, such as `long_runout`.
    pub kind: String,
    /// `yes`, or another text such as a number of metres.
    pub text: String,
}

/// What a source says about the anchor. Nothing in it means that lowering off
/// is safe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    /// The tags that describe the anchor, unchanged.
    pub tags: BTreeMap<String, String>,
    pub kind: Option<AnchorKind>,
    pub bolt_count: Option<Count>,
    /// The source warns that the anchor is in poor condition.
    pub unstable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorKind {
    Bolted,
    Sling,
    Tree,
    TradGear,
    /// The source says that there is no anchor.
    Missing,
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
    pub what: PlaceKind,
}

/// What a position describes. Only `Start` may be shown as the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    Start,
    Top,
    Centre,
    /// The position of the area, given for a climb in it.
    ItsArea,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentLink {
    pub area: Source,
    /// The order along the wall. It belongs to the link, because a route can
    /// be in two areas.
    pub order: Option<u32>,
}

/// A line on a photo. The source and the tag together identify it.
#[derive(Clone, Debug, PartialEq)]
pub struct TopoLine {
    /// Such as `wikimedia_commons:2:path`.
    pub tag: String,
    /// The file name on Commons, as in [`Source::Commons`].
    pub photo: Option<String>,
    pub text: String,
    /// `None` if the text is unreadable.
    pub path: Option<TopoPath>,
}

impl Style {
    /// All that have a name of their own.
    const KNOWN: [Style; 10] = [
        Style::Sport,
        Style::Trad,
        Style::Boulder,
        Style::TopRope,
        Style::Alpine,
        Style::Ice,
        Style::Mixed,
        Style::Aid,
        Style::DeepWater,
        Style::Snow,
    ];

    /// As in the answers of the API.
    pub fn name(&self) -> &str {
        match self {
            Style::Sport => "sport",
            Style::Trad => "trad",
            Style::Boulder => "boulder",
            Style::TopRope => "top_rope",
            Style::Alpine => "alpine",
            Style::Ice => "ice",
            Style::Mixed => "mixed",
            Style::Aid => "aid",
            Style::DeepWater => "deep_water",
            Style::Snow => "snow",
            Style::Other(text) => text,
        }
    }

    /// The opposite of `name`. `None` for an unknown name.
    pub fn from_name(name: &str) -> Option<Style> {
        Style::KNOWN.into_iter().find(|style| style.name() == name)
    }
}

impl Route {
    pub fn new(id: String) -> Route {
        Route {
            id,
            records: Vec::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn records(&self) -> &[RouteRecord] {
        &self.records
    }

    /// Links a record. Replaces the one with the same source, if there is one.
    pub fn set_record(&mut self, record: RouteRecord) {
        source::set_record(&mut self.records, record);
    }

    pub fn remove_record(&mut self, source: &Source) -> Option<RouteRecord> {
        source::remove_record(&mut self.records, source)
    }

    /// True if a record comes from a user.
    pub fn has_local_edits(&self) -> bool {
        source::has_local_edits(&self.records)
    }

    pub fn names(&self) -> Vec<(&Source, &Names)> {
        self.values(|r| (r.names != Names::default()).then_some(&r.names))
    }

    /// The main name of the first record that has one. For lists.
    pub fn name(&self) -> Option<&str> {
        main_name(self.records.iter().map(|r| &r.names))
    }

    /// Every main or other name in any record, except the one that [`Route::name`]
    /// returns. Each text once.
    pub fn other_names(&self) -> Vec<&str> {
        other_names(self.records.iter().map(|r| &r.names))
    }

    /// Grades of the whole route. Those of single pitches are in the records.
    pub fn grades(&self) -> Vec<(&Source, &Grade)> {
        self.values(|r| &r.grades)
    }

    /// Grades of the whole route. The same text in the same system appears once,
    /// with all its sources.
    pub fn distinct_grades(&self) -> Vec<(Vec<&Source>, &Grade)> {
        let mut distinct: Vec<(Vec<&Source>, &Grade)> = Vec::new();
        for (source, grade) in self.grades() {
            match distinct.iter_mut().find(|(_, other)| *other == grade) {
                Some((sources, _)) if sources.contains(&source) => {}
                Some((sources, _)) => sources.push(source),
                None => distinct.push((vec![source], grade)),
            }
        }
        distinct
    }

    /// For lists: the first grade of the first record from OpenBeta that has one, or
    /// else the first grade of any record.
    pub fn list_grade(&self) -> Option<&Grade> {
        let is_openbeta = |r: &&RouteRecord| matches!(r.info.source, Source::OpenBeta(..));
        let openbeta = self.records.iter().filter(is_openbeta);
        openbeta.chain(&self.records).find_map(|r| r.grades.first())
    }

    /// There is more than one text or system.
    pub fn has_other_grades(&self) -> bool {
        self.distinct_grades().len() > 1
    }

    /// Two records have grades that can be compared, and no grade of the one overlaps
    /// a grade of the other. Grades inside one record are never compared.
    pub fn grades_conflict(&self) -> bool {
        let conflict = |one: &RouteRecord, other: &RouteRecord| {
            let grades = one.grades.iter();
            let overlaps =
                grades.flat_map(|grade| other.grades.iter().filter_map(|o| grade.overlaps(o)));
            // `true` is the larger one, and nothing to compare gives `None`.
            overlaps.max() == Some(false)
        };
        self.records.iter().enumerate().any(|(index, one)| {
            let mut others = self.records.iter().skip(index + 1);
            others.any(|other| conflict(one, other))
        })
    }

    /// A name in any record contains the word "closed". It can also mean that the
    /// climb is reserved, so this is no proof of a closure.
    pub fn may_be_closed(&self) -> bool {
        self.records.iter().any(|r| r.names.say_closed())
    }

    /// For lists: the safety rating of the first record that has one.
    pub fn safety(&self) -> Option<&str> {
        self.records.iter().find_map(|r| r.safety.as_deref())
    }

    /// A record or one of its pitches has a hazard.
    pub fn has_hazards(&self) -> bool {
        self.records
            .iter()
            .any(|r| !r.hazards.is_empty() || r.pitches.iter().any(|p| !p.hazards.is_empty()))
    }

    /// The files with a readable line, each once, in the order of the records and of the
    /// numbers in their tags.
    pub fn photos(&self) -> Vec<&str> {
        let mut photos: Vec<&str> = Vec::new();
        for line in self.records.iter().flat_map(|r| &r.topo_lines) {
            let photo = line.photo.as_deref().filter(|photo| !photo.is_empty());
            if let Some(photo) = photo
                && line.path.is_some()
                && !photos.contains(&photo)
            {
                photos.push(photo);
            }
        }
        photos
    }

    /// The styles of all records together.
    pub fn styles(&self) -> BTreeSet<&Style> {
        self.records.iter().flat_map(|r| &r.styles).collect()
    }

    /// Lengths of the whole route. Those of single pitches are in the records.
    pub fn lengths(&self) -> Vec<(&Source, &Length)> {
        self.values(|r| &r.length)
    }

    pub fn bolts(&self) -> Vec<(&Source, &Count)> {
        self.values(|r| &r.bolts)
    }

    pub fn anchors(&self) -> Vec<(&Source, &Anchor)> {
        self.values(|r| &r.anchor)
    }

    pub fn places(&self) -> Vec<(&Source, &Place)> {
        self.values(|r| &r.place)
    }

    /// The values of one field in all records, each with its source.
    fn values<'a, T: 'a, I>(
        &'a self,
        field: impl Fn(&'a RouteRecord) -> I,
    ) -> Vec<(&'a Source, &'a T)>
    where
        I: IntoIterator<Item = &'a T>,
    {
        self.records
            .iter()
            .flat_map(|r| field(r).into_iter().map(|value| (&r.info.source, value)))
            .collect()
    }
}

impl RouteRecord {
    /// All fields except `info` are empty.
    pub fn new(info: SourceInfo) -> RouteRecord {
        RouteRecord {
            info,
            names: Names::default(),
            grades: Vec::new(),
            styles: BTreeSet::new(),
            length: None,
            bolts: None,
            pitch_count: None,
            pitches: Vec::new(),
            pitches_may_be_missing: false,
            anchor: None,
            first_ascent: None,
            safety: None,
            description: None,
            place: None,
            hazards: Vec::new(),
            parents: Vec::new(),
            topo_lines: Vec::new(),
        }
    }

    /// The longest pitch in metres. `None` if a pitch has no readable length
    /// or could be missing, because the result would then be too short.
    pub fn longest_pitch(&self) -> Option<f64> {
        let count = self.pitch_count.as_ref();
        let lengths = pitch_lengths(&self.pitches, count, self.pitches_may_be_missing)?;
        lengths.into_iter().reduce(f64::max)
    }
}

impl Names {
    /// A name contains the word "closed". A word is a run of letters.
    pub fn say_closed(&self) -> bool {
        self.main.iter().chain(&self.others).any(|name| {
            name.split(|c: char| !c.is_alphabetic())
                .any(|word| word.eq_ignore_ascii_case("closed"))
        })
    }
}

/// The safety ratings `R` and `X`: a fall can cause injuries or death. `false` for any
/// other text is no promise that the climb is safe.
pub fn is_dangerous(safety: &str) -> bool {
    matches!(safety, "R" | "X")
}

pub(crate) fn main_name<'a>(names: impl Iterator<Item = &'a Names>) -> Option<&'a str> {
    names.filter_map(|names| names.main.as_deref()).next()
}

pub(crate) fn other_names<'a>(names: impl Iterator<Item = &'a Names> + Clone) -> Vec<&'a str> {
    let main = main_name(names.clone());
    let mut others: Vec<&str> = Vec::new();
    for name in names.flat_map(|names| names.main.iter().chain(&names.others)) {
        if main != Some(name) && !others.contains(&name.as_str()) {
            others.push(name);
        }
    }
    others
}

/// The length of every pitch in metres. `None` if one is unknown or could be
/// missing. If the source states the number of pitches, only that number decides
/// if one is missing.
pub(crate) fn pitch_lengths(
    pitches: &[Pitch],
    pitch_count: Option<&Count>,
    may_be_missing: bool,
) -> Option<Vec<f64>> {
    let is_complete = match pitch_count.map(|count| count.value) {
        Some(CountValue::Number(count)) => usize::try_from(count) == Ok(pitches.len()),
        _ => !may_be_missing,
    };
    if !is_complete {
        return None;
    }
    pitches.iter().map(|p| p.length.as_ref()?.metres).collect()
}

impl Record for RouteRecord {
    fn source(&self) -> &Source {
        &self.info.source
    }
}

impl Count {
    /// Reads a text that contains only digits.
    pub fn read(text: &str) -> Count {
        // `parse` alone would also accept `+5`.
        let digits = text.chars().all(|c| c.is_ascii_digit());
        let number = text.parse().ok().filter(|_| digits);
        Count {
            text: text.to_string(),
            value: number.map_or(CountValue::Unreadable, CountValue::Number),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grade::System;
    use crate::length::Covers;
    use crate::source::{OpenBetaKind, OsmKind};

    fn record(source: Source) -> RouteRecord {
        RouteRecord::new(SourceInfo {
            source,
            version: None,
            license: "ODbL-1.0".to_string(),
            synced_at: "2026-12-23T00:00:00Z".to_string(),
            original: BTreeMap::new(),
        })
    }

    fn named(source: Source, name: &str) -> RouteRecord {
        let mut record = record(source);
        record.names.main = Some(name.to_string());
        record
    }

    fn pitch(number: u32, length: &str) -> Pitch {
        Pitch {
            info: None,
            number,
            grades: Vec::new(),
            length: Some(Length::read(length, Covers::NotStated)),
            hazards: Vec::new(),
        }
    }

    #[test]
    fn the_name_of_a_style_reads_as_the_same_style() {
        for style in Style::KNOWN {
            assert_eq!(Style::from_name(style.name()), Some(style));
        }
        for unknown in ["sprot", "Sport", "via ferrata", ""] {
            assert_eq!(Style::from_name(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn a_record_replaces_the_one_with_the_same_source() {
        let (a, b) = (Source::Osm(OsmKind::Node, 1), Source::Osm(OsmKind::Way, 1));
        let mut route = Route::new("r1".to_string());
        route.set_record(named(a.clone(), "Old"));
        route.set_record(named(b.clone(), "Other"));
        route.set_record(named(a.clone(), "New"));

        let names: Vec<_> = route
            .names()
            .into_iter()
            .map(|(source, names)| (source.clone(), names.main.clone().unwrap()))
            .collect();
        assert_eq!(
            names,
            [(a.clone(), "New".into()), (b.clone(), "Other".into())]
        );

        assert_eq!(route.remove_record(&a).unwrap().names.main.unwrap(), "New");
        assert_eq!(route.remove_record(&a), None);
        assert_eq!(route.records().len(), 1);
        assert_eq!(route.id(), "r1");
    }

    #[test]
    fn a_list_has_one_name_and_all_others() {
        let mut route = Route::new("r1".to_string());
        assert_eq!((route.name(), route.other_names()), (None, vec![]));

        let osm = |id| Source::Osm(OsmKind::Node, id);
        let mut without_main = record(osm(1));
        without_main.names.others = vec!["J. M.".into(), "Jac Mac".into()];
        route.set_record(without_main);
        assert_eq!(route.name(), None);
        assert_eq!(route.other_names(), ["J. M.", "Jac Mac"]);

        route.set_record(named(osm(2), "Jac Mac"));
        route.set_record(named(osm(3), "Jac Mac (closed)"));
        route.set_record(named(osm(4), "Jac Mac (closed)"));
        assert_eq!(route.name(), Some("Jac Mac"));
        assert_eq!(route.other_names(), ["J. M.", "Jac Mac (closed)"]);
    }

    #[test]
    fn a_grade_is_listed_once_for_each_system_and_text() {
        let graded = |id, grades: &[(System, &str)]| {
            let mut record = record(Source::Osm(OsmKind::Node, id));
            let grades = grades.iter();
            record.grades = grades
                .map(|(s, text)| Grade::read(s.clone(), text))
                .collect();
            record
        };
        let listed = |records: &[RouteRecord]| -> Vec<(System, String, Vec<String>)> {
            let mut route = Route::new("r1".to_string());
            for record in records {
                route.set_record(record.clone());
            }
            let grades = route.distinct_grades().into_iter();
            grades
                .map(|(sources, grade)| {
                    let sources = sources.iter().map(|s| s.to_string()).collect();
                    (grade.system().clone(), grade.text().to_string(), sources)
                })
                .collect()
        };
        let one = || "osm/node/1".to_string();
        let two = || "osm/node/2".to_string();

        let same = [
            graded(1, &[(System::Yds, "5.10a")]),
            graded(2, &[(System::Yds, "5.10a")]),
        ];
        let expected = [(System::Yds, "5.10a".to_string(), vec![one(), two()])];
        assert_eq!(listed(&same), expected);

        let different = [
            graded(1, &[(System::Yds, "5.12d")]),
            graded(2, &[(System::Yds, "5.10c")]),
        ];
        let expected = [
            (System::Yds, "5.12d".to_string(), vec![one()]),
            (System::Yds, "5.10c".to_string(), vec![two()]),
        ];
        assert_eq!(listed(&different), expected);

        // "6a" is another grade in the other system.
        let systems = [graded(1, &[(System::French, "6a"), (System::Font, "6a")])];
        let expected = [
            (System::French, "6a".to_string(), vec![one()]),
            (System::Font, "6a".to_string(), vec![one()]),
        ];
        assert_eq!(listed(&systems), expected);
    }

    const YDS: System = System::Yds;

    /// A record for each entry: if it is from OpenBeta, and its grades.
    fn graded(records: &[(bool, &[(System, &str)])]) -> Route {
        let mut route = Route::new("r1".to_string());
        for (number, (is_openbeta, grades)) in (1..).zip(records) {
            let mut record = record(if *is_openbeta {
                Source::OpenBeta(OpenBetaKind::Climb, format!("c{number}"))
            } else {
                Source::Osm(OsmKind::Node, number)
            });
            let grades = grades.iter();
            record.grades = grades
                .map(|(system, text)| Grade::read(system.clone(), text))
                .collect();
            route.set_record(record);
        }
        route
    }

    #[test]
    fn a_list_has_the_grade_of_openbeta() {
        let listed = |records: &[(bool, &[(System, &str)])]| {
            let route = graded(records);
            let grade = route.list_grade().map(|grade| grade.text().to_string());
            (grade, route.has_other_grades())
        };
        let both = [(false, &[(YDS, "5.10c")][..]), (true, &[(YDS, "5.11")])];
        assert_eq!(listed(&both), (Some("5.11".to_string()), true));
        let same = [(false, &[(YDS, "5.11")][..]), (true, &[(YDS, "5.11")])];
        assert_eq!(listed(&same), (Some("5.11".to_string()), false));
        // The first record of OpenBeta that has one.
        let late = [
            (false, &[(YDS, "5.9")][..]),
            (true, &[]),
            (true, &[(YDS, "5.7"), (YDS, "5.8")]),
        ];
        assert_eq!(listed(&late), (Some("5.7".to_string()), true));
        let only_osm = [(false, &[][..]), (false, &[(YDS, "5.9")]), (true, &[])];
        assert_eq!(listed(&only_osm), (Some("5.9".to_string()), false));
        assert_eq!(listed(&[(false, &[]), (true, &[])]), (None, false));
        assert_eq!(listed(&[]), (None, false));
        // The same text in two systems.
        let systems = [(false, &[(System::French, "6a"), (System::Font, "6a")][..])];
        assert_eq!(listed(&systems), (Some("6a".to_string()), true));
    }

    #[test]
    fn grades_of_two_records_are_in_conflict_if_none_overlap() {
        let conflict = |one: &[(System, &str)], other: &[(System, &str)]| {
            let conflict = graded(&[(false, one), (true, other)]).grades_conflict();
            // In either order.
            assert_eq!(
                graded(&[(true, other), (false, one)]).grades_conflict(),
                conflict
            );
            conflict
        };
        assert!(conflict(&[(YDS, "5.10c")], &[(YDS, "5.11")]));
        assert!(!conflict(&[(YDS, "5.10c")], &[(YDS, "5.10")]));
        // "Infectious". One pair is enough.
        let infectious = [(System::Uiaa, "9-"), (YDS, "5.12b")];
        assert!(!conflict(&infectious, &[(YDS, "5.12b")]));
        assert_eq!(
            graded(&[(false, &infectious), (true, &[(YDS, "5.12b")])])
                .list_grade()
                .map(Grade::text),
            Some("5.12b")
        );
        // Nothing to compare.
        assert!(!conflict(&[(System::Hueco, "V1")], &[(YDS, "5.9")]));
        assert!(!conflict(&[(YDS, "3rd")], &[(YDS, "5.2")]));
        assert!(!conflict(&[], &[(YDS, "5.2")]));
        // An unreadable grade does not hide the conflict of the others.
        assert!(conflict(&[(YDS, "3rd"), (YDS, "5.9")], &[(YDS, "5.2")]));

        // Never inside one record.
        assert!(!graded(&[(false, &[(YDS, "5.2"), (YDS, "5.12")])]).grades_conflict());
        // The first and the third record.
        let three = [
            (false, &[(YDS, "5.2")][..]),
            (false, &[]),
            (true, &[(YDS, "5.12")]),
        ];
        assert!(graded(&three).grades_conflict());
    }

    #[test]
    fn a_name_says_closed_only_as_a_whole_word() {
        for (name, is_closed) in [
            ("Jac Mac (closed)", true),
            ("Finger Lickin' Good (CLOSED)", true),
            ("Closed Project", true),
            ("closed", true),
            ("Close Encounters with a Wench", false),
            ("Enclosed", false),
            ("Closedown", false),
            ("Éclosed", false),
            ("", false),
        ] {
            let mut route = Route::new("r1".to_string());
            route.set_record(named(Source::User("u".to_string()), name));
            assert_eq!(route.may_be_closed(), is_closed, "{name}");

            // Also if it is only another name, or in another record.
            let mut other = record(Source::User("u".to_string()));
            other.names.others = vec!["Jac Mac".to_string(), name.to_string()];
            route.set_record(other);
            route.set_record(named(Source::Osm(OsmKind::Node, 1), "Jac Mac"));
            assert_eq!(route.may_be_closed(), is_closed, "{name}");
        }
        assert!(!Route::new("r1".to_string()).may_be_closed());
    }

    #[test]
    fn only_r_and_x_are_dangerous() {
        for (safety, expected) in [
            ("PG", false),
            ("PG13", false),
            ("R", true),
            ("X", true),
            ("r", false),
            ("", false),
        ] {
            assert_eq!(is_dangerous(safety), expected, "{safety:?}");
        }
    }

    #[test]
    fn a_list_has_the_first_safety_rating() {
        let mut route = Route::new("r1".to_string());
        for (id, safety) in [(1, None), (2, Some("R")), (3, Some("PG"))] {
            assert_eq!(route.safety(), None);
            let mut record = record(Source::Osm(OsmKind::Node, id));
            record.safety = safety.map(str::to_string);
            route.set_record(record);
            if safety.is_some() {
                break;
            }
        }
        assert_eq!(route.safety(), Some("R"));
        let mut last = record(Source::Osm(OsmKind::Node, 3));
        last.safety = Some("PG".to_string());
        route.set_record(last);
        assert_eq!(route.safety(), Some("R"));
    }

    #[test]
    fn a_list_has_the_styles_of_all_records() {
        let mut route = Route::new("r1".to_string());
        for (id, styles) in [(1, vec![Style::Trad]), (2, vec![Style::Sport, Style::Trad])] {
            let mut record = record(Source::Osm(OsmKind::Node, id));
            record.styles = styles.into_iter().collect();
            route.set_record(record);
        }
        assert_eq!(
            route.styles(),
            BTreeSet::from([&Style::Sport, &Style::Trad])
        );
    }

    #[test]
    fn longest_pitch_needs_every_length() {
        let mut route = record(Source::User("u".to_string()));
        assert_eq!(route.longest_pitch(), None);

        route.pitches = vec![pitch(1, "30"), pitch(2, "15")];
        assert_eq!(route.longest_pitch(), Some(30.0));
        for (count, longest) in [("2", Some(30.0)), ("5-6", Some(30.0)), ("3", None)] {
            route.pitch_count = Some(Count::read(count));
            assert_eq!(route.longest_pitch(), longest, "{count} pitches");
        }

        // Only a stated number says that no pitch is missing.
        route.pitches_may_be_missing = true;
        for (count, longest) in [("2", Some(30.0)), ("5-6", None), ("3", None)] {
            route.pitch_count = Some(Count::read(count));
            assert_eq!(route.longest_pitch(), longest, "{count} pitches");
        }
        route.pitch_count = None;
        assert_eq!(route.longest_pitch(), None);
        route.pitches_may_be_missing = false;

        route.pitch_count = None;
        route.pitches.push(pitch(3, "0"));
        assert_eq!(route.longest_pitch(), None);
    }

    #[test]
    fn a_count_has_only_digits() {
        assert_eq!(Count::read("12").value, CountValue::Number(12));
        for text in ["", "+5", "-1", "5-6", "yes", "99999999999"] {
            let count = Count::read(text);
            assert_eq!(count.value, CountValue::Unreadable, "{text:?}");
            assert_eq!(count.text, text);
        }
    }
}
