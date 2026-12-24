//! Finds the climbs and areas that OSM and OpenBeta both have.
//!
//! The rules and their numbers are in `docs/designs/phase-1b-openbeta-import.md`.

use std::collections::{BTreeMap, BTreeSet};

use crate::openbeta::OpenBetaObject;
use crate::osm_join::{Group, OsmElement, OsmId, What, Why, comparable_name, metres};

/// Two climbs or areas with the same name are the same up to this distance. In
/// Red River Gorge, such climbs are at most 575 m apart, and the next pair is
/// 5.2 km apart. OpenBeta gives a climb only the position of its crag.
const SAME_PLACE_METRES: f64 = 1_000.0;

/// Names that say that there is no name, as [`comparable_name`] gives them.
const PLACEHOLDERS: [&str; 6] = [
    "unknown",
    "unnamed",
    "redacted",
    "project",
    "openproject",
    "closedproject",
];

/// The main object of an OSM group, and the UUID of an OpenBeta object.
pub type Pair = (OsmId, String);

/// All lists are sorted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matches {
    pub climbs: Vec<Pair>,
    pub areas: Vec<Pair>,
    /// OSM areas inside an OpenBeta crag that is not the same area.
    pub inside: Vec<Pair>,
    /// Pairs that fit, but not one to one.
    pub unclear_climbs: Vec<Pair>,
    pub unclear_areas: Vec<Pair>,
    /// OSM areas with matched climbs in several OpenBeta crags.
    pub split_areas: Vec<(OsmId, Vec<String>)>,
}

type Position = (f64, f64);

/// A climb or an area with a name and a position. Others never fit.
struct Candidate<Id> {
    id: Id,
    name: String,
    position: Position,
}

/// `groups` are those of [`crate::osm_join::join`]. The order of the input does
/// not matter.
pub fn match_sources(
    groups: &[Group],
    elements: &BTreeMap<OsmId, OsmElement>,
    areas: &[OpenBetaObject],
    climbs: &[OpenBetaObject],
) -> Matches {
    let from_osm = |what: What| -> Vec<Candidate<OsmId>> {
        let groups = groups.iter().filter(|group| group.what == what);
        groups
            .filter_map(|group| {
                Some(Candidate {
                    id: group.main,
                    name: compared_name(osm_name(group, elements)?)?,
                    position: elements.get(&group.main)?.position(),
                })
            })
            .collect()
    };

    let area_of: BTreeMap<&str, &OpenBetaObject> = areas
        .iter()
        .map(|area| (area.uuid.as_str(), area))
        .collect();
    let crag_of: BTreeMap<&str, &str> = climbs
        .iter()
        .filter_map(|climb| Some((climb.uuid.as_str(), climb.parent.as_deref()?)))
        .collect();
    let openbeta_climbs: Vec<Candidate<&str>> = climbs
        .iter()
        .filter_map(|climb| {
            let crag = area_of.get(crag_of.get(climb.uuid.as_str())?)?;
            candidate(climb, crag)
        })
        .collect();
    let (climbs, unclear_climbs) =
        one_to_one(&from_osm(What::Route), &openbeta_climbs, |_, _| true);

    // For each OSM area, the crags of the matched climbs directly in it.
    let matched: BTreeMap<OsmId, &str> = climbs
        .iter()
        .map(|(osm, openbeta)| (*osm, openbeta.as_str()))
        .collect();
    let mut crags_of_area: BTreeMap<OsmId, BTreeSet<&str>> = BTreeMap::new();
    for group in groups.iter().filter(|group| group.what == What::Route) {
        let climb = matched.get(&group.main);
        if let Some(crag) = climb.and_then(|climb| crag_of.get(climb)) {
            for area in &group.areas {
                crags_of_area.entry(*area).or_default().insert(crag);
            }
        }
    }
    let mut belongs: BTreeMap<OsmId, &str> = BTreeMap::new();
    let mut split_areas = Vec::new();
    for (area, crags) in crags_of_area {
        if crags.len() > 1 {
            split_areas.push((area, crags.into_iter().map(str::to_string).collect()));
        } else if let Some(crag) = crags.first() {
            belongs.insert(area, crag);
        }
    }

    let openbeta_areas: Vec<Candidate<&str>> = areas
        .iter()
        .filter_map(|area| candidate(area, area))
        .collect();
    let (areas, unclear_areas) = one_to_one(&from_osm(What::Area), &openbeta_areas, |osm, area| {
        let Some(crag) = belongs.get(osm) else {
            return true;
        };
        // A larger area can have the name that OSM gives to the whole place.
        let name = area_of.get(area).and_then(|area| area_name(area));
        crag_and_above(crag, &area_of)
            .into_iter()
            .find(|above| area_name(above) == name)
            .is_some_and(|closest| closest.uuid == area)
    });
    let same: BTreeSet<OsmId> = areas.iter().map(|(osm, _)| *osm).collect();
    let inside = belongs
        .into_iter()
        .filter(|(area, _)| !same.contains(area))
        .map(|(area, crag)| (area, crag.to_string()))
        .collect();
    Matches {
        climbs,
        areas,
        inside,
        unclear_climbs,
        unclear_areas,
        split_areas,
    }
}

