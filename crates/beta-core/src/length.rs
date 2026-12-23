//! Reading route lengths.

use crate::number::split_number;

const METRES_PER_FOOT: f64 = 0.3048;

/// Which part of a route a length describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Covers {
    WholeRoute,
    /// The length may be one pitch or the whole route. A climber who trusts it
    /// could bring a rope that is too short.
    NotStated,
}

/// A length as a source wrote it, and what could be read from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Length {
    pub text: String,
    /// `None` if the text is unreadable. Never 0, negative or infinite.
    pub metres: Option<f64>,
    /// False if metres were assumed because the text has no unit.
    pub unit_stated: bool,
    pub covers: Covers,
}

impl Length {
    /// Reads `digits ["." digits] {" "} ["m" | "ft" | "'"]`. The caller gives
    /// `covers`, because the text does not contain it.
    pub fn read(text: &str, covers: Covers) -> Length {
        let value = read_metres(text.trim_matches(' '));
        Length {
            text: text.to_string(),
            metres: value.map(|(metres, _)| metres),
            unit_stated: value.is_some_and(|(_, unit_stated)| unit_stated),
            covers,
        }
    }
}

/// The length in metres, and whether the text has a unit.
fn read_metres(text: &str) -> Option<(f64, bool)> {
    let (number, rest) = split_number(text)?;
    let (metres_per_unit, unit_stated) = match rest.trim_start_matches(' ') {
        "" => (1.0, false),
        "m" => (1.0, true),
        "ft" | "'" => (METRES_PER_FOOT, true),
        _ => return None,
    };
    let metres = number.parse::<f64>().ok()? * metres_per_unit;
    // Hundreds of digits can give infinity.
    (metres > 0.0 && metres.is_finite()).then_some((metres, unit_stated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_text_and_what_it_covers() {
        let length = Length::read(" 20 m ", Covers::WholeRoute);
        assert_eq!(length.text, " 20 m ");
        assert_eq!(length.metres, Some(20.0));
        assert_eq!(length.covers, Covers::WholeRoute);
    }

    #[test]
    fn a_number_that_is_too_large_is_unreadable() {
        let length = Length::read(&"9".repeat(400), Covers::NotStated);
        assert_eq!(length.metres, None);
    }
}
