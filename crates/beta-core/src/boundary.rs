//! Everything exported to TypeScript.
//!
//! Compiled only for `wasm32-unknown-unknown`. Keep domain logic out of this
//! file, so that it can be tested without WASM.
//!
//! The classes live in Rust's memory, so TypeScript must call `free()` on each
//! object. Methods only borrow their object. If one took it by value, the
//! object could not be used afterwards.

use wasm_bindgen::prelude::*;

use crate::grade::{Grade, System};
use crate::length::{Covers, Length};
use crate::topo::{Marker, Point, TopoPath};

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

/// A length that could be read.
#[wasm_bindgen]
pub struct LengthReading {
    metres: f64,
    unit_stated: bool,
}

#[wasm_bindgen]
impl LengthReading {
    /// Returns `undefined` for an unreadable text.
    pub fn read(text: &str) -> Option<LengthReading> {
        let length = Length::read(text, Covers::NotStated);
        Some(LengthReading {
            metres: length.metres?,
            unit_stated: length.unit_stated,
        })
    }

    #[wasm_bindgen(getter)]
    pub fn metres(&self) -> f64 {
        self.metres
    }

    /// False if metres were assumed because the text has no unit.
    #[wasm_bindgen(getter, js_name=unitStated)]
    pub fn unit_stated(&self) -> bool {
        self.unit_stated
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
