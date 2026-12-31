//! What an import did.

use std::fmt;

use beta_core::area::AreaRecord;
use beta_core::grade::Grade;
use beta_core::length::Length;
use beta_core::osm_join::OsmId;
use beta_core::photo::PhotoError;
use beta_core::route::{Count, CountValue, RouteRecord};
use beta_core::source::Source;

use crate::copies::Saved;
use crate::openbeta::OtherTotal;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub region: String,
    pub data_time: String,
    pub file: Option<String>,

    pub read: usize,
    pub new: usize,
    /// Objects with another `version`.
    pub changed: usize,
    pub newly_gone: usize,
    /// Objects that are no longer missing.
    pub back: usize,
    /// Stored objects in the box before the import, without the missing ones.
    pub known: usize,
    /// More objects are gone than a real change explains.
    pub too_many_gone: bool,
    pub without_position: Vec<OsmId>,

    pub climbs: usize,
    pub areas: usize,
    pub joins: Joins,
    pub nearby_areas: Vec<NearbyAreas>,
    pub kept_apart: Vec<Named>,
    pub loose_tops: Vec<Named>,
    pub climbs_without_area: Vec<Named>,

    pub ids_kept: usize,
    pub ids_taken_over: usize,
    pub ids_new: usize,
    /// IDs whose main object is a part of another climb or area.
    pub ids_leading_elsewhere: Vec<String>,
    /// IDs whose object changed from a climb to an area, or back.
    pub ids_without_object: Vec<String>,
    pub newly_missing_climbs: Vec<MissingClimb>,

    /// Photos on which a climb has a readable line.
    pub photos: usize,

    pub unreadable: Unreadable,
    pub memory: Option<Memory>,
    /// `None` without data from OpenBeta.
    pub matching: Option<MatchReport>,
}

/// What an import from OpenBeta did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpenBetaReport {
    pub region: String,
    pub data_time: String,
    pub file: Option<String>,
    pub areas: Changes,
    pub climbs: Changes,
    /// More objects are gone than a real change explains.
    pub too_many_gone: bool,
    /// The region has fewer climbs than it says.
    pub too_few_climbs: bool,
    /// The text form of their source.
    pub without_position: Vec<String>,
    pub other_totals: Vec<OtherTotal>,
    pub unreadable: Unreadable,
    pub memory: Option<Memory>,
    /// `None` without data from OpenBeta.
    pub matching: Option<MatchReport>,
}

/// What an import from Wikimedia Commons did. All photos have the name that OSM uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhotoReport {
    pub region: String,
    pub data_time: String,
    pub file: Option<String>,
    pub read: usize,
    pub new: usize,
    /// Photos with another version than before.
    pub replaced: usize,
    /// Photos that are no longer missing.
    pub back: usize,
    /// Commons had them in an earlier import.
    pub gone: Vec<String>,
    /// Commons never had them.
    pub unknown: Vec<String>,
    /// Not asked for, because Commons forbids a character in the name.
    pub forbidden: Vec<String>,
    /// Stored, but the server does not send them.
    pub without_credit: Vec<(String, PhotoError)>,
    /// The new copies. `None` if the import looked for none.
    pub copies: Option<Saved>,
}

/// Climbs and areas are counted separately.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub read: usize,
    pub new: usize,
    /// Objects with other fields, another parent or another position.
    pub changed: usize,
    pub newly_gone: usize,
    /// Objects that are no longer missing.
    pub back: usize,
    /// Stored objects of the region before the import, without the missing ones.
    pub known: usize,
}

/// Which climbs and areas OSM and OpenBeta both have. Both imports report it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchReport {
    pub climbs: MatchCounts,
    pub areas: MatchCounts,
    /// Climbs and areas that fit, but not one to one.
    pub unclear: Vec<MatchLine>,
    /// OSM areas inside an OpenBeta crag.
    pub inside: Vec<MatchLine>,
    /// OSM areas with matched climbs in several OpenBeta crags.
    pub split_areas: Vec<(Named, Vec<String>)>,
    pub areas_without_link: Vec<Named>,
    /// The lines of the list of matches, sorted by the text form of the OSM source.
    pub matches: Vec<MatchLine>,
    /// The path of the list of matches.
    pub list: Option<String>,
    pub tree: TreeReport,
}

/// The area tree. A climb or an area is the text form of its source, and its name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeReport {
    pub areas: usize,
    pub climbs: usize,
    /// Listed directly below the region, because no source says where they are.
    pub areas_not_placed: usize,
    pub climbs_not_placed: usize,
    pub in_several_areas: Vec<(String, Option<String>)>,
    /// Links left out because of a loop: child and parent.
    pub loops: Vec<[(String, Option<String>); 2]>,
}

