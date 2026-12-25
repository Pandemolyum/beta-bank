//! Decides which area contains which areas and climbs, from both sources.
//!
//! The rules and their numbers are in `docs/designs/phase-1c-read-api.md`.

use std::collections::{BTreeMap, BTreeSet};

use crate::openbeta::{OpenBetaObject, read_climb};
use crate::osm_join::{Group, OsmId, What};
use crate::source::{OpenBetaKind, Source};
use crate::source_match::{Matches, Pair};

/// What the tree is made from. None of the objects is gone.
#[derive(Clone, Debug, PartialEq)]
pub struct Input<'a> {
    pub groups: &'a [Group],
    pub matches: &'a Matches,
    /// OpenBeta areas of the region, and those above it.
    pub areas: &'a [OpenBetaObject],
    pub climbs: &'a [OpenBetaObject],
    /// The UUID of the region area.
    pub region_area: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Sorted by child, and then by parent.
    pub links: Vec<TreeLink>,
    /// Child and parent of each link that rule 2 or rule 4 left out.
    pub loops: Vec<(Source, Source)>,
}

/// `child` and `parent` are main objects: that of the OSM group if there is one,
/// and otherwise the OpenBeta object.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeLink {
    pub what: What,
    pub child: Source,
    pub parent: Option<Source>,
    pub wall_order: Option<u32>,
    pub is_placed: bool,
}

/// The areas that contain each area.
type Parents = BTreeMap<Source, BTreeSet<Source>>;

/// The main objects of the OSM groups that have a match, by the UUID of the match.
struct Merged<'a> {
    areas: BTreeMap<&'a str, OsmId>,
    climbs: BTreeMap<&'a str, OsmId>,
}

/// The areas that contain a climb, and its place in its OpenBeta crag.
#[derive(Default)]
struct Climb {
    areas: BTreeSet<Source>,
    crag: Option<Source>,
    order: Option<u32>,
}

/// Every merged area and climb gets at least one link. The order of the input does
/// not matter.
pub fn build(input: &Input) -> Tree {
    let merged = Merged::new(input.matches);
    let of_osm = |what: What| input.groups.iter().filter(move |group| group.what == what);
    let openbeta_areas = input.areas.iter().map(|area| merged.area(&area.uuid));
    let areas: BTreeSet<Source> = of_osm(What::Area)
        .map(|group| from_osm(group.main))
        .chain(openbeta_areas)
        .collect();
    let openbeta_parent = |object: &OpenBetaObject| {
        let parent = merged.area(object.parent.as_deref()?);
        areas.contains(&parent).then_some(parent)
    };
    let osm_parents = |group: &Group| -> BTreeSet<Source> {
        let parents = group.areas.iter().map(|area| from_osm(*area));
        parents.filter(|area| areas.contains(area)).collect()
    };

    // Rules 1 and 2 for areas. A set sorts the links of one source.
    let by_openbeta: BTreeSet<(Source, Source)> = input
        .areas
        .iter()
        .filter_map(|area| Some((merged.area(&area.uuid), openbeta_parent(area)?)))
        .collect();
    let by_matching: BTreeSet<(Source, Source)> = input
        .matches
        .inside
        .iter()
        .map(|(area, crag)| (from_osm(*area), merged.area(crag)))
        .filter(|(area, crag)| areas.contains(area) && areas.contains(crag))
        .collect();
    let by_osm: BTreeSet<(Source, Source)> = of_osm(What::Area)
        .flat_map(|group| {
            let parents = osm_parents(group).into_iter();
            parents.map(|parent| (from_osm(group.main), parent))
        })
        .collect();
    let mut parents = Parents::new();
    let mut loops = Vec::new();
    for link in by_openbeta.into_iter().chain(by_matching).chain(by_osm) {
        add(&mut parents, &mut loops, link);
    }

    // Rule 1 for climbs. A climb contains nothing, so it can't close a loop.
    let mut climbs: BTreeMap<Source, Climb> = BTreeMap::new();
    for group in of_osm(What::Route) {
        let climb = climbs.entry(from_osm(group.main)).or_default();
        climb.areas.extend(osm_parents(group));
    }
    for object in input.climbs {
        let climb = climbs.entry(merged.climb(&object.uuid)).or_default();
        climb.crag = openbeta_parent(object);
        climb.areas.extend(climb.crag.clone());
        let record = read_climb(object, "");
        climb.order = record.parents.first().and_then(|parent| parent.order);
    }

    // Rule 4 for areas. It comes before rule 3, which has to know that the region area
    // is also above the areas that are not placed.
    let region = merged.area(input.region_area);
    let region_and_above = region_and_above(input, &merged);
    let has_region = areas.contains(&region);
    let mut links = Vec::new();
    let mut areas_not_placed: BTreeSet<&Source> = BTreeSet::new();
    for area in &areas {
        if parents.contains_key(area) {
            continue;
        }
        let is_placed = region_and_above.contains(area);
        if !is_placed && has_region {
            if !is_above(area, &region, &parents) {
                parents.insert(area.clone(), BTreeSet::from([region.clone()]));
                areas_not_placed.insert(area);
                continue;
            }
            loops.push((area.clone(), region.clone()));
        }
        links.push(area_link(area, None, is_placed));
    }

    // Rule 3, and rule 4 for climbs.
    for (child, climb) in climbs {
        for area in most_exact(&climb.areas, &parents) {
            let is_in_crag = |crag: &Source| *crag == area || is_above(crag, &area, &parents);
            links.push(TreeLink {
                what: What::Route,
                child: child.clone(),
                wall_order: climb
                    .order
                    .filter(|_| climb.crag.as_ref().is_some_and(is_in_crag)),
                parent: Some(area),
                is_placed: true,
            });
        }
        if climb.areas.is_empty() {
            links.push(TreeLink {
                what: What::Route,
                child,
                parent: has_region.then(|| region.clone()),
                wall_order: None,
                is_placed: false,
            });
        }
    }
    for (child, areas_above) in &parents {
        for parent in most_exact(areas_above, &parents) {
            let is_placed = !areas_not_placed.contains(child);
            links.push(area_link(child, Some(parent), is_placed));
        }
    }
    links.sort_by(|a, b| (&a.child, &a.parent).cmp(&(&b.child, &b.parent)));
    Tree { links, loops }
}