/// The crag and the areas above it, from the bottom up. Each area comes only
/// once, also if the areas are above each other in a loop.
fn crag_and_above<'a>(
    crag: &str,
    area_of: &BTreeMap<&str, &'a OpenBetaObject>,
) -> Vec<&'a OpenBetaObject> {
    let mut found: Vec<&OpenBetaObject> = Vec::new();
    let mut next = area_of.get(crag);
    while let Some(area) = next.filter(|area| found.iter().all(|a| a.uuid != area.uuid)) {
        found.push(area);
        next = area.parent.as_deref().and_then(|uuid| area_of.get(uuid));
    }
    found
}

fn area_name(area: &OpenBetaObject) -> Option<String> {
    compared_name(area.name()?)
}

/// The name of the main object. If that has none, the first part with a name
/// that is not a top gives it. Placeholders count as missing.
pub fn osm_name<'a>(group: &Group, elements: &'a BTreeMap<OsmId, OsmElement>) -> Option<&'a str> {
    let parts = group.parts.iter().filter(|(_, why)| *why != Why::Top);
    [group.main]
        .into_iter()
        .chain(parts.map(|(id, _)| *id))
        .filter_map(|id| elements.get(&id)?.tags.get("name"))
        .map(String::as_str)
        .find(|name| compared_name(name).is_some())
}

/// The metres between the main object and the OpenBeta object.
pub fn distance(osm: &OsmElement, openbeta: &OpenBetaObject) -> Option<f64> {
    Some(metres(osm.position(), position(openbeta)?))
}

/// Two climbs or areas have the same name if this is equal. `None` if nothing is
/// left, or if it is a placeholder.
pub fn compared_name(name: &str) -> Option<String> {
    let name = without(&without(name, "(closed)"), "(closed project)").replace('&', "and");
    let name = without_article(without_number(name.trim()).trim());
    comparable_name(name).filter(|name| !PLACEHOLDERS.contains(&name.as_str()))
}

/// Removes every `removed`, in upper or lower case.
fn without(text: &str, removed: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let start = rest.get(..removed.len());
        let length = if start.is_some_and(|start| start.eq_ignore_ascii_case(removed)) {
            removed.len()
        } else {
            kept.push(first);
            first.len_utf8()
        };
        rest = rest.get(length..).unwrap_or_default();
    }
    kept
}