/// Counts the objects of the last answers, without the areas above the region.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchCounts {
    pub matched: usize,
    pub only_osm: usize,
    pub only_openbeta: usize,
    /// Compared with the links before this import.
    pub new: usize,
    pub lost: usize,
    /// The OpenBeta object is now a part of a different ID.
    pub moved: usize,
}

/// Prints itself as one line, with tabs between the columns.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchLine {
    pub osm: OsmId,
    pub openbeta: String,
    pub metres: Option<f64>,
    pub osm_name: String,
    pub openbeta_name: String,
    /// All grades, as the sources write them. Empty for areas.
    pub osm_grades: String,
    pub openbeta_grades: String,
}

/// The number of groups that each rule joined.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Joins {
    pub pitches: usize,
    pub points_on_lines: usize,
    pub tops: usize,
    pub areas_in_relations: usize,
    pub nearby_areas: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub object: OsmId,
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NearbyAreas {
    pub main: Named,
    pub part: OsmId,
    pub metres: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingClimb {
    pub id: String,
    pub main: Named,
    pub new_with_same_name: Vec<OsmId>,
}

/// Values that have a text, but that `beta-core` can't read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unreadable {
    pub grades: usize,
    pub lengths: usize,
    /// Of climbs and of anchors.
    pub bolts: usize,
    pub pitch_counts: usize,
    pub topo_lines: usize,
}

/// The memory of this program before and after building all records, in KB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub before: u64,
    pub after: u64,
    pub routes: usize,
    pub areas: usize,
}

impl Unreadable {
    pub fn count(records: &[RouteRecord]) -> Unreadable {
        let grades = |grades: &[Grade]| grades.iter().filter(|g| g.rows().is_none()).count();
        let length = |length: &Option<Length>| {
            usize::from(length.as_ref().is_some_and(|l| l.metres.is_none()))
        };
        let count = |count: Option<&Count>| {
            usize::from(count.is_some_and(|c| c.value == CountValue::Unreadable))
        };
        let mut sum = Unreadable::default();
        for record in records {
            sum.grades += grades(&record.grades);
            sum.lengths += length(&record.length);
            for pitch in &record.pitches {
                sum.grades += grades(&pitch.grades);
                sum.lengths += length(&pitch.length);
            }
            let anchor = record.anchor.as_ref();
            sum.bolts += count(record.bolts.as_ref());
            sum.bolts += count(anchor.and_then(|anchor| anchor.bolt_count.as_ref()));
            sum.pitch_counts += count(record.pitch_count.as_ref());
            let lines = record.topo_lines.iter();
            sum.topo_lines += lines.filter(|line| line.path.is_none()).count();
        }
        sum
    }
}

impl MatchReport {
    /// The text of the list of matches. The first line is the same every time, so
    /// that two lists can be compared.
    pub fn list_text(&self) -> String {
        let mut text = "Contains information from OpenStreetMap, © OpenStreetMap contributors, \
             ODbL 1.0, https://opendatacommons.org/licenses/odbl/1-0/, and from OpenBeta, \
             CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/\n"
            .to_string();
        for line in &self.matches {
            text.push_str(&format!("{line}\n"));
        }
        text
    }
}

impl Memory {
    /// `None` if the system does not tell, which only Linux does.
    pub fn now() -> Option<u64> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status
            .lines()
            .find_map(|line| line.strip_prefix("VmRSS:"))?;
        line.trim().strip_suffix("kB")?.trim().parse().ok()
    }

    pub fn new(
        before: Option<u64>,
        after: Option<u64>,
        routes: &[RouteRecord],
        areas: &[AreaRecord],
    ) -> Option<Memory> {
        Some(Memory {
            before: before?,
            after: after?,
            routes: routes.len(),
            areas: areas.len(),
        })
    }
}

/// Makes control characters visible. Anyone can edit the sources, and a terminal
/// would run them as commands.
pub fn escape(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let escaped = c.is_control().then(|| c.escape_default());
            let plain = (!c.is_control()).then_some(c);
            escaped.into_iter().flatten().chain(plain)
        })
        .collect()
}

struct Object(OsmId);

impl fmt::Display for Object {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Object((kind, id)) = self;
        Source::Osm(*kind, *id).fmt(f)
    }
}

impl fmt::Display for Named {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        Object(self.object).fmt(f)?;
        match &self.name {
            Some(name) => write!(f, " \"{}\"", escape(name)),
            None => write!(f, " (no name)"),
        }
    }
}

