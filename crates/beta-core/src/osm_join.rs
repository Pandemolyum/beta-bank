//! Finds the OSM objects that describe the same climb or the same area.
//!
//! The rules and their numbers are in `docs/designs/phase-1a-osm-import.md`.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::osm::OsmObject;
use crate::source::{OsmKind, Source};

/// Two areas with the same name and different types are one area up to this
/// distance. In Red River Gorge, such pairs are 16 to 232 m apart, and the next
/// one is 27.8 km apart.
const SAME_AREA_METRES: f64 = 300.0;

const EARTH_RADIUS_METRES: f64 = 6_371_000.0;

pub type OsmId = (OsmKind, u64);

/// One object of an answer, as OSM has it.
#[derive(Clone, Debug, PartialEq)]
pub struct OsmElement {
    pub kind: OsmKind,
    pub id: u64,
    pub version: u32,
    /// For a way or a relation, the centre.
    pub latitude: f64,
    pub longitude: f64,
    pub tags: BTreeMap<String, String>,
    /// For a way, its vertices.
    pub nodes: Vec<u64>,
    /// For a relation, its members in their order.
    pub members: Vec<OsmId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Route,
    Area,
}

/// Why an object is a part of a group.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    Pitch,
    PointOnLine,
    Top,
    AreaInRelation,
    AreaNearby {
        metres: f64,
    },
    /// The database links it to the ID, but does not store why.
    Linked,
}

/// All objects that describe one climb or one area.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub what: What,
    pub main: OsmId,
    /// Pitches in the order of the relation, then relations, ways and nodes.
    pub parts: Vec<(OsmId, Why)>,
    /// The main objects of the areas that contain it. Never its own.
    pub areas: Vec<OsmId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Joined {
    /// Relations, ways, nodes, and then by number.
    pub groups: Vec<Group>,
    pub loose_tops: Vec<OsmId>,
    /// Points on the line of a climb that do not fit exactly one climb.
    pub kept_apart: Vec<OsmId>,
}

/// Sorts relations before ways before nodes, and then by number.
type Key = (Reverse<OsmKind>, u64);

/// The parts of each group, by its main object.
type Parts = BTreeMap<Key, Vec<(OsmId, Why)>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Climb,
    Top,
    Area,
}

/// Objects without one of the six `climbing=*` values are ignored.
pub fn join(elements: &BTreeMap<OsmId, OsmElement>) -> Joined {
    let mut sorted: Vec<&OsmElement> = elements.values().collect();
    sorted.sort_by_key(|element| key(element.id()));

    let mut loose_tops = Vec::new();
    let mut kept_apart = Vec::new();
    let climbs = join_climbs(&sorted, elements, &mut loose_tops, &mut kept_apart);
    let mut areas = join_areas_in_relations(&sorted, elements);
    join_nearby_areas(&mut areas, elements);

    let areas_of = areas_of_objects(&areas, elements);
    let climbs = climbs.into_iter().map(|group| (What::Route, group));
    let areas = areas.into_iter().map(|group| (What::Area, group));
    let mut groups: Vec<Group> = climbs
        .chain(areas)
        .map(|(what, (main, parts))| {
            let objects = parts.iter().map(|(id, _)| *id).chain([id(main)]);
            let areas: BTreeSet<Key> = objects
                .filter_map(|object| areas_of.get(&object))
                .flatten()
                .copied()
                .filter(|area| *area != main)
                .collect();
            Group {
                what,
                main: id(main),
                parts,
                areas: areas.into_iter().map(id).collect(),
            }
        })
        .collect();
    groups.sort_by_key(|group| key(group.main));
    Joined {
        groups,
        loose_tops,
        kept_apart,
    }
}

