//! Topo lines in the format of the OSM tag `wikimedia_commons:path`.
//!
//! ```text
//! line   = point { "|" point }
//! point  = x "," y [marker] [":"]
//! x, y   = ["-"] digits ["." digits]
//! marker = any text without "|", not ending in ":"
//! ```
//!
//! Format: <https://wiki.openstreetmap.org/wiki/Key:wikimedia_commons:path>

use crate::number::split_number;

/// A line drawn on a photo. Writing it back gives the text that was read,
/// except for points that were moved.
#[derive(Clone, Debug, PartialEq)]
pub struct TopoPath {
    points: Vec<Point>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub x: Coordinate,
    pub y: Coordinate,
    pub marker: Option<Marker>,
    /// The segment to the next point is dotted.
    pub dotted_after: bool,
}

/// A position from 0 to 1, relative to the size of the photo. Imported values
/// can be slightly outside this range.
///
/// Keeps its text, because `0.40` would otherwise be written back as `0.4`.
#[derive(Clone, Debug, PartialEq)]
pub struct Coordinate {
    text: String,
    number: f64,
}

/// What is at a point. The letters come from OsmAPP:
/// <https://github.com/zbycz/osmapp/blob/24ec893f9fffca1270f2eb390cb2bb65b76c7953/src/components/FeaturePanel/Climbing/utils/boltCodes.ts>
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Marker {
    Bolt,
    Anchor,
    Piton,
    Sling,
    Unfinished,
    /// Kept as written, so that it is not lost when the line is written back.
    Other(String),
}

impl TopoPath {
    /// Returns `None` if any point is unreadable.
    pub fn parse(text: &str) -> Option<TopoPath> {
        let points = text.split('|').map(Point::parse).collect::<Option<_>>()?;
        Some(TopoPath { points })
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Moves one point and keeps its marker and dotted segment. The position is
    /// limited to 0 to 1 and rounded to 3 decimals.
    ///
    /// Returns false, and changes nothing, if the point does not exist or a
    /// number is not finite.
    pub fn move_point(&mut self, index: usize, x: f64, y: f64) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let Some(point) = self.points.get_mut(index) else {
            return false;
        };
        point.x = Coordinate::rounded(x);
        point.y = Coordinate::rounded(y);
        // An unknown marker can start with a dot. Without decimals in front of
        // it, `1` and `.5` would be read back as 1.5.
        let marker = point.marker.as_ref().map_or("", Marker::as_str);
        if marker.starts_with('.') && !point.y.text.contains('.') {
            point.y.text.push_str(".0");
        }
        true
    }

    /// Does not check OSM's limit of 255 characters for a value.
    pub fn encode(&self) -> String {
        let points: Vec<String> = self.points.iter().map(Point::encode).collect();
        points.join("|")
    }
}

impl Point {
    fn parse(text: &str) -> Option<Point> {
        let (x, after_x) = Coordinate::split(text)?;
        let (y, after_y) = Coordinate::split(after_x.strip_prefix(',')?)?;
        let (marker, dotted_after) = match after_y.strip_suffix(':') {
            Some(marker) => (marker, true),
            None => (after_y, false),
        };
        if marker.ends_with(':') {
            return None;
        }
        Some(Point {
            x,
            y,
            marker: Marker::parse(marker),
            dotted_after,
        })
    }

    fn encode(&self) -> String {
        let marker = self.marker.as_ref().map_or("", Marker::as_str);
        let dotted = if self.dotted_after { ":" } else { "" };
        format!("{},{}{marker}{dotted}", self.x.text, self.y.text)
    }
}

impl Coordinate {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn number(&self) -> f64 {
        self.number
    }

    /// The coordinate at the start of `text`, and the rest.
    fn split(text: &str) -> Option<(Coordinate, &str)> {
        let (text, rest) = split_number(text)?;
        let number: f64 = text.parse().ok()?;
        // Hundreds of digits can give infinity.
        number.is_finite().then(|| {
            let text = text.to_string();
            (Coordinate { text, number }, rest)
        })
    }

    fn rounded(number: f64) -> Coordinate {
        // Adding 0 turns -0 into 0, which would be written as "-0".
        let number = (number.clamp(0.0, 1.0) * 1000.0).round() / 1000.0 + 0.0;
        Coordinate {
            text: number.to_string(),
            number,
        }
    }
}

impl Marker {
    /// Returns `None` for an empty text.
    fn parse(text: &str) -> Option<Marker> {
        Some(match text {
            "" => return None,
            "B" => Marker::Bolt,
            "A" => Marker::Anchor,
            "P" => Marker::Piton,
            "S" => Marker::Sling,
            "U" => Marker::Unfinished,
            other => Marker::Other(other.to_string()),
        })
    }