fn list<T: fmt::Display>(
    f: &mut fmt::Formatter,
    title: &str,
    items: impl ExactSizeIterator<Item = T>,
) -> fmt::Result {
    writeln!(f, "{title}: {}", items.len())?;
    for item in items {
        writeln!(f, "    {item}")?;
    }
    Ok(())
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "Region: {}", self.region)?;
        writeln!(f, "Data from: {}", escape(&self.data_time))?;
        if let Some(file) = &self.file {
            writeln!(f, "Answer: {file}")?;
        }

        writeln!(f, "\nObjects")?;
        writeln!(
            f,
            "  read {}, new {}, changed {}, back again {}",
            self.read, self.new, self.changed, self.back
        )?;
        writeln!(
            f,
            "  newly gone: {} of {} known{}",
            self.newly_gone,
            self.known,
            if self.too_many_gone { ", TOO MANY" } else { "" }
        )?;
        let without_position = self.without_position.iter().copied();
        list(
            f,
            "  skipped without a position",
            without_position.map(Object),
        )?;

        writeln!(f, "\nClimbs: {}, areas: {}", self.climbs, self.areas)?;
        let Joins {
            pitches,
            points_on_lines,
            tops,
            areas_in_relations,
            nearby_areas,
        } = self.joins;
        writeln!(f, "  climbs with pitches (rule 1): {pitches}")?;
        writeln!(f, "  climbs with a point (rule 2): {points_on_lines}")?;
        writeln!(f, "  climbs with a top (rule 3): {tops}")?;
        writeln!(f, "  areas in a relation (rule 6): {areas_in_relations}")?;
        writeln!(f, "  areas nearby (rule 7): {nearby_areas}")?;
        for join in &self.nearby_areas {
            let part = Object(join.part);
            writeln!(f, "    {} and {part}: {:.0} m", join.main, join.metres)?;
        }
        let title = "  points on the line of a climb, but kept apart (rule 5)";
        list(f, title, self.kept_apart.iter())?;
        list(f, "  tops on no line (rule 4)", self.loose_tops.iter())?;
        let climbs = self.climbs_without_area.iter();
        list(f, "  climbs without an area", climbs)?;

        writeln!(
            f,
            "\nIDs: kept {}, taken over {}, new {}",
            self.ids_kept, self.ids_taken_over, self.ids_new
        )?;
        let title = "  now lead to another climb or area";
        list(f, title, self.ids_leading_elsewhere.iter())?;
        let title = "  lost their object, because it changed between climb and area";
        list(f, title, self.ids_without_object.iter())?;
        let missing = &self.newly_missing_climbs;
        writeln!(f, "  newly missing climbs: {}", missing.len())?;
        for climb in missing {
            writeln!(f, "    {} (ID {})", climb.main, climb.id)?;
            for new in &climb.new_with_same_name {
                writeln!(f, "      new climb with the same name: {}", Object(*new))?;
            }
        }

        write_records(f, &self.unreadable, self.memory.as_ref())?;
        if let Some(matching) = &self.matching {
            matching.fmt(f)?;
        }
        if self.photos > 0 {
            writeln!(
                f,
                "\nPhotos with lines: {}. Update their credits with:\n  \
                 npm run import:commons -- {}",
                self.photos, self.region
            )?;
        }
        Ok(())
    }
}

impl fmt::Display for PhotoReport {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "Region: {}", self.region)?;
        writeln!(f, "Requested at: {}", self.data_time)?;
        if let Some(file) = &self.file {
            writeln!(f, "Answer: {file}")?;
        }
        writeln!(
            f,
            "\nPhotos\n  read {}, new {}, replaced by another version {}, back again {}",
            self.read, self.new, self.replaced, self.back
        )?;
        for (title, files) in [
            ("  gone from Commons", &self.gone),
            ("  unknown to Commons", &self.unknown),
            ("  with a name that Commons forbids", &self.forbidden),
        ] {
            list(f, title, files.iter().map(|file| escape(file)))?;
        }
        let without_credit = self.without_credit.iter().map(|(file, problem)| {
            let problem = match problem {
                PhotoError::MissingAuthor => "no author",
                PhotoError::MissingLicense => "no license",
            };
            format!("{}: {problem}", escape(file))
        });
        let title = "  without a complete credit, so the app does not show them";
        list(f, title, without_credit)?;
        let Some(Saved { copies, failed }) = &self.copies else {
            return Ok(());
        };
        let bytes: u64 = copies.iter().map(|copy| u64::from(copy.bytes)).sum();
        writeln!(f, "\nCopies\n  new {}, with {bytes} bytes", copies.len())?;
        let failed = failed
            .iter()
            .map(|(file, reason)| format!("{}: {}", escape(file), escape(reason)));
        let title = "  not loaded, so the next import tries again";
        list(f, title, failed)
    }
}

