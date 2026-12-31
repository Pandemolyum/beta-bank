//! Turns one OSM object into a record.
//!
//! Tags: <https://wiki.openstreetmap.org/wiki/Climbing>

use std::collections::{BTreeMap, BTreeSet};

use crate::area::{AreaKind, AreaRecord};
use crate::grade::{Grade, System};
use crate::length::{Covers, Length};
use crate::photo::file_name;
use crate::route::{
    Anchor, AnchorKind, Count, CountValue, Hazard, Names, ParentLink, Pitch, Place, PlaceKind,
    RouteRecord, Style, TopoLine, pitch_lengths,
};
use crate::source::{OsmKind, Source, SourceInfo};
use crate::topo::TopoPath;

/// Of every object, as an SPDX ID.
pub const LICENSE: &str = "ODbL-1.0";

type Tags = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq)]
pub struct OsmObject {
    pub kind: OsmKind,
    pub id: u64,
    pub version: u32,
    /// For a way or a relation, the centre.
    pub latitude: f64,
    pub longitude: f64,
    pub tags: Tags,
    /// The areas that contain the object.
    pub parents: Vec<Source>,
    /// For a relation, its members in their order.
    pub members: Vec<OsmObject>,
    /// For a relation, if it has a line that is not in `members` because we did not
    /// get it. The line can be a pitch, but also something else, such as a path.
    pub has_unread_lines: bool,
}

#[derive(Clone, Debug, PartialEq)]
// Not `expect`: the lint applies only to 64-bit targets, not to WASM.
#[allow(
    clippy::large_enum_variant,
    reason = "the caller unpacks it at once and never stores a list of these"
)]
pub enum OsmRecord {
    Route(RouteRecord),
    Area(AreaRecord),
}

/// Returns `None` if the object is not a route or an area.
///
/// The caller must not read a way on its own if it is a pitch of a relation.
pub fn read(object: &OsmObject, synced_at: &str) -> Option<OsmRecord> {
    let kind = match object.tags.get("climbing")?.as_str() {
        "route" | "route_bottom" => return Some(OsmRecord::Route(read_route(object, synced_at))),
        "route_top" => return Some(OsmRecord::Route(read_top(object, synced_at))),
        "area" => AreaKind::Area,
        "crag" => AreaKind::Crag,
        "boulder" => AreaKind::Boulder,
        _ => return None,
    };
    Some(OsmRecord::Area(AreaRecord {
        names: names(&object.tags),
        place: Some(place(object, PlaceKind::Centre)),
        description: object.tags.get("description").cloned(),
        hazards: hazards(&object.tags),
        parents: object.parents.clone(),
        ..AreaRecord::new(info(object, synced_at), kind)
    }))
}

fn read_route(object: &OsmObject, synced_at: &str) -> RouteRecord {
    let tags = &object.tags;
    let pitch_count = tags.get("climbing:pitches").map(|text| pitch_count(text));
    let pitches = pitches(object, synced_at);
    RouteRecord {
        names: names(tags),
        grades: grades(tags),
        styles: styles(tags),
        length: route_length(
            tags,
            pitch_count.as_ref(),
            &pitches,
            object.has_unread_lines,
        ),
        bolts: tags.get("climbing:bolts").map(|text| bolts(text)),
        pitch_count,
        pitches,
        pitches_may_be_missing: object.has_unread_lines,
        anchor: anchor(tags, false),
        first_ascent: tags.get("author").cloned(),
        description: tags.get("description").cloned(),
        place: Some(place(object, PlaceKind::Start)),
        hazards: hazards(tags),
        parents: object
            .parents
            .iter()
            .map(|area| ParentLink {
                area: area.clone(),
                order: None,
            })
            .collect(),
        topo_lines: topo_lines(tags),
        ..RouteRecord::new(info(object, synced_at))
    }
}

/// The top of a route is a separate point. The caller links it to the route.
fn read_top(object: &OsmObject, synced_at: &str) -> RouteRecord {
    RouteRecord {
        anchor: anchor(&object.tags, true),
        place: Some(place(object, PlaceKind::Top)),
        hazards: hazards(&object.tags),
        ..RouteRecord::new(info(object, synced_at))
    }
}

