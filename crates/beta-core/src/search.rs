//! The rules of the search: which names, grades and types fit.
//!
//! The index is in `beta-pack`. The design is in `docs/designs/phase-2d-search-and-filters.md`.

use crate::grade::{Grade, GradeRange};
use crate::route::Style;

/// From this length on, a typed word may have a typo.
const TYPO_LETTERS: usize = 4;
/// A grade that covers more rows says too little for a filter. This is the span of
/// `5.10/11`, two neighbours that sources write as one grade.
const CLEAR_ROWS: usize = 18;

/// The words of a name or of a typed text, without case, accents and punctuation.
///
/// Not [`comparable_name`](crate::osm_join::comparable_name), which decides if two records
/// are the same climb and keeps accents.
pub fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        match c {
            '\'' | '’' | '‘' | '`' | '´' => {}
            // An accent that is a character of its own.
            '\u{300}'..='\u{36f}' => {}
            '&' => {
                end_word(&mut word, &mut words);
                words.push("and".to_string());
            }
            _ if c.is_alphanumeric() => c.to_lowercase().for_each(|c| push_plain(c, &mut word)),
            _ => end_word(&mut word, &mut words),
        }
    }
    end_word(&mut word, &mut words);
    words
}

fn end_word(word: &mut String, words: &mut Vec<String>) {
    if !word.is_empty() {
        words.push(std::mem::take(word));
    }
}

/// Adds a lower-case letter without its accent. Covers the letters from `U+00C0` to
/// `U+017F`. All others stay as they are.
fn push_plain(c: char, word: &mut String) {
    word.push_str(match c {
        // The lower case of `İ` is an `i` and this.
        '\u{300}'..='\u{36f}' => "",
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĳ' => "ij",
        'ĵ' => "j",
        'ķ' | 'ĸ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' | 'ŉ' | 'ŋ' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ſ' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' => "t",
        'þ' => "th",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return word.push(c),
    });
}

/// A name, or a typed text, ready to be compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameKey {
    words: Vec<String>,
    /// All words without spaces.
    joined: String,
}

impl NameKey {
    pub fn new(name: &str) -> NameKey {
        let words = words(name);
        let joined = words.concat();
        NameKey { words, joined }
    }

    /// Has no letter and no digit, such as "???".
    pub fn is_empty(&self) -> bool {
        self.joined.is_empty()
    }
}

/// How well a name fits. The best one is the smallest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameFit {
    /// The whole name is the same, without spaces.
    Whole,
    /// The name starts with the text, without spaces.
    Start,
    /// Each typed word starts a word of the name, in any order.
    Words,
    /// The same, but longer typed words may have one typo.
    Similar,
}

/// `None` if it does not fit, or if one of the two is empty.
pub fn name_fit(typed: &NameKey, name: &NameKey) -> Option<NameFit> {
    if typed.is_empty() || name.is_empty() {
        return None;
    }
    if name.joined == typed.joined {
        return Some(NameFit::Whole);
    }
    if name.joined.starts_with(&typed.joined) {
        return Some(NameFit::Start);
    }
    let mut fit = NameFit::Words;
    for word in &typed.words {
        if name.words.iter().any(|other| other.starts_with(word)) {
            continue;
        }
        let may_have_typo = word.chars().count() >= TYPO_LETTERS;
        if !may_have_typo || !name.words.iter().any(|o| starts_with_typo(o, word)) {
            return None;
        }
        fit = NameFit::Similar;
    }
    Some(fit)
}

/// The word starts with the typed one, except for at most one typo: a letter too many, one
/// too few, a wrong one, or two neighbours that are swapped.
///
/// This is an optimal string alignment distance of 0 or 1 between the typed word and any
/// start of the other one. One typo is always at the first letter that differs, or has the
/// same result as one there.
fn starts_with_typo(word: &str, typed: &str) -> bool {
    let (mut word, mut typed) = (word.chars(), typed.chars());
    loop {
        let (word_from, typed_from) = (word.as_str(), typed.as_str());
        let (in_word, in_typed) = (word.next(), typed.next());
        if in_typed.is_none() {
            return true;
        }
        if in_word == in_typed {
            continue;
        }
        let (word_after, typed_after) = (word.as_str(), typed.as_str());
        let too_many = word_from.starts_with(typed_after);
        let too_few = word_after.starts_with(typed_from);
        let wrong = word_after.starts_with(typed_after);
        return too_many
            || too_few
            || wrong
            || (in_word.is_some()
                && typed.next() == in_word
                && word.next() == in_typed
                && word.as_str().starts_with(typed.as_str()));
    }
}