    /// The marker as it is written in the line.
    pub fn as_str(&self) -> &str {
        match self {
            Marker::Bolt => "B",
            Marker::Anchor => "A",
            Marker::Piton => "P",
            Marker::Sling => "S",
            Marker::Unfinished => "U",
            Marker::Other(text) => text,
        }
    }
}

/// The distance from a position to a line, in pixels of an image with this size.
/// `points` and the position are from 0 to 1. `None` without a point, or if a number
/// is not finite.
pub fn distance(points: &[(f64, f64)], at: (f64, f64), size: (f64, f64)) -> Option<f64> {
    let scaled = |(x, y): (f64, f64)| (x * size.0, y * size.1);
    let at = scaled(at);
    let mut points = points.iter().copied().map(scaled);
    let mut from = points.next()?;
    let mut nearest = to_segment(at, from, from);
    for to in points {
        let next = to_segment(at, from, to);
        // Not `min`, which would ignore a distance that is not a number.
        if !next.is_finite() {
            return None;
        }
        nearest = nearest.min(next);
        from = to;
    }
    nearest.is_finite().then_some(nearest)
}

/// The distance from a point to the part of a line between two others.
fn to_segment(at: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length_squared = dx * dx + dy * dy;
    let along = if length_squared == 0.0 {
        0.0
    } else {
        let along = (at.0 - from.0) * dx + (at.1 - from.1) * dy;
        (along / length_squared).clamp(0.0, 1.0)
    };
    let (x, y) = (at.0 - (from.0 + along * dx), at.1 - (from.1 + along * dy));
    // Not `hypot`, whose last digits can differ between the native build and WASM.
    (x * x + y * y).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distance_needs_a_point_and_finite_numbers() {
        let (at, size) = ((0.5, 0.5), (100.0, 100.0));
        assert_eq!(distance(&[], at, size), None);
        assert_eq!(distance(&[(0.5, 0.2)], at, size), Some(30.0));
        // The same point twice.
        assert_eq!(distance(&[(0.5, 0.2); 2], at, size), Some(30.0));
        for wrong in [f64::NAN, f64::INFINITY] {
            assert_eq!(distance(&[(0.5, wrong)], at, size), None);
            let points = [(0.5, 0.2), (wrong, 0.2), (0.5, 0.5)];
            assert_eq!(distance(&points, at, size), None);
            assert_eq!(distance(&[(0.5, 0.2)], (wrong, 0.5), size), None);
            assert_eq!(distance(&[(0.5, 0.2)], at, (100.0, wrong)), None);
        }
    }

    #[test]
    fn known_markers_are_written_back() {
        let text = "0,0B|0,0A|0,0P|0,0S|0,0U|0,0b";
        let path = TopoPath::parse(text).unwrap();
        let markers: Vec<_> = path.points().iter().map(|p| p.marker.clone()).collect();
        assert_eq!(
            markers,
            [
                Some(Marker::Bolt),
                Some(Marker::Anchor),
                Some(Marker::Piton),
                Some(Marker::Sling),
                Some(Marker::Unfinished),
                Some(Marker::Other("b".to_string())),
            ]
        );
        assert_eq!(path.encode(), text);
    }

    #[test]
    fn a_marker_cannot_end_in_a_colon() {
        assert_eq!(TopoPath::parse("0.1,0.2::"), None);
    }

    #[test]
    fn a_number_that_is_too_large_is_unreadable() {
        let text = format!("0.1,{}", "9".repeat(400));
        assert_eq!(TopoPath::parse(&text), None);
    }

    #[test]
    fn moving_keeps_the_marker_and_the_dotted_segment() {
        let mut path = TopoPath::parse("0.40,0.2B:|0.3,0.4").unwrap();
        assert!(path.move_point(0, -0.0, 0.99996));
        assert_eq!(path.encode(), "0,1B:|0.3,0.4");
        let first = path.points().first().unwrap();
        assert_eq!((first.x.text(), first.x.number()), ("0", 0.0));
    }

    #[test]
    fn moving_keeps_a_marker_that_starts_with_a_dot() {
        let mut path = TopoPath::parse("0.1,0.2.5").unwrap();
        assert!(path.move_point(0, 0.1, 1.0));
        assert_eq!(path.encode(), "0.1,1.0.5");
        assert_eq!(TopoPath::parse(&path.encode()), Some(path));
    }

    #[test]
    fn an_invalid_move_changes_nothing() {
        let mut path = TopoPath::parse("0.40,0.2").unwrap();
        assert!(!path.move_point(1, 0.5, 0.5));
        assert!(!path.move_point(0, f64::NAN, 0.5));
        assert!(!path.move_point(0, 0.5, f64::INFINITY));
        assert_eq!(path.encode(), "0.40,0.2");
    }
}
