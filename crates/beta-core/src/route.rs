//! A route, and what each source says about it.

use std::collections::{BTreeMap, BTreeSet};

use crate::grade::Grade;
use crate::length::Length;
use crate::source::{self, Record, Source, SourceInfo};
use crate::topo::TopoPath;

/// Our own ID, and the records that describe the route.
///
/// If sources disagree, all their values are returned. No method picks a
/// winner.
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

    /// Grades of the whole route. Those of single pitches are in the records.
    pub fn grades(&self) -> Vec<(&Source, &Grade)> {
        self.values(|r| &r.grades)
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
    use crate::length::Covers;
    use crate::source::OsmKind;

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
