//! Reading climbing grades and converting them between systems.
//!
//! Uses the tables from OpenBeta's sandbag library, see
//! `data/sandbag/README.md`. Reading a grade means finding its rows in a table.
//! Later rows are harder, so rows can be compared and converted.

use std::sync::OnceLock;

/// First and last row of a grade, both included.
type Rows = (usize, usize);

/// A column of a table, from the easiest to the hardest row.
type Column = [&'static str];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum System {
    Yds,
    /// The V scale.
    Hueco,
    French,
    Font,
    Uiaa,
    /// Kept as text only, such as British or Saxon grades.
    Other(String),
}

/// A grade as a source wrote it, and the rows that it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grade {
    system: System,
    text: String,
    rows: Option<Rows>,
    uncertain: bool,
}

/// What to show for a grade, if someone prefers other systems.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShownGrade {
    /// No system was chosen, or the grade is already in a chosen one.
    AsRecorded,
    /// The lowest and the highest matching grade in the chosen system.
    Converted {
        system: System,
        low: String,
        high: String,
    },
    /// The text of the source, with the name of its system.
    Named,
}

impl System {
    /// Any unknown name gives `Other`.
    pub fn from_name(name: &str) -> System {
        match name {
            "yds" => System::Yds,
            "hueco" => System::Hueco,
            "french" => System::French,
            "font" => System::Font,
            "uiaa" => System::Uiaa,
            other => System::Other(other.to_string()),
        }
    }

    /// The opposite of `from_name`.
    pub fn name(&self) -> &str {
        match self {
            System::Yds => "yds",
            System::Hueco => "hueco",
            System::French => "french",
            System::Font => "font",
            System::Uiaa => "uiaa",
            System::Other(name) => name,
        }
    }

    fn column(&self) -> Option<&'static Column> {
        let tables = tables();
        match self {
            System::Yds => Some(&tables.yds),
            System::Hueco => Some(&tables.hueco),
            System::French => Some(&tables.french),
            System::Font => Some(&tables.font),
            System::Uiaa => Some(&tables.uiaa),
            System::Other(_) => None,
        }
    }

    /// All grades from easy to hard, each once. Font in upper case, as [`Grade::convert`]
    /// gives them. Empty for `Other`.
    pub fn steps(&self) -> Vec<String> {
        let mut entries: Vec<&str> = self.column().unwrap_or_default().to_vec();
        // All rows of an entry are next to each other.
        entries.dedup();
        entries.into_iter().map(|entry| self.write(entry)).collect()
    }

    /// An entry of the column, as it is shown.
    fn write(&self, entry: &str) -> String {
        match self {
            // The table has these in lower case.
            System::Font => entry.to_ascii_uppercase(),
            _ => entry.to_string(),
        }
    }

    fn is_boulder(&self) -> bool {
        matches!(self, System::Hueco | System::Font)
    }

    /// Route grades and boulder grades are in different tables.
    fn shares_table(&self, other: &System) -> bool {
        self.is_boulder() == other.is_boulder()
    }
}

impl Grade {
    /// Never fails. A grade that can't be read keeps its text and has no rows.
    pub fn read(system: System, text: &str) -> Grade {
        let trimmed = text.trim_matches(' ');
        let (grade, uncertain) = match trimmed.strip_suffix('?') {
            Some(rest) => (rest.trim_end_matches(' '), true),
            None => (trimmed, false),
        };
        let rows = system.column().and_then(|column| {
            read_one(&system, column, grade).or_else(|| read_two(&system, column, grade))
        });
        Grade {
            system,
            text: text.to_string(),
            rows,
            uncertain,
        }
    }

    pub fn system(&self) -> &System {
        &self.system
    }

    /// The text as the source wrote it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The source put a question mark after the grade.
    pub fn uncertain(&self) -> bool {
        self.uncertain
    }

    /// The first and last row in the table, or `None` if unreadable.
    pub fn rows(&self) -> Option<(usize, usize)> {
        self.rows
    }

    /// The two grades share at least one row. `None` if they can't be compared: one is
    /// unreadable, or only one is for boulders.
    pub fn overlaps(&self, other: &Grade) -> Option<bool> {
        if !self.system.shares_table(&other.system) {
            return None;
        }
        Some(share_a_row(self.rows?, other.rows?))
    }