/// The objects of a group as [`crate::osm::read`] expects them: the main object
/// with its pitches as `members`, in the order of the relation, then every
/// other part. All have the group's `parents`.
pub fn objects(group: &Group, elements: &BTreeMap<OsmId, OsmElement>) -> Vec<OsmObject> {
    let parents: Vec<Source> = group
        .areas
        .iter()
        .map(|(kind, id)| Source::Osm(*kind, *id))
        .collect();
    // A pitch that the group does not have, such as one that is linked only to
    // another climb.
    let is_left_out = |member: &OsmId, pitches: &[OsmObject]| {
        group.what == What::Route
            && elements.get(member).is_some_and(OsmElement::is_pitch)
            && !pitches.iter().any(|p| (p.kind, p.id) == *member)
    };
    let object = |id: &OsmId, members: Vec<OsmObject>| {
        elements.get(id).map(|element| OsmObject {
            kind: element.kind,
            id: element.id,
            version: element.version,
            latitude: element.latitude,
            longitude: element.longitude,
            tags: element.tags.clone(),
            parents: parents.clone(),
            has_unread_lines: element.members.iter().any(|member| {
                let is_unknown = member.0 == OsmKind::Way && !elements.contains_key(member);
                is_unknown || is_left_out(member, &members)
            }),
            members,
        })
    };
    let (pitches, others): (Vec<_>, Vec<_>) =
        group.parts.iter().partition(|(_, why)| *why == Why::Pitch);
    let pitches = pitches
        .iter()
        .filter_map(|(id, _)| object(id, Vec::new()))
        .collect();
    let others = others.iter().filter_map(|(id, _)| object(id, Vec::new()));
    object(&group.main, pitches)
        .into_iter()
        .chain(others)
        .collect()
}

/// The group of an ID, as [`join`] made it. `linked` are the other OSM objects of
/// the ID. `elements` has all of them, and the current lines of their relations.
/// `areas` is empty.
///
/// Leaves out a former pitch: a linked line of a climb with a relation that is not
/// one of its pitches now. Read on its own, its length would be that of the whole
/// climb, and a length that is too short is dangerous.
pub fn group_from_links(
    what: What,
    main: OsmId,
    linked: &BTreeSet<OsmId>,
    elements: &BTreeMap<OsmId, OsmElement>,
) -> Group {
    let members = elements.get(&main).map(|main| main.members.as_slice());
    let mut parts: Vec<(OsmId, Why)> = Vec::new();
    for member in members.unwrap_or_default() {
        let is_new = !parts.iter().any(|(id, _)| id == member);
        if is_new
            && what == What::Route
            && linked.contains(member)
            && elements.get(member).is_some_and(OsmElement::is_pitch)
        {
            parts.push((*member, Why::Pitch));
        }
    }
    let has_relation = linked
        .iter()
        .chain([&main])
        .any(|(kind, _)| *kind == OsmKind::Relation);
    let is_former_pitch = |id: &OsmId| {
        what == What::Route && has_relation && elements.get(id).is_some_and(OsmElement::is_pitch)
    };
    let is_other = |id: &&OsmId| {
        let is_pitch = parts.iter().any(|(pitch, _)| pitch == *id);
        **id != main && !is_pitch && !is_former_pitch(id)
    };
    let mut others: Vec<OsmId> = linked.iter().filter(is_other).copied().collect();
    others.sort_by_key(|id| key(*id));
    parts.extend(others.into_iter().map(|id| (id, Why::Linked)));
    Group {
        what,
        main,
        parts,
        areas: Vec::new(),
    }
}

