//! Feeds random texts to every parser. None may crash.

use beta_core::grade::{Grade, GradeRange, ShownGrade, System};
use beta_core::html::plain_text;
use beta_core::length::{Covers, Length, Unit};
use beta_core::search::{NameFit, NameKey, name_fit, words};
use beta_core::topo::{TopoPath, distance};

const TEXTS: usize = 100_000;
const MAX_PIECES: usize = 12;
const PIECES: [&str; 34] = [
    "5.", "5.10", "5.9", "V", "VB", "V-easy", "6", "7", "0", "1", "11", "a", "b", "c", "+", "-",
    "/", "?", " ", ".", ",", "|", ":", "0.40", "0.3,0.4", "0.1,0.2B", "A", "m", "ft", "'", "é",
    "🙂", "inf", "e3",
];

const HTML_PIECES: [&str; 24] = [
    "<",
    ">",
    "</a>",
    "<a href=\"x\">",
    "<br>",
    "<!--",
    "&",
    ";",
    "&amp;",
    "&nbsp;",
    "&#",
    "&#x",
    "39",
    "27;",
    "0;",
    "D800;",
    " ",
    "\n",
    "a",
    "é",
    "🙂",
    "\u{a0}",
    "+",
    "99999999999;",
];

const NAME_PIECES: [&str; 20] = [
    "Creep", "creap", "Show", "wall", "a", "b", "5.10", " ", "  ", "-", "'", "’", "&", "é",
    "e\u{301}", "ß", "İ", "北", "🙂", "?",
];

/// The SplitMix64 generator. The fixed start value makes a failure repeatable.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % limit as u64) as usize
    }

    fn text(&mut self) -> String {
        self.text_of(&PIECES)
    }

    fn text_of(&mut self, pieces: &[&str]) -> String {
        let count = self.below(MAX_PIECES + 1);
        (0..count)
            .map(|_| pieces[self.below(pieces.len())])
            .collect()
    }

    /// Mostly from 0 to 1, but also numbers that no photo has.
    fn number(&mut self) -> f64 {
        const ODD: [f64; 8] = [
            0.0,
            -0.0,
            -1.0,
            f64::MAX,
            f64::MIN_POSITIVE,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        match self.below(40) {
            index if index < ODD.len() => ODD[index],
            _ => self.below(1001) as f64 / 1000.0,
        }
    }
}

#[test]
fn no_parser_crashes() {
    let mut random = Random(20_261_214);
    let (mut grades, mut lengths, mut lines) = (0, 0, 0);
    let (mut shown_grades, mut shown_lengths) = (0, 0);
    for _ in 0..TEXTS {
        let text = random.text();

        for name in ["yds", "hueco", "french", "font", "uiaa", "saxon"] {
            let system = System::from_name(name);
            let grade = Grade::read(system.clone(), &text);
            if let Some((first, last)) = grade.rows() {
                assert!(first <= last, "{name} {text:?}: {first} to {last}");
                assert!(grade.convert(&system).is_some(), "{name} {text:?}");
                grades += 1;
            }
            for (routes, boulders) in [
                (System::Yds, System::Hueco),
                (System::French, System::Font),
                (System::Uiaa, System::Font),
            ] {
                let shown = grade.show_in(Some(&routes), Some(&boulders));
                if let ShownGrade::Converted { system, low, high } = shown {
                    let rows = |entry: &str| Grade::read(system.clone(), entry).rows().unwrap();
                    assert!(
                        rows(&low) <= rows(&high),
                        "{name} {text:?}: {low} to {high}"
                    );
                    shown_grades += 1;
                }
            }
        }

        let length = Length::read(&text, Covers::NotStated);
        for unit in [Unit::Metres, Unit::Feet] {
            if let Some(value) = length.convert(unit) {
                assert!(value > 0.0 && value.is_finite(), "{text:?}: {value}");
                shown_lengths += 1;
            }
        }
        if let Some(metres) = length.metres {
            assert!(metres > 0.0 && metres.is_finite(), "{text:?}: {metres}");
            lengths += 1;
        }

        if let Some(mut path) = TopoPath::parse(&text) {
            assert_eq!(path.encode(), text);
            for y in [0.5, 1.0] {
                assert!(path.move_point(0, 0.5, y));
                assert_eq!(TopoPath::parse(&path.encode()).as_ref(), Some(&path));
            }
            lines += 1;
        }
    }
    // Without readable texts, the checks above would test nothing.
    assert!(
        grades > 100 && lengths > 100 && lines > 100,
        "{grades} {lengths} {lines}"
    );
    assert!(
        shown_grades > 100 && shown_lengths > 100,
        "{shown_grades} {shown_lengths}"
    );
}

#[test]
fn plain_text_never_crashes() {
    let mut random = Random(20_261_226);
    let mut changed = 0;
    for _ in 0..TEXTS {
        let html = random.text_of(&HTML_PIECES);
        let text = plain_text(&html);
        assert_eq!(text.trim(), text, "{html:?}");
        assert!(!text.contains("  "), "{html:?}: {text:?}");
        assert!(!text.contains(char::is_control), "{html:?}: {text:?}");
        changed += usize::from(text != html);
    }
    assert!(changed > 100, "{changed}");
}

#[test]
fn the_search_never_crashes() {
    let mut random = Random(20_270_102);
    let (mut fits, mut similar, mut none) = (0, 0, 0);
    let (mut ranges, mut no_range) = (0, 0);
    for _ in 0..TEXTS / 4 {
        let typed = random.text_of(&NAME_PIECES);
        let name = random.text_of(&NAME_PIECES);
        for word in words(&typed) {
            assert_eq!(words(&word), [word.as_str()], "{typed:?}");
        }
        let (typed_key, name_key) = (NameKey::new(&typed), NameKey::new(&name));
        match name_fit(&typed_key, &name_key) {
            Some(NameFit::Similar) => similar += 1,
            Some(_) => fits += 1,
            None => none += 1,
        }
        let own = (!typed_key.is_empty()).then_some(NameFit::Whole);
        assert_eq!(name_fit(&typed_key, &typed_key), own, "{typed:?}");

        let (from, to) = (random.text(), random.text());
        for name in ["yds", "hueco", "french", "font", "uiaa", "saxon"] {
            let (from, to) = (Some(from.as_str()), Some(to.as_str()));
            for (from, to) in [(from, None), (None, to), (from, to)] {
                match GradeRange::new(System::from_name(name), from, to) {
                    Some(_) => ranges += 1,
                    None => no_range += 1,
                }
            }
        }
    }
    for count in [fits, similar, none, ranges, no_range] {
        assert!(count > 100, "{fits} {similar} {none} {ranges} {no_range}");
    }
}

#[test]
fn distance_never_crashes() {
    let mut random = Random(20_261_227);
    let (mut found, mut none) = (0, 0);
    for _ in 0..TEXTS {
        let count = random.below(6);
        let points: Vec<(f64, f64)> = (0..count)
            .map(|_| (random.number(), random.number()))
            .collect();
        let at = (random.number(), random.number());
        let size = (random.number() * 4000.0, random.number() * 4000.0);
        match distance(&points, at, size) {
            Some(distance) => {
                assert!(distance >= 0.0 && distance.is_finite(), "{points:?} {at:?}");
                found += 1;
            }
            None => none += 1,
        }
    }
    assert!(found > 100 && none > 100, "{found} {none}");
}
