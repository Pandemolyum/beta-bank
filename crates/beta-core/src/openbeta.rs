//! Turns one OpenBeta climb or area into a record.

use std::collections::BTreeMap;

use crate::area::{AreaKind, AreaRecord};
use crate::grade::{Grade, System};
use crate::length::{Covers, Length};
use crate::route::{Count, Names, ParentLink, Place, PlaceKind, RouteRecord, Style};
use crate::source::{OpenBetaKind, Source, SourceInfo};

/// Of every object, as an SPDX ID.
pub const LICENSE: &str = "CC0-1.0";

/// OpenBeta writes this as the order along the wall if nobody has set it. In Red
/// River Gorge, it is the only order that repeats inside a crag.
const ORDER_NOT_SET: u32 = 999_999;

#[derive(Clone, Debug, PartialEq)]
pub struct OpenBetaObject {
    pub uuid: String,
    /// The UUID of the area that contains the object.
    pub parent: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// Names from the API. Names inside an object are joined with a dot, such
    /// as `grades.yds`. Fields that are `null` are left out.
    pub fields: BTreeMap<String, String>,
}

pub fn read_climb(object: &OpenBetaObject, synced_at: &str) -> RouteRecord {
    RouteRecord {
        names: names(object, "name"),
        grades: grades(object),
        styles: [
            ("type.trad", Style::Trad),
            ("type.sport", Style::Sport),
            ("type.bouldering", Style::Boulder),
            ("type.deepwatersolo", Style::DeepWater),
            ("type.alpine", Style::Alpine),
            ("type.snow", Style::Snow),
            ("type.ice", Style::Ice),
            ("type.mixed", Style::Mixed),
            ("type.aid", Style::Aid),
            ("type.tr", Style::TopRope),
        ]
        .into_iter()
        .filter(|(key, _)| object.is_true(key))
        .map(|(_, style)| style)
        .collect(),
        length: object
            .recorded("length")
            .map(|text| Length::read(text, Covers::NotStated)),
        bolts: object.recorded("boltsCount").map(Count::read),
        first_ascent: object
            .recorded("fa")
            .filter(|text| !text.eq_ignore_ascii_case("unknown"))
            .map(str::to_string),
        safety: object.recorded("safety").map(str::to_string),
        description: object.recorded("content.description").map(str::to_string),
        // OpenBeta gives a climb the position of its area.
        place: place(object, PlaceKind::ItsArea),
        parents: parent(object)
            .map(|area| ParentLink {
                area,
                // -1 also means that the order is unknown, and does not parse.
                order: object
                    .recorded("metadata.leftRightIndex")
                    .and_then(|text| text.parse().ok())
                    .filter(|order| *order != ORDER_NOT_SET),
            })
            .into_iter()
            .collect(),
        ..RouteRecord::new(info(object, OpenBetaKind::Climb, synced_at))
    }
}

pub fn read_area(object: &OpenBetaObject, synced_at: &str) -> AreaRecord {
    let kind = if object.is_true("metadata.isBoulder") {
        AreaKind::Boulder
    } else if object.is_true("metadata.leaf") {
        AreaKind::Crag
    } else {
        AreaKind::Area
    };
    AreaRecord {
        names: names(object, "areaName"),
        place: place(object, PlaceKind::Centre),
        description: object.recorded("content.description").map(str::to_string),
        parents: parent(object).into_iter().collect(),
        ..AreaRecord::new(info(object, OpenBetaKind::Area, synced_at), kind)
    }
}

impl OpenBetaObject {
    /// The name of a climb or of an area, as its record has it.
    pub fn name(&self) -> Option<&str> {
        self.recorded("name").or_else(|| self.recorded("areaName"))
    }

    /// The text of a field, or `None` if it means that nothing is recorded.
    fn recorded(&self, key: &str) -> Option<&str> {
        let text = self.fields.get(key)?.as_str();
        let is_missing =
            text.trim().is_empty() || text == "-1" || text.eq_ignore_ascii_case("UNSPECIFIED");
        (!is_missing).then_some(text)
    }

    fn is_true(&self, key: &str) -> bool {
        self.fields.get(key).is_some_and(|value| value == "true")
    }
}

fn info(object: &OpenBetaObject, kind: OpenBetaKind, synced_at: &str) -> SourceInfo {
    SourceInfo {
        source: Source::OpenBeta(kind, object.uuid.clone()),
        version: None,
        license: LICENSE.to_string(),
        synced_at: synced_at.to_string(),
        original: object.fields.clone(),
    }
}

fn names(object: &OpenBetaObject, key: &str) -> Names {
    Names {
        main: object.recorded(key).map(str::to_string),
        ..Names::default()
    }
}

fn place(object: &OpenBetaObject, what: PlaceKind) -> Option<Place> {
    Some(Place {
        latitude: object.latitude?,
        longitude: object.longitude?,
        what,
    })
}

fn parent(object: &OpenBetaObject) -> Option<Source> {
    let uuid = object.parent.clone()?;
    Some(Source::OpenBeta(OpenBetaKind::Area, uuid))
}

fn grades(object: &OpenBetaObject) -> Vec<Grade> {
    let read = |key: &str, system: System| Some(Grade::read(system, object.recorded(key)?));

    // The YDS field often contains a V grade.
    let is_v_grade = |text: &str| text.starts_with(['V', 'v']);
    let system = match object.recorded("grades.yds") {
        Some(text) if is_v_grade(text) => System::Hueco,
        _ => System::Yds,
    };
    let mut grades: Vec<Grade> = read("grades.yds", system).into_iter().collect();
    if let Some(grade) = read("grades.vscale", System::Hueco) {
        let is_same = |other: &Grade| {
            *other.system() == System::Hueco && other.text().eq_ignore_ascii_case(grade.text())
        };
        if !grades.iter().any(is_same) {
            grades.push(grade);
        }
    }
    if grades.is_empty() {
        // Otherwise these are calculated from the YDS or V grade, and would
        // look like a second opinion.
        grades = [
            ("grades.french", System::French),
            ("grades.font", System::Font),
            ("grades.uiaa", System::Uiaa),
        ]
        .into_iter()
        .filter_map(|(key, system)| read(key, system))
        .collect();
    }
    grades
}