    /// The lowest and highest matching grade in another system.
    ///
    /// Returns `None` if this grade is unreadable, or if only one of the two
    /// systems is for boulders.
    pub fn convert(&self, target: &System) -> Option<(String, String)> {
        if !self.system.shares_table(target) {
            return None;
        }
        let (first, last) = self.rows?;
        let column = target.column()?;
        let entry = |row: usize| Some(target.write(column.get(row)?));
        Some((entry(first)?, entry(last)?))
    }

    /// What to show if someone prefers these systems for routes and for boulders.
    /// `None` means that nothing was chosen. The system of the grade decides which
    /// choice counts, and not the type of the climb.
    pub fn show_in(&self, routes: Option<&System>, boulders: Option<&System>) -> ShownGrade {
        let chosen = [routes, boulders];
        if chosen == [None, None] || chosen.contains(&Some(&self.system)) {
            return ShownGrade::AsRecorded;
        }
        let target = if self.system.is_boulder() {
            boulders
        } else {
            routes
        };
        target
            .and_then(|system| {
                let (low, high) = self.convert(system)?;
                let system = system.clone();
                Some(ShownGrade::Converted { system, low, high })
            })
            .unwrap_or(ShownGrade::Named)
    }
}

/// The rows from the easiest to the hardest grade of a filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GradeRange {
    system: System,
    rows: Rows,
}

impl GradeRange {
    /// An end can be open, but not both. `None` if a grade or the system can't be read, or
    /// if the hardest grade is below the easiest.
    pub fn new(system: System, from: Option<&str>, to: Option<&str>) -> Option<GradeRange> {
        if from.is_none() && to.is_none() {
            return None;
        }
        let last_row = system.column()?.len().checked_sub(1)?;
        let first = match from {
            Some(text) => Grade::read(system.clone(), text).rows?.0,
            None => 0,
        };
        let last = match to {
            Some(text) => Grade::read(system.clone(), text).rows?.1,
            None => last_row,
        };
        let rows = (first, last);
        (first <= last).then_some(GradeRange { system, rows })
    }

    pub fn is_for_boulders(&self) -> bool {
        self.system.is_boulder()
    }

    /// The grade is in the same table and shares at least one row.
    pub(crate) fn has(&self, grade: &Grade) -> bool {
        self.system.shares_table(&grade.system)
            && grade.rows.is_some_and(|rows| share_a_row(self.rows, rows))
    }
}

/// Of the same table.
fn share_a_row(one: Rows, other: Rows) -> bool {
    one.0 <= other.1 && other.0 <= one.1
}

/// Reads a single grade, such as `5.10a`, `5.10`, `5.9+` or `V-easy`.
fn read_one(system: &System, column: &Column, text: &str) -> Option<Rows> {
    if *system == System::Yds && !text.starts_with("5.") {
        return None;
    }
    if *system == System::Hueco && text.eq_ignore_ascii_case("V-easy") {
        return join(find(column, "VB-")?, find(column, "VB+")?);
    }
    find(column, text)
        .or_else(|| {
            let (rest, half) = split_half(text)?;
            let (first, last) = find(column, rest)?;
            let rows: Vec<Rows> = (first..=last).map(|row| (row, row)).collect();
            half.of(&rows)
        })
        .or_else(|| {
            let (number, half) = match split_half(text) {
                Some((number, half)) => (number, half),
                None => (text, Half::Both),
            };
            half.of(&letter_grades(system, column, number))
        })
}