/// Rules 1 to 5.
fn join_climbs(
    sorted: &[&OsmElement],
    elements: &BTreeMap<OsmId, OsmElement>,
    loose_tops: &mut Vec<OsmId>,
    kept_apart: &mut Vec<OsmId>,
) -> Parts {
    let mut groups = Parts::new();
    // Two relations can share a pitch, so a line can belong to several climbs.
    let mut climbs_of_way: BTreeMap<u64, BTreeSet<Key>> = BTreeMap::new();
    let of_kind = |kind: OsmKind| {
        let is_climb = move |element: &&&OsmElement| {
            element.kind == kind && element.role() == Some(Role::Climb)
        };
        sorted.iter().filter(is_climb)
    };

    for relation in of_kind(OsmKind::Relation) {
        let mut pitches: Vec<(OsmId, Why)> = Vec::new();
        for member in &relation.members {
            let is_new = !pitches.iter().any(|(id, _)| id == member);
            if is_new && elements.get(member).is_some_and(OsmElement::is_pitch) {
                pitches.push((*member, Why::Pitch));
                let climbs = climbs_of_way.entry(member.1).or_default();
                climbs.insert(key(relation.id()));
            }
        }
        groups.insert(key(relation.id()), pitches);
    }
    for way in of_kind(OsmKind::Way) {
        climbs_of_way.entry(way.id).or_insert_with(|| {
            groups.insert(key(way.id()), Vec::new());
            BTreeSet::from([key(way.id())])
        });
    }

    let mut climbs_at_node: BTreeMap<OsmId, BTreeSet<Key>> = BTreeMap::new();
    for (way, climbs) in &climbs_of_way {
        let way = elements.get(&(OsmKind::Way, *way));
        for node in way.into_iter().flat_map(|way| &way.nodes) {
            let at_node = climbs_at_node.entry((OsmKind::Node, *node)).or_default();
            at_node.extend(climbs);
        }
    }

    for element in sorted {
        let object = element.id();
        let climbs = climbs_at_node.get(&object).into_iter().flatten().copied();
        match element.role() {
            Some(Role::Climb) if element.kind == OsmKind::Node => {
                let climbs: Vec<Key> = climbs.collect();
                let fits = |climb: &&Key| {
                    let climb = elements.get(&id(**climb)).and_then(OsmElement::name);
                    let point = element.name();
                    climb.is_none() || point.is_none() || climb == point
                };
                let fitting: Vec<&Key> = climbs.iter().filter(fits).collect();
                if let [climb] = fitting.as_slice() {
                    let parts = groups.entry(**climb).or_default();
                    parts.push((object, Why::PointOnLine));
                } else {
                    groups.insert(key(object), Vec::new());
                    if !climbs.is_empty() {
                        kept_apart.push(object);
                    }
                }
            }
            Some(Role::Top) => {
                let mut is_loose = true;
                for climb in climbs {
                    let parts = groups.entry(climb).or_default();
                    parts.push((object, Why::Top));
                    is_loose = false;
                }
                if is_loose {
                    loose_tops.push(object);
                }
            }
            _ => {}
        }
    }
    groups
}

/// Rule 6. Every area is in exactly one of the groups.
fn join_areas_in_relations(
    sorted: &[&OsmElement],
    elements: &BTreeMap<OsmId, OsmElement>,
) -> Parts {
    let mut groups = Parts::new();
    let mut taken: BTreeSet<OsmId> = BTreeSet::new();
    // Relations come first, so all parts are taken before their own turn.
    for area in sorted {
        if area.role() != Some(Role::Area) || taken.contains(&area.id()) {
            continue;
        }
        let mut parts = Vec::new();
        for member in area.members.iter().filter_map(|id| elements.get(id)) {
            if member.kind != OsmKind::Relation
                && member.role() == Some(Role::Area)
                && member.name().is_some()
                && member.name() == area.name()
                && taken.insert(member.id())
            {
                parts.push((member.id(), Why::AreaInRelation));
            }
        }
        parts.sort_by_key(|(id, _)| key(*id));
        groups.insert(key(area.id()), parts);
    }
    groups
}