fn info(object: &OsmObject, synced_at: &str) -> SourceInfo {
    SourceInfo {
        source: Source::Osm(object.kind, object.id),
        version: Some(object.version.to_string()),
        license: LICENSE.to_string(),
        synced_at: synced_at.to_string(),
        original: object.tags.clone(),
    }
}

/// `node_kind` is what the position means if the object is a node.
fn place(object: &OsmObject, node_kind: PlaceKind) -> Place {
    Place {
        latitude: object.latitude,
        longitude: object.longitude,
        what: match object.kind {
            OsmKind::Node => node_kind,
            OsmKind::Way | OsmKind::Relation => PlaceKind::Centre,
        },
    }
}

fn names(tags: &Tags) -> Names {
    let is_other = |key: &str| match key {
        "alt_name" | "old_name" | "official_name" | "loc_name" | "short_name" => true,
        // A further part means something else, such as `name:etymology:wikidata`.
        _ => key
            .strip_prefix("name:")
            .is_some_and(|rest| !rest.contains(':')),
    };
    Names {
        main: tags.get("name").cloned(),
        others: tags
            .iter()
            .filter(|(key, _)| is_other(key))
            .map(|(_, name)| name.clone())
            .collect(),
        has_no_name: is_yes(tags, "noname"),
    }
}

fn grades(tags: &Tags) -> Vec<Grade> {
    tags.iter()
        .filter_map(|(key, text)| {
            let system = match key.strip_prefix("climbing:grade:")? {
                "yds_class" => System::Yds,
                "fb" | "fontainebleau" => System::Font,
                // Such as `uiaa:min`, which is not the grade of the route.
                name if name.contains(':') => return None,
                name => System::from_name(name),
            };
            Some(Grade::read(system, text))
        })
        .collect()
}

fn styles(tags: &Tags) -> BTreeSet<Style> {
    [
        ("climbing:sport", Style::Sport),
        ("climbing:trad", Style::Trad),
        ("climbing:boulder", Style::Boulder),
        ("climbing:toprope", Style::TopRope),
        ("climbing:ice", Style::Ice),
        ("climbing:mixed", Style::Mixed),
        ("climbing:aid", Style::Aid),
        ("climbing:deepwater", Style::DeepWater),
    ]
    .into_iter()
    .filter(|(key, _)| tags.get(*key).is_some_and(|value| value != "no"))
    .map(|(_, style)| style)
    .collect()
}

/// The length covers the whole route only if the tags or the pitches say so.
/// The OSM wiki says that a route without `climbing:pitches` has one pitch.
/// This is ignored on purpose, because a wrong "whole route" is dangerous.
fn route_length(
    tags: &Tags,
    pitch_count: Option<&Count>,
    pitches: &[Pitch],
    may_be_missing: bool,
) -> Option<Length> {
    let mut length = Length::read(tags.get("climbing:length")?, Covers::NotStated);
    let whole_route = if pitches.is_empty() {
        pitch_count.is_some_and(|count| count.value == CountValue::Number(1))
    } else {
        let lengths = pitch_lengths(pitches, pitch_count, may_be_missing);
        let sum = lengths.map(|lengths| lengths.iter().sum::<f64>());
        matches!((length.metres, sum), (Some(route), Some(sum)) if (route - sum).abs() < 1.0)
    };
    if whole_route {
        length.covers = Covers::WholeRoute;
    }
    Some(length)
}

fn bolts(text: &str) -> Count {
    let value = match text {
        "no" => CountValue::Number(0),
        "yes" => CountValue::SomeNumber,
        _ => return Count::read(text),
    };
    Count {
        text: text.to_string(),
        value,
    }
}

fn pitch_count(text: &str) -> Count {
    let mut count = Count::read(text);
    if count.value == CountValue::Number(0) {
        count.value = CountValue::Unreadable;
    }
    count
}