/// Removes a number in round brackets at the start, such as "(5) Undertow Wall".
fn without_number(name: &str) -> &str {
    name.strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .filter(|(number, _)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
        .map_or(name, |(_, rest)| rest)
}

/// Removes ", The" at the end, or otherwise the word "The" at the start.
fn without_article(name: &str) -> &str {
    const AT_END: &str = ", The";
    const AT_START: &str = "The";
    let end = name.len().checked_sub(AT_END.len());
    if let Some((rest, end)) = end.and_then(|end| name.split_at_checked(end))
        && end.eq_ignore_ascii_case(AT_END)
    {
        return rest;
    }
    match name.split_at_checked(AT_START.len()) {
        Some((start, rest))
            if start.eq_ignore_ascii_case(AT_START) && !rest.starts_with(char::is_alphanumeric) =>
        {
            rest
        }
        _ => name,
    }
}

/// `located` is the object whose position counts.
fn candidate<'a>(
    object: &'a OpenBetaObject,
    located: &OpenBetaObject,
) -> Option<Candidate<&'a str>> {
    Some(Candidate {
        id: &object.uuid,
        name: compared_name(object.name()?)?,
        position: position(located)?,
    })
}

fn position(object: &OpenBetaObject) -> Option<Position> {
    object.latitude.zip(object.longitude)
}

/// Returns the pairs that fit one to one, and all other pairs that fit.
fn one_to_one(
    osm: &[Candidate<OsmId>],
    openbeta: &[Candidate<&str>],
    can_fit: impl Fn(&OsmId, &str) -> bool,
) -> (Vec<Pair>, Vec<Pair>) {
    let mut by_name: BTreeMap<&str, Vec<&Candidate<&str>>> = BTreeMap::new();
    for other in openbeta {
        by_name.entry(&other.name).or_default().push(other);
    }
    let mut fitting: BTreeSet<(OsmId, &str)> = BTreeSet::new();
    for one in osm {
        for other in by_name.get(one.name.as_str()).into_iter().flatten() {
            if metres(one.position, other.position) <= SAME_PLACE_METRES
                && can_fit(&one.id, other.id)
            {
                fitting.insert((one.id, other.id));
            }
        }
    }
    let mut of_osm: BTreeMap<OsmId, usize> = BTreeMap::new();
    let mut of_openbeta: BTreeMap<&str, usize> = BTreeMap::new();
    for (one, other) in &fitting {
        *of_osm.entry(*one).or_default() += 1;
        *of_openbeta.entry(other).or_default() += 1;
    }
    let pairs = fitting.iter().map(|(one, other)| (*one, other.to_string()));
    pairs.partition(|(one, other)| {
        of_osm.get(one) == Some(&1) && of_openbeta.get(other.as_str()) == Some(&1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_compared_without_what_only_one_source_writes() {
        for (names, expected) in [
            (
                &["The Hideout", "Hideout, The", "hideout, the (Closed)"][..],
                "hideout",
            ),
            (&["Ralph & Bob's", "Ralph and Bob's"], "ralphandbobs"),
            (&["Jac Mac", "Jac Mac (closed)"], "jacmac"),
            (&["(5) Undertow Wall", "Undertow Wall"], "undertowwall"),
            (&["(CLOSED PROJECT) Été", "été"], "été"),
            // "The" is not a whole word.
            (&["Theobroma Wall"], "theobromawall"),
            // Only one article is removed.
            (&["The Wall, The"], "thewall"),
            (&["Table of Colors"], "tableofcolors"),
            (
                &["Table of Colors (original start)"],
                "tableofcolorsoriginalstart",
            ),
            (&["Calypso I"], "calypsoi"),
            (&["Calypso II"], "calypsoii"),
            (&["(closed", "((closed", "()closed"], "closed"),
            (&["(5", "() 5"], "5"),
        ] {
            for name in names {
                assert_eq!(compared_name(name).as_deref(), Some(expected), "{name:?}");
            }
        }
    }

    #[test]
    fn placeholders_and_empty_names_are_missing() {
        for name in [
            "Unknown",
            "unnamed",
            "[Redacted]",
            "Project",
            "Open Project (closed)",
            "Closed Project",
            "???",
            "(closed)",
            "((closed))",
            "(12)",
            "The",
            "",
        ] {
            assert_eq!(compared_name(name), None, "{name:?}");
        }
    }
}
