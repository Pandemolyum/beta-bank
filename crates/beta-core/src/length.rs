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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Metres,
    Feet,
}

impl Unit {
    /// `m` or `ft`.
    pub fn from_name(name: &str) -> Option<Unit> {
        match name {
            "m" => Some(Unit::Metres),
            "ft" => Some(Unit::Feet),
            _ => None,
        }
    }

    fn in_metres(self) -> f64 {
        match self {
            Unit::Metres => 1.0,
            Unit::Feet => METRES_PER_FOOT,
        }
    }
}

/// A length as a source wrote it, and what could be read from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Length {
    pub text: String,
    /// `None` if the text is unreadable. Never 0, negative or infinite.
    pub metres: Option<f64>,
    /// `None` if metres were assumed because the text has no unit, or if it is
    /// unreadable.
    pub unit: Option<Unit>,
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
            unit: value.and_then(|(_, unit)| unit),
            covers,
        }
    }

    /// Rounded for display: to whole feet, or to 0.1 m. `None` if the length stays
    /// as recorded: it is unreadable, already in this unit, or would become 0 or
    /// infinite. A length without a unit counts as metres.
    pub fn convert(&self, target: Unit) -> Option<f64> {
        let metres = self.metres?;
        if self.unit.unwrap_or(Unit::Metres) == target {
            return None;
        }
        let value = match target {
            Unit::Metres => (metres * 10.0).round() / 10.0,
            Unit::Feet => (metres / METRES_PER_FOOT).round(),
        };
        (value > 0.0 && value.is_finite()).then_some(value)
    }
}

/// The length in metres, and the unit if the text has one.
fn read_metres(text: &str) -> Option<(f64, Option<Unit>)> {
    let (number, rest) = split_number(text)?;
    let unit = match rest.trim_start_matches(' ') {
        "" => None,
        "m" => Some(Unit::Metres),
        "ft" | "'" => Some(Unit::Feet),
        _ => return None,
    };
    let metres = number.parse::<f64>().ok()? * unit.unwrap_or(Unit::Metres).in_metres();
    // Hundreds of digits can give infinity.
    (metres > 0.0 && metres.is_finite()).then_some((metres, unit))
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
        assert_eq!(length.convert(Unit::Feet), None);
    }

    #[test]
    fn a_length_that_would_be_infinite_is_not_converted() {
        let length = Length::read(&"9".repeat(308), Covers::NotStated);
        assert!(length.metres.is_some());
        assert_eq!(length.convert(Unit::Feet), None);
    }
}