/// OSM does not promise that members are in climbing order, so the number of a
/// pitch is no proof of the order.
fn pitches(object: &OsmObject, synced_at: &str) -> Vec<Pitch> {
    let is_pitch = |member: &&OsmObject| {
        member.kind == OsmKind::Way
            && member
                .tags
                .get("climbing")
                .is_some_and(|value| value == "route")
    };
    object
        .members
        .iter()
        .filter(is_pitch)
        .zip(1..)
        .map(|(member, number)| Pitch {
            info: Some(info(member, synced_at)),
            number,
            grades: grades(&member.tags),
            length: member
                .tags
                .get("climbing:length")
                .map(|text| Length::read(text, Covers::NotStated)),
            hazards: hazards(&member.tags),
        })
        .collect()
}

fn anchor(tags: &Tags, is_top: bool) -> Option<Anchor> {
    const MISSING: &str = "climbing:hazard:missing_anchor";
    const UNSTABLE: &str = "climbing:hazard:unstable_anchor";
    const KEYS: [&str; 8] = [
        "climbing:anchor",
        "climbing:anchor:bolts",
        "climbing:bolt",
        "climbing:lower_off",
        "climbing:chains",
        "climbing:abseil_point",
        MISSING,
        UNSTABLE,
    ];
    // On the top point, `climbing:bolts` counts the bolts of the anchor.
    let top_bolts = if is_top {
        tags.get("climbing:bolts")
    } else {
        None
    };
    if top_bolts.is_none() && !KEYS.iter().any(|key| tags.contains_key(*key)) {
        return None;
    }
    let kind = if is_yes(tags, MISSING) {
        Some(AnchorKind::Missing)
    } else {
        tags.get("climbing:anchor").map(|text| match text.as_str() {
            "bolted" | "bolt" => AnchorKind::Bolted,
            "textile" => AnchorKind::Sling,
            "tree" => AnchorKind::Tree,
            "trad" => AnchorKind::TradGear,
            other => AnchorKind::Other(other.to_string()),
        })
    };
    Some(Anchor {
        tags: tags
            .iter()
            .filter(|(key, _)| KEYS.contains(&key.as_str()) || (is_top && *key == "climbing:bolts"))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        kind,
        bolt_count: tags
            .get("climbing:anchor:bolts")
            .or(top_bolts)
            .map(|text| bolts(text)),
        unstable: is_yes(tags, UNSTABLE),
    })
}

/// Every tag about a hazard, also if we don't know its kind. `no` is the only value
/// that says that there is none. The two tags about anchors also describe the anchor.
fn hazards(tags: &Tags) -> Vec<Hazard> {
    tags.iter()
        .filter(|(_, text)| *text != "no")
        .filter_map(|(key, text)| {
            Some(Hazard {
                kind: key.strip_prefix("climbing:hazard:")?.to_string(),
                text: text.clone(),
            })
        })
        .collect()
}

/// In the order of the numbers in the tags, with the tag without a number first. As text,
/// `:10` would come before `:2` and before the one without a number.
fn topo_lines(tags: &Tags) -> Vec<TopoLine> {
    let lines = tags.iter().filter_map(|(tag, text)| {
        let photo_tag = tag.strip_suffix(":path")?;
        let number = photo_tag.strip_prefix("wikimedia_commons")?;
        let is_number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
        let number = match number {
            "" => 0,
            _ => {
                let digits = number.strip_prefix(':').filter(|text| is_number(text))?;
                digits.parse().unwrap_or(u64::MAX)
            }
        };
        let line = TopoLine {
            tag: tag.clone(),
            photo: tags.get(photo_tag).and_then(|value| file_name(value)),
            text: text.clone(),
            path: TopoPath::parse(text),
        };
        Some((number, line))
    });
    let mut lines: Vec<(u64, TopoLine)> = lines.collect();
    lines.sort_by_key(|(number, _)| *number);
    lines.into_iter().map(|(_, line)| line).collect()
}

fn is_yes(tags: &Tags, key: &str) -> bool {
    tags.get(key).is_some_and(|value| value == "yes")
}