/// Reads two grades, such as `V2-3`, `6+/7-` or `5.10d/11a`.
fn read_two(system: &System, column: &Column, text: &str) -> Option<Rows> {
    text.match_indices(['/', '-'])
        .find_map(|(index, separator)| {
            let first_text = text.get(..index)?.trim_end_matches(' ');
            let second_text = text
                .get(index..)?
                .strip_prefix(separator)?
                .trim_start_matches(' ');
            // Otherwise this is the minus sign of a grade, such as `6-/6`.
            if separator == "-"
                && !second_text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, 'V' | 'v'))
            {
                return None;
            }
            let first = read_one(system, column, first_text)?;
            // The second grade can leave out the start that it shares with the
            // first: `5.10b/c` is tried as `c`, `5c`, `5.c` and `5.10c`. A start
            // never ends inside a number, so that `V10/9` is not read as V10 to
            // V19. The whole first text is never put in front, so that `V2/1`
            // is not read as V2 to V21.
            let is_digit = |c: char| c.is_ascii_digit();
            first_text
                .char_indices()
                .filter_map(|(end, _)| first_text.split_at_checked(end))
                .filter(|(start, rest)| !(start.ends_with(is_digit) && rest.starts_with(is_digit)))
                .find_map(|(start, _)| {
                    let second = read_one(system, column, &format!("{start}{second_text}"))?;
                    join(first, second)
                })
        })
}

/// From the start of the first grade to the end of the second. `None` if the
/// second is easier.
fn join(first: Rows, second: Rows) -> Option<Rows> {
    (first.0 <= second.0 && first.1 <= second.1).then_some((first.0, second.1))
}

/// The first to last row with this entry.
fn find(column: &Column, text: &str) -> Option<Rows> {
    let matches = |entry: &&str| entry.eq_ignore_ascii_case(text);
    let first = column.iter().position(matches)?;
    let last = column.iter().rposition(matches)?;
    Some((first, last))
}

/// The rows of each different entry that is this number and a letter, such as
/// `6a`, `6a+` and so on for `6`. Empty if the text is not only a number, or
/// if the system has no letters.
fn letter_grades(system: &System, column: &Column, number: &str) -> Vec<Rows> {
    let digits = match system {
        System::Yds => number.strip_prefix("5."),
        System::French | System::Font => Some(number),
        _ => None,
    };
    if !digits.is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())) {
        return Vec::new();
    }
    let mut entries: Vec<&str> = column
        .iter()
        .copied()
        .filter(|entry| {
            entry
                .strip_prefix(number)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
        })
        .collect();
    entries.dedup();
    entries
        .iter()
        .filter_map(|entry| find(column, entry))
        .collect()
}

#[derive(Clone, Copy)]
enum Half {
    Both,
    Lower,
    Upper,
}

impl Half {
    /// From the first to the last row of this half. Both halves include the
    /// middle entry of an odd number.
    fn of(self, entries: &[Rows]) -> Option<Rows> {
        let half = entries.len().div_ceil(2);
        let part = match self {
            Half::Both => entries,
            Half::Lower => entries.get(..half)?,
            Half::Upper => entries.get(entries.len() - half..)?,
        };
        Some((part.first()?.0, part.last()?.1))
    }
}

/// Splits `+` or `-` off the end.
fn split_half(text: &str) -> Option<(&str, Half)> {
    if let Some(rest) = text.strip_suffix('+') {
        return Some((rest, Half::Upper));
    }
    text.strip_suffix('-').map(|rest| (rest, Half::Lower))
}

struct Tables {
    yds: Vec<&'static str>,
    french: Vec<&'static str>,
    uiaa: Vec<&'static str>,
    hueco: Vec<&'static str>,
    font: Vec<&'static str>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let routes = include_str!("../data/sandbag/routes.csv");
        let boulder = include_str!("../data/sandbag/boulder.csv");
        let mut yds = read_column(routes, "yds");
        for entry in &mut yds {
            // One row has `5` where `5.0` is expected.
            if *entry == "5" {
                *entry = "5.0";
            }
        }
        Tables {
            yds,
            french: read_column(routes, "french"),
            uiaa: read_column(routes, "uiaa"),
            hueco: read_column(boulder, "v"),
            font: read_column(boulder, "font"),
        }
    })
}