/// If something fits a filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    No,
    /// What is known does not rule it out, but says too little.
    Unclear,
    Yes,
}

/// `ranges` has one for routes, one for boulders, or both. Empty means no filter: `Yes`.
///
/// Every clear grade counts, and not only the one that lists show.
pub fn grade_fit(grades: &[Grade], ranges: &[GradeRange]) -> Fit {
    if ranges.is_empty() {
        return Fit::Yes;
    }
    let mut fit = Fit::Unclear;
    for grade in grades {
        let is_clear = |(first, last): (usize, usize)| last - first < CLEAR_ROWS;
        if !grade.rows().is_some_and(is_clear) {
            continue;
        }
        if ranges.iter().any(|range| range.has(grade)) {
            return Fit::Yes;
        }
        fit = Fit::No;
    }
    fit
}

/// An empty `wanted` means no filter: `Yes`.
pub fn style_fit(styles: &[Style], wanted: &[Style]) -> Fit {
    if wanted.is_empty() || styles.iter().any(|style| wanted.contains(style)) {
        Fit::Yes
    } else if styles.is_empty() {
        Fit::Unclear
    } else {
        Fit::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grade::System;

    fn fit(typed: &str, name: &str) -> Option<NameFit> {
        name_fit(&NameKey::new(typed), &NameKey::new(name))
    }

    #[test]
    fn words_have_no_case_accents_and_punctuation() {
        for (text, expected) in [
            ("Emma’s New Shoes", "emmas new shoes"),
            ("Emma's New Shoes", "emmas new shoes"),
            ("Ralph & Bob's", "ralph and bobs"),
            ("Ralph&Bob", "ralph and bob"),
            ("Vidal-Bost Memorial Arête", "vidal bost memorial arete"),
            (
                "Vidal-Bost Memorial Are\u{302}te",
                "vidal bost memorial arete",
            ),
            ("Holé Molé", "hole mole"),
            ("Straße STRAẞE", "strasse strasse"),
            ("5 × 3 ÷ 2", "5 3 2"),
            ("İstanbul Ĳssel Þor Œuvre", "istanbul ijssel thor oeuvre"),
            ("Стена 北壁", "стена 北壁"),
            (" 7a+ (left)", "7a left"),
            ("???", ""),
            ("", ""),
        ] {
            assert_eq!(words(text).join(" "), expected, "{text}");
        }
    }

    #[test]
    fn every_latin_letter_of_europe_loses_its_accent() {
        for c in '\u{c0}'..='\u{17f}' {
            let words = words(&c.to_string());
            if matches!(c, '×' | '÷') {
                assert!(words.is_empty(), "{c}");
                continue;
            }
            let [word] = words.as_slice() else {
                panic!("{c}: {words:?}");
            };
            assert!(word.bytes().all(|b| b.is_ascii_lowercase()), "{c}: {word}");
        }
    }

    #[test]
    fn the_best_fit_counts() {
        for (typed, name, expected) in [
            ("long wall", "Long Wall", NameFit::Whole),
            ("jacmac", "Jac Mac", NameFit::Whole),
            ("jac mac", "Jacmac", NameFit::Whole),
            ("long wall", "Long Wall Chimney", NameFit::Start),
            ("longw", "Long Wall", NameFit::Start),
            (
                "long wall",
                "The Gentrification of Long Wall",
                NameFit::Words,
            ),
            ("wall, long", "Long Wall", NameFit::Words),
            // Two typed words may fit the same word.
            ("wall wa", "Long Wall", NameFit::Words),
            ("long wall", "All Logged Out", NameFit::Similar),
            ("gentrificaton", "Gentrification", NameFit::Similar),
            ("gentrifcat", "Gentrification", NameFit::Similar),
        ] {
            assert_eq!(fit(typed, name), Some(expected), "{typed}: {name}");
        }
    }

    #[test]
    fn one_typo_is_allowed_in_longer_words() {
        for typed in ["creap", "crep", "creeep", "cerep", "xreep", "reep"] {
            assert_eq!(fit(typed, "Creep"), Some(NameFit::Similar), "{typed}");
        }
        for (typed, name) in [
            ("craap", "Creep"),
            ("wll", "Wall"),
            ("bix", "Box"),
            ("creep shwo now", "Creep Show"),
            ("", "Creep"),
            ("???", "Creep"),
            ("creep", ""),
            ("creep", "???"),
        ] {
            assert_eq!(fit(typed, name), None, "{typed}: {name}");
        }
        // Letters count, and not bytes: these are 3 letters with 6 bytes, and 4 with 8.
        assert_eq!(fit("сте", "Стд"), None);
        assert_eq!(fit("стен", "Стан"), Some(NameFit::Similar));
    }

    /// The optimal string alignment distance, as in its definition.
    fn distance(a: &[u8], b: &[u8]) -> usize {
        let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
        for i in 0..=a.len() {
            for j in 0..=b.len() {
                d[i][j] = if i == 0 || j == 0 {
                    i + j
                } else {
                    let wrong = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                    let mut best = wrong.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
                    if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                        best = best.min(d[i - 2][j - 2] + 1);
                    }
                    best
                };
            }
        }
        d[a.len()][b.len()]
    }

    #[test]
    fn a_typo_is_a_distance_of_one() {
        // Every text of up to 5 letters from `a` and `b`, and some with a third letter.
        let mut texts = vec![String::new()];
        let mut start = 0;
        for length in 1..=5 {
            let end = texts.len();
            for index in start..end {
                for letter in if length < 4 { "abc" } else { "ab" }.chars() {
                    texts.push(format!("{}{letter}", texts[index]));
                }
            }
            start = end;
        }
        let mut similar = 0;
        for typed in &texts {
            for word in &texts {
                let starts = (0..=word.len()).map(|end| &word.as_bytes()[..end]);
                let smallest = starts.map(|start| distance(typed.as_bytes(), start)).min();
                let expected = smallest.is_some_and(|distance| distance <= 1);
                assert_eq!(starts_with_typo(word, typed), expected, "{typed}: {word}");
                similar += usize::from(expected);
            }
        }
        assert!(similar > 100 && similar < texts.len() * texts.len());
    }

    fn range(system: System, from: &str, to: &str) -> GradeRange {
        GradeRange::new(system, Some(from), Some(to)).unwrap()
    }

    #[test]
    fn every_clear_grade_counts() {
        use System::{French, Hueco, Yds};
        let tens = || range(Yds, "5.10a", "5.10d");
        let both = || vec![tens(), range(Hueco, "V2", "V4")];
        for (grades, ranges, expected) in [
            (
                vec![(Yds, "5.10")],
                vec![range(Yds, "5.10c", "5.11a")],
                Fit::Yes,
            ),
            (vec![(Yds, "5.9"), (Yds, "5.10a")], vec![tens()], Fit::Yes),
            (vec![(French, "6a")], vec![tens()], Fit::Yes),
            (vec![(Yds, "5.12a")], vec![tens()], Fit::No),
            (vec![], vec![tens()], Fit::Unclear),
            (vec![(Yds, "3rd")], vec![tens()], Fit::Unclear),
            (vec![(Yds, "5.7-5.12")], vec![tens()], Fit::Unclear),
            (vec![(Yds, "5.6"), (Yds, "5.7-5.12")], vec![tens()], Fit::No),
            (vec![(Hueco, "V3")], vec![tens()], Fit::No),
            (vec![(Hueco, "V3")], both(), Fit::Yes),
            (vec![(Yds, "5.10b")], both(), Fit::Yes),
            (vec![(Hueco, "V9")], both(), Fit::No),
            (
                vec![(French, "5/6")],
                vec![range(French, "5a", "5c")],
                Fit::Unclear,
            ),
            // Two neighbours as one grade cover exactly 18 rows.
            (
                vec![(Yds, "5.10/11")],
                vec![range(Yds, "5.11a", "5.11a")],
                Fit::Yes,
            ),
            (vec![], vec![], Fit::Yes),
            (vec![(Yds, "3rd")], vec![], Fit::Yes),
        ] {
            let read = |(system, text): &(System, &str)| Grade::read(system.clone(), text);
            let read: Vec<Grade> = grades.iter().map(read).collect();
            assert_eq!(grade_fit(&read, &ranges), expected, "{grades:?} {ranges:?}");
        }
    }

    #[test]
    fn a_climb_needs_one_of_the_styles() {
        use Style::{Boulder, Sport, Trad};
        for (styles, wanted, expected) in [
            (vec![Sport, Trad], vec![Trad], Fit::Yes),
            (vec![Sport], vec![Trad, Sport], Fit::Yes),
            (vec![], vec![Trad], Fit::Unclear),
            (vec![Boulder], vec![Trad], Fit::No),
            (vec![Style::Other("x".to_string())], vec![Trad], Fit::No),
            (vec![], vec![], Fit::Yes),
            (vec![Boulder], vec![], Fit::Yes),
        ] {
            assert_eq!(style_fit(&styles, &wanted), expected, "{styles:?}");
        }
    }
}