/// Rule 7.
fn join_nearby_areas(groups: &mut Parts, elements: &BTreeMap<OsmId, OsmElement>) {
    let mut by_name: BTreeMap<String, Vec<&OsmElement>> = BTreeMap::new();
    for main in groups.keys().filter_map(|main| elements.get(&id(*main))) {
        if let Some(name) = main.name() {
            by_name.entry(name).or_default().push(main);
        }
    }
    for same_name in by_name.values() {
        let nearby = |area: &OsmElement| -> Vec<&OsmElement> {
            same_name
                .iter()
                .filter(|other| {
                    other.id() != area.id() && area.metres_to(other) <= SAME_AREA_METRES
                })
                .copied()
                .collect()
        };
        // In the order of the groups, so the first of a pair is the main object.
        for main in same_name {
            if let [other] = nearby(main).as_slice()
                && nearby(other).len() == 1
                && main.kind > other.kind
                && let Some(parts_of_other) = groups.remove(&key(other.id()))
            {
                let parts = groups.entry(key(main.id())).or_default();
                let metres = main.metres_to(other);
                parts.push((other.id(), Why::AreaNearby { metres }));
                parts.extend(parts_of_other);
                parts.sort_by_key(|(id, _)| key(*id));
            }
        }
    }
}

/// For each object, the areas with a relation that contains it, or with a line
/// that has it as a vertex.
fn areas_of_objects(
    areas: &Parts,
    elements: &BTreeMap<OsmId, OsmElement>,
) -> BTreeMap<OsmId, BTreeSet<Key>> {
    let mut areas_of: BTreeMap<OsmId, BTreeSet<Key>> = BTreeMap::new();
    for (main, parts) in areas {
        let objects = parts.iter().map(|(id, _)| *id).chain([id(*main)]);
        for element in objects.filter_map(|id| elements.get(&id)) {
            let vertices = element.nodes.iter().map(|node| (OsmKind::Node, *node));
            for object in element.members.iter().copied().chain(vertices) {
                areas_of.entry(object).or_default().insert(*main);
            }
        }
    }
    areas_of
}

/// Two names are the same if this is equal. `None` if the name has no letter and
/// no digit, which is never the same as another name.
pub fn comparable_name(name: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| c.is_alphanumeric()).collect();
    (!name.is_empty()).then(|| name.to_lowercase())
}

fn key((kind, number): OsmId) -> Key {
    (Reverse(kind), number)
}

fn id((Reverse(kind), number): Key) -> OsmId {
    (kind, number)
}

/// The great-circle distance between two positions of latitude and longitude.
pub(crate) fn metres((lat_a, lon_a): (f64, f64), (lat_b, lon_b): (f64, f64)) -> f64 {
    let half_lon = ((lon_b - lon_a).to_radians() / 2.0).sin();
    let (lat_a, lat_b) = (lat_a.to_radians(), lat_b.to_radians());
    let half_lat = ((lat_b - lat_a) / 2.0).sin();
    let h = half_lat * half_lat + lat_a.cos() * lat_b.cos() * half_lon * half_lon;
    2.0 * EARTH_RADIUS_METRES * h.sqrt().min(1.0).asin()
}

impl OsmElement {
    pub fn id(&self) -> OsmId {
        (self.kind, self.id)
    }

    pub(crate) fn position(&self) -> (f64, f64) {
        (self.latitude, self.longitude)
    }

    fn metres_to(&self, other: &OsmElement) -> f64 {
        metres(self.position(), other.position())
    }

    fn role(&self) -> Option<Role> {
        match self.tags.get("climbing")?.as_str() {
            "route" | "route_bottom" => Some(Role::Climb),
            "route_top" => Some(Role::Top),
            "area" | "crag" | "boulder" => Some(Role::Area),
            _ => None,
        }
    }

    /// If a route relation contains it. The same rule as in [`crate::osm`].
    fn is_pitch(&self) -> bool {
        self.kind == OsmKind::Way && self.tags.get("climbing").is_some_and(|tag| tag == "route")
    }

    fn name(&self) -> Option<String> {
        comparable_name(self.tags.get("name")?)
    }
}