/// A missing column or cell gives empty texts, which a test looks for.
fn read_column(csv: &'static str, name: &str) -> Vec<&'static str> {
    let mut lines = csv.lines();
    let index = lines
        .next()
        .and_then(|header| header.split(',').position(|cell| cell == name));
    lines
        .map(|line| {
            index
                .and_then(|index| line.split(',').nth(index))
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEMS: [System; 5] = [
        System::Yds,
        System::Hueco,
        System::French,
        System::Font,
        System::Uiaa,
    ];

    #[test]
    fn every_column_is_complete() {
        for system in SYSTEMS {
            let column = system.column().unwrap();
            assert_eq!(column.len(), 108, "{system:?}");
            assert!(column.iter().all(|entry| !entry.is_empty()), "{system:?}");
        }
    }

    #[test]
    fn every_table_entry_reads_as_its_own_rows() {
        for system in SYSTEMS {
            for (row, entry) in system.column().unwrap().iter().enumerate() {
                let (first, last) = Grade::read(system.clone(), entry).rows().unwrap();
                assert!(first <= row && row <= last, "{system:?} {entry}");
                // All rows of an entry are next to each other.
                let rows = &system.column().unwrap()[first..=last];
                assert!(
                    rows.iter().all(|other| other == entry),
                    "{system:?} {entry}"
                );
            }
        }
    }

    #[test]
    fn both_halves_include_the_middle_row() {
        assert_eq!(Grade::read(System::Yds, "5.9").rows(), Some((52, 56)));
        assert_eq!(Grade::read(System::Yds, "5.9-").rows(), Some((52, 54)));
        assert_eq!(Grade::read(System::Yds, "5.9+").rows(), Some((54, 56)));
    }

    #[test]
    fn grades_overlap_if_they_share_a_row() {
        use System::{French, Hueco, Yds};
        for (one, other, expected) in [
            ((Yds, "5.9"), (Yds, "5.9+"), Some(true)),
            ((Yds, "5.9"), (Yds, "5.9"), Some(true)),
            ((Yds, "5.10c"), (Yds, "5.11"), Some(false)),
            ((Yds, "5.10c"), (Yds, "5.10"), Some(true)),
            ((Yds, "5.12a"), (French, "7a+"), Some(true)),
            ((Yds, "5.12a"), (French, "6a"), Some(false)),
            ((Hueco, "V3"), (System::Font, "6A"), Some(true)),
            ((Hueco, "V1"), (Yds, "5.9"), None),
            ((Yds, "3rd"), (Yds, "5.2"), None),
            (
                (System::from_name("saxon"), "VI"),
                (System::Uiaa, "6"),
                None,
            ),
        ] {
            let read = |(system, text): &(System, &str)| Grade::read(system.clone(), text);
            let (a, b) = (read(&one), read(&other));
            assert_eq!(a.overlaps(&b), expected, "{one:?} {other:?}");
            assert_eq!(b.overlaps(&a), expected, "{other:?} {one:?}");
        }
    }

    #[test]
    fn shows_a_grade_in_the_chosen_systems() {
        use System::{Font, French, Hueco, Uiaa, Yds};
        let converted = |system: System, low: &str, high: &str| ShownGrade::Converted {
            system,
            low: low.to_string(),
            high: high.to_string(),
        };
        let saxon = System::from_name("saxon");
        let british = System::from_name("uk_tech");
        for (system, text, routes, boulders, expected) in [
            (
                Yds,
                "5.9",
                Some(French),
                None,
                converted(French, "5b", "5c"),
            ),
            (
                Yds,
                "5.9?",
                Some(French),
                None,
                converted(French, "5b", "5c"),
            ),
            (
                Yds,
                "5.12a",
                Some(French),
                None,
                converted(French, "7a+", "7a+"),
            ),
            (
                Hueco,
                "V3",
                Some(French),
                Some(Font),
                converted(Font, "5C+", "6A+"),
            ),
            (Uiaa, "5", Some(Yds), None, converted(Yds, "5.8", "5.8")),
            // Already in the chosen system, so the text does not change.
            (Yds, "5.9+", Some(Yds), None, ShownGrade::AsRecorded),
            (Yds, "3rd", Some(Yds), None, ShownGrade::AsRecorded),
            (
                French,
                "7a+",
                Some(French),
                Some(Font),
                ShownGrade::AsRecorded,
            ),
            // Nothing was chosen.
            (Yds, "5.9", None, None, ShownGrade::AsRecorded),
            (Hueco, "V3", None, None, ShownGrade::AsRecorded),
            (Yds, "3rd", None, None, ShownGrade::AsRecorded),
            (saxon.clone(), "VI", None, None, ShownGrade::AsRecorded),
            // Only the other kind was chosen.
            (Yds, "5.9", None, Some(Font), ShownGrade::Named),
            (Hueco, "V3", Some(French), None, ShownGrade::Named),
            (saxon.clone(), "VI", None, Some(Font), ShownGrade::Named),
            // Can't be converted.
            (Yds, "3rd", Some(French), None, ShownGrade::Named),
            (saxon, "VI", Some(French), None, ShownGrade::Named),
            (british, "6a", Some(French), None, ShownGrade::Named),
        ] {
            let shown =
                Grade::read(system.clone(), text).show_in(routes.as_ref(), boulders.as_ref());
            assert_eq!(shown, expected, "{system:?} {text} {routes:?} {boulders:?}");
        }
    }

    #[test]
    fn the_steps_go_from_easy_to_hard() {
        for system in SYSTEMS {
            let steps = system.steps();
            let mut rows = Vec::new();
            for step in &steps {
                let read = Grade::read(system.clone(), step);
                rows.push(read.rows().unwrap());
                assert_eq!(read.convert(&system).unwrap().0, *step, "{system:?}");
            }
            // Each once, and together they cover the whole table.
            assert_eq!(rows[0].0, 0, "{system:?}");
            assert_eq!(rows[rows.len() - 1].1, 107, "{system:?}");
            for pair in rows.windows(2) {
                assert_eq!(pair[0].1 + 1, pair[1].0, "{system:?} {steps:?}");
            }
        }
        assert!(System::Font.steps().contains(&"6A+".to_string()));
        assert!(System::from_name("saxon").steps().is_empty());
    }

    #[test]
    fn a_range_goes_from_the_easiest_to_the_hardest_row() {
        use System::{Font, Hueco, Yds};
        let rows = |system: System, from, to| Some(GradeRange::new(system, from, to)?.rows);
        assert_eq!(rows(Yds, Some("5.10a"), Some("5.11a")), Some((57, 68)));
        assert_eq!(rows(Yds, Some("5.9"), None), Some((52, 107)));
        assert_eq!(rows(Yds, None, Some("5.9")), Some((0, 56)));
        let font = Grade::read(Font, "6A").rows();
        assert!(font.is_some());
        assert_eq!(rows(Font, Some("6A"), Some("6A")), font);
        let is_for_boulders = |system| {
            let range = GradeRange::new(system, None, Some("6a"));
            range.unwrap().is_for_boulders()
        };
        assert!(is_for_boulders(Font) && !is_for_boulders(System::French));
        assert_eq!(rows(Yds, None, None), None);
        assert_eq!(rows(Yds, Some("5.11a"), Some("5.10a")), None);
        assert_eq!(rows(Yds, Some("5.99"), None), None);
        assert_eq!(rows(Yds, Some("5.9"), Some("V3")), None);
        assert_eq!(rows(Hueco, Some(""), None), None);
        assert_eq!(rows(System::from_name("saxon"), Some("VI"), None), None);
    }

    #[test]
    fn the_name_of_a_system_reads_as_the_same_system() {
        for system in SYSTEMS {
            assert_eq!(System::from_name(system.name()), system);
        }
        assert_eq!(System::from_name("saxon").name(), "saxon");
    }

    #[test]
    fn keeps_the_text_of_an_unreadable_grade() {
        let grade = Grade::read(System::French, " progetto/WIP? ");
        assert_eq!(grade.text(), " progetto/WIP? ");
        assert_eq!(grade.system(), &System::French);
        assert!(grade.uncertain());
        assert_eq!(grade.rows(), None);
    }

    #[test]
    fn other_systems_have_no_rows_and_no_conversion() {
        let saxon = Grade::read(System::from_name("saxon"), "VI");
        assert_eq!(saxon.system(), &System::Other("saxon".to_string()));
        assert_eq!(saxon.rows(), None);
        assert_eq!(saxon.convert(&System::Uiaa), None);
        let yds = Grade::read(System::Yds, "5.9");
        assert_eq!(yds.convert(&System::Other("saxon".to_string())), None);
    }
}