impl fmt::Display for OpenBetaReport {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "Region: {}", self.region)?;
        writeln!(f, "Requested at: {}", self.data_time)?;
        if let Some(file) = &self.file {
            writeln!(f, "Answer: {file}")?;
        }
        for (title, changes) in [("Areas", &self.areas), ("Climbs", &self.climbs)] {
            let Changes {
                read,
                new,
                changed,
                newly_gone,
                back,
                known,
            } = changes;
            writeln!(f, "\n{title}")?;
            writeln!(
                f,
                "  read {read}, new {new}, changed {changed}, back again {back}"
            )?;
            writeln!(f, "  newly gone: {newly_gone} of {known} known")?;
        }
        writeln!(f)?;
        if self.too_many_gone {
            writeln!(f, "TOO MANY areas and climbs are gone")?;
        }
        if self.too_few_climbs {
            writeln!(f, "TOO FEW climbs: the region says that it has more")?;
        }
        let without_position = self.without_position.iter().map(|source| escape(source));
        list(f, "Without a position", without_position)?;
        let other_totals = self.other_totals.iter().map(|total| {
            let OtherTotal {
                area,
                stated,
                counted,
            } = total;
            let area = escape(area);
            format!("openbeta/area/{area} says {stated}, and has {counted}")
        });
        list(f, "Areas with another number of climbs", other_totals)?;
        write_records(f, &self.unreadable, self.memory.as_ref())?;
        self.matching
            .iter()
            .try_for_each(|matching| matching.fmt(f))
    }
}

impl fmt::Display for MatchLine {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let metres = self.metres.map(|metres| format!("{metres:.0} m"));
        let columns = [
            Object(self.osm).to_string(),
            escape(&self.openbeta),
            metres.unwrap_or_default(),
            escape(&self.osm_name),
            escape(&self.openbeta_name),
            escape(&self.osm_grades),
            escape(&self.openbeta_grades),
        ];
        f.write_str(columns.join("\t").trim_end())
    }
}

impl fmt::Display for MatchReport {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "\nClimbs and areas in OSM and OpenBeta")?;
        if let Some(list) = &self.list {
            writeln!(f, "  list of matches: {list}")?;
        }
        for (title, counts) in [("climbs", &self.climbs), ("areas", &self.areas)] {
            let MatchCounts {
                matched,
                only_osm,
                only_openbeta,
                new,
                lost,
                moved,
            } = counts;
            writeln!(
                f,
                "  {title}: matched {matched}, only in OSM {only_osm}, \
                 only in OpenBeta {only_openbeta}"
            )?;
            writeln!(f, "    matches: new {new}, lost {lost}, moved {moved}")?;
        }
        list(f, "  fit, but not one to one", self.unclear.iter())?;
        let split_areas = self
            .split_areas
            .iter()
            .map(|(area, crags)| format!("{area}: {}", escape(&crags.join(", "))));
        let title = "  OSM areas with climbs in several OpenBeta crags";
        list(f, title, split_areas)?;
        list(f, "  OSM areas inside an OpenBeta crag", self.inside.iter())?;
        let title = "  OSM areas without a link";
        list(f, title, self.areas_without_link.iter())?;
        self.tree.fmt(f)
    }
}

impl fmt::Display for TreeReport {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let named = |(source, name): &(String, Option<String>)| match name {
            Some(name) => format!("{} \"{}\"", escape(source), escape(name)),
            None => format!("{} (no name)", escape(source)),
        };
        writeln!(f, "\nArea tree")?;
        for (title, count, not_placed) in [
            ("areas", self.areas, self.areas_not_placed),
            ("climbs", self.climbs, self.climbs_not_placed),
        ] {
            writeln!(
                f,
                "  {title}: {count}, of which {not_placed} are not placed"
            )?;
        }
        let several = self.in_several_areas.iter().map(named);
        list(f, "  in several areas", several)?;
        let loops = self.loops.iter();
        let loops = loops.map(|[child, parent]| format!("{} in {}", named(child), named(parent)));
        list(f, "  links left out because of a loop", loops)
    }
}

/// The part that the reports of both imports share.
fn write_records(
    f: &mut fmt::Formatter,
    unreadable: &Unreadable,
    memory: Option<&Memory>,
) -> fmt::Result {
    let Unreadable {
        grades,
        lengths,
        bolts,
        pitch_counts,
        topo_lines,
    } = unreadable;
    writeln!(
        f,
        "\nUnreadable: grades {grades}, lengths {lengths}, bolts {bolts}, \
         pitch counts {pitch_counts}, topo lines {topo_lines}"
    )?;
    if let Some(memory) = memory {
        writeln!(
            f,
            "Memory: {} KB before and {} KB after building {} climb records and {} area records",
            memory.before, memory.after, memory.routes, memory.areas
        )?;
    }
    Ok(())
}
