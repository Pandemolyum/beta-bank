//! Everything exported to TypeScript.
//!
//! Compiled only for `wasm32-unknown-unknown`. Keep domain logic out of this
//! file, so that it can be tested without WASM.
//!
//! The classes live in Rust's memory, so TypeScript must call `free()` on each
//! object. Methods only borrow their object. If one took it by value, the
//! object could not be used afterwards.

use wasm_bindgen::prelude::*;

use crate::grade::{Grade, ShownGrade, System};
use crate::length::{Covers, Length, Unit};
use crate::topo::{self, Marker, Point, TopoPath};

/// Runs when the module loads. Writes panic messages to the browser console.
#[wasm_bindgen(start)]
fn start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen(js_name=coreVersion)]
pub fn core_version() -> String {
    crate::version().to_string()
}

#[wasm_bindgen(js_name=buildCommit)]
pub fn build_commit() -> String {
    option_env!("BETA_COMMIT").unwrap_or("unknown").to_string()
}

/// A grade that could be read.
#[wasm_bindgen]
pub struct GradeReading(Grade);

#[wasm_bindgen]
impl GradeReading {
    /// `system` is `yds`, `hueco`, `french`, `font` or `uiaa`. Returns
    /// `undefined` for any other system and for an unreadable text.
    pub fn read(system: &str, text: &str) -> Option<GradeReading> {
        let grade = Grade::read(System::from_name(system), text);
        grade.rows().is_some().then_some(GradeReading(grade))
    }

    #[wasm_bindgen(getter)]
    pub fn uncertain(&self) -> bool {
        self.0.uncertain()
    }

    /// The lowest and the highest matching grade, or `undefined` if there is
    /// no conversion to this system.
    #[wasm_bindgen(js_name=convertTo)]
    pub fn convert_to(&self, system: &str) -> Option<Vec<String>> {
        let (low, high) = self.0.convert(&System::from_name(system))?;
        Some(vec![low, high])
    }
}

/// All grades of a system from easy to hard, for the choices of a filter. Empty for an
/// unknown system.
#[wasm_bindgen(js_name=gradeSteps)]
pub fn grade_steps(system: &str) -> Vec<String> {
    System::from_name(system).steps()
}

/// What to show for a grade: a converted grade, the recorded text with the name of
/// its system, or otherwise only the recorded text.
#[wasm_bindgen]
pub struct GradeDisplay(ShownGrade);

/// `routes` and `boulders` are the chosen systems, or `undefined` if nothing was
/// chosen. Never fails: a grade that can't be converted is named, or stays as recorded.
// `Option<&str>` can't cross the boundary.
#[wasm_bindgen(js_name=showGrade)]
pub fn show_grade(
    system: &str,
    text: &str,
    routes: Option<String>,
    boulders: Option<String>,
) -> GradeDisplay {
    let routes = routes.map(|name| System::from_name(&name));
    let boulders = boulders.map(|name| System::from_name(&name));
    let grade = Grade::read(System::from_name(system), text);
    GradeDisplay(grade.show_in(routes.as_ref(), boulders.as_ref()))
}

#[wasm_bindgen]
impl GradeDisplay {
    /// The system of a converted grade, otherwise `undefined`.
    #[wasm_bindgen(getter)]
    pub fn system(&self) -> Option<String> {
        match &self.0 {
            ShownGrade::Converted { system, .. } => Some(system.name().to_string()),
            _ => None,
        }
    }

    /// The lowest and the highest matching grade, otherwise `undefined`.
    #[wasm_bindgen(getter)]
    pub fn converted(&self) -> Option<Vec<String>> {
        match &self.0 {
            ShownGrade::Converted { low, high, .. } => Some(vec![low.clone(), high.clone()]),
            _ => None,
        }
    }

    #[wasm_bindgen(getter, js_name=isNamed)]
    pub fn is_named(&self) -> bool {
        self.0 == ShownGrade::Named
    }
}

/// A length that could be read.
#[wasm_bindgen]
pub struct LengthReading {
    length: Length,
    metres: f64,
}

#[wasm_bindgen]
impl LengthReading {
    /// Returns `undefined` for an unreadable text.
    pub fn read(text: &str) -> Option<LengthReading> {
        let length = Length::read(text, Covers::NotStated);
        let metres = length.metres?;
        Some(LengthReading { length, metres })
    }

    #[wasm_bindgen(getter)]
    pub fn metres(&self) -> f64 {
        self.metres
    }

    /// False if metres were assumed because the text has no unit.
    #[wasm_bindgen(getter, js_name=unitStated)]
    pub fn unit_stated(&self) -> bool {
        self.length.unit.is_some()
    }

    /// Rounded for display. `undefined` if the length stays as recorded, or if
    /// `unit` is not `m` or `ft`.
    #[wasm_bindgen(js_name=convertTo)]
    pub fn convert_to(&self, unit: &str) -> Option<f64> {
        self.length.convert(Unit::from_name(unit)?)
    }
}

/// A topo line that could be read. Points are counted from 0, and the methods
/// return `undefined` for a point that does not exist.
#[wasm_bindgen]
pub struct TopoLine(TopoPath);

#[wasm_bindgen]
impl TopoLine {
    /// Returns `undefined` for an unreadable text.
    pub fn parse(text: &str) -> Option<TopoLine> {
        TopoPath::parse(text).map(TopoLine)
    }

    #[wasm_bindgen(getter, js_name=pointCount)]
    pub fn point_count(&self) -> usize {
        self.0.points().len()
    }

    pub fn x(&self, index: usize) -> Option<f64> {
        Some(self.point(index)?.x.number())
    }

    pub fn y(&self, index: usize) -> Option<f64> {
        Some(self.point(index)?.y.number())
    }

    /// The marker as written, such as `B`. Empty for a point without a marker.
    pub fn marker(&self, index: usize) -> Option<String> {
        let marker = self.point(index)?.marker.as_ref();
        Some(marker.map_or("", Marker::as_str).to_string())
    }

    #[wasm_bindgen(js_name=dottedAfter)]
    pub fn dotted_after(&self, index: usize) -> Option<bool> {
        Some(self.point(index)?.dotted_after)
    }

    pub fn encode(&self) -> String {
        self.0.encode()
    }

    fn point(&self, index: usize) -> Option<&Point> {
        self.0.points().get(index)
    }
}

/// The distance from a position to a topo line, in pixels of an image with this size.
/// `points` has x and y of each point one after the other. These and the position are from
/// 0 to 1. `undefined` for an odd number of values, without a point, or if a number is not
/// finite.
#[wasm_bindgen(js_name=lineDistance)]
pub fn line_distance(points: &[f64], x: f64, y: f64, width: f64, height: f64) -> Option<f64> {
    let (pairs, rest) = points.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let points: Vec<(f64, f64)> = pairs.iter().map(|[x, y]| (*x, *y)).collect();
    topo::distance(&points, (x, y), (width, height))
}