/// The key that sorts the entries of a list: placed before not placed, then by the
/// order along the wall, then by name without regard to case, then by ID. Entries
/// without an order or without a name come last.
pub fn list_key(
    is_placed: bool,
    wall_order: Option<i64>,
    name: Option<&str>,
    id: &str,
) -> impl Ord + use<> {
    let name = name.map(str::to_lowercase);
    (
        !is_placed,
        (wall_order.is_none(), wall_order),
        (name.is_none(), name),
        id.to_string(),
    )
}

/// Adds a link between areas, or notes it in `loops` if it would put an area below
/// itself.
fn add(parents: &mut Parents, loops: &mut Vec<(Source, Source)>, link: (Source, Source)) {
    let (child, parent) = &link;
    if child == parent || is_above(child, parent, parents) {
        // Two sources can have the same link.
        if !loops.contains(&link) {
            loops.push(link);
        }
    } else {
        let (child, parent) = link;
        parents.entry(child).or_default().insert(parent);
    }
}

/// Every step goes to an area that was not visited yet, so the walk always ends.
fn is_above(area: &Source, below: &Source, parents: &Parents) -> bool {
    let mut visited: BTreeSet<&Source> = BTreeSet::new();
    let mut next = vec![below];
    while let Some(current) = next.pop() {
        for parent in parents.get(current).into_iter().flatten() {
            if parent == area {
                return true;
            }
            if visited.insert(parent) {
                next.push(parent);
            }
        }
    }
    false
}

/// Rule 3: leaves out each area that is above another one.
fn most_exact(areas: &BTreeSet<Source>, parents: &Parents) -> Vec<Source> {
    let is_exact = |area: &&Source| !areas.iter().any(|other| is_above(area, other, parents));
    areas.iter().filter(is_exact).cloned().collect()
}

fn area_link(child: &Source, parent: Option<Source>, is_placed: bool) -> TreeLink {
    TreeLink {
        what: What::Area,
        child: child.clone(),
        parent,
        wall_order: None,
        is_placed,
    }
}

/// The region area and the OpenBeta areas above it. An OSM area around the region
/// area is not one of them.
fn region_and_above(input: &Input, merged: &Merged) -> BTreeSet<Source> {
    let area_of: BTreeMap<&str, &OpenBetaObject> = input
        .areas
        .iter()
        .map(|area| (area.uuid.as_str(), area))
        .collect();
    let mut found = BTreeSet::new();
    let mut next = area_of.get(input.region_area);
    while let Some(area) = next.filter(|area| found.insert(merged.area(&area.uuid))) {
        let parent = area.parent.as_deref();
        next = parent.and_then(|uuid| area_of.get(uuid));
    }
    found
}

fn from_osm((kind, id): OsmId) -> Source {
    Source::Osm(kind, id)
}

impl<'a> Merged<'a> {
    fn new(matches: &'a Matches) -> Merged<'a> {
        let by_uuid = |pairs: &'a [Pair]| {
            let pairs = pairs.iter();
            pairs.map(|(osm, uuid)| (uuid.as_str(), *osm)).collect()
        };
        Merged {
            areas: by_uuid(&matches.areas),
            climbs: by_uuid(&matches.climbs),
        }
    }

    fn area(&self, uuid: &str) -> Source {
        let openbeta = || Source::OpenBeta(OpenBetaKind::Area, uuid.to_string());
        self.areas
            .get(uuid)
            .map_or_else(openbeta, |id| from_osm(*id))
    }

    fn climb(&self, uuid: &str) -> Source {
        let openbeta = || Source::OpenBeta(OpenBetaKind::Climb, uuid.to_string());
        self.climbs
            .get(uuid)
            .map_or_else(openbeta, |id| from_osm(*id))
    }
}
