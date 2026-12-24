//! Decides which climb or area keeps which of our IDs.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::osm_join::{Group, OsmId, What, Why};

/// One row of `source_link`, with what the import knows about its object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub object: OsmId,
    pub id: String,
    pub what: What,
    pub is_main: bool,
    /// `missing_since` is set.
    pub is_missing: bool,
    /// An object can be neither missing nor in the answer, for example if the
    /// answer gives no position for it. Its links stay as they are.
    pub is_in_answer: bool,
    /// The object was a `route_top` when this link was made.
    pub was_top: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assigned {
    Kept(String),
    TakenOver(String),
    New,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkId {
    Known(String),
    /// The new ID of the group with this index.
    New(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// One result for each group, in the same order.
    pub assigned: Vec<Assigned>,
    /// All links after the import, with `is_main`. They replace the ones that
    /// were given.
    pub links: Vec<(OsmId, LinkId, bool)>,
    /// IDs whose object changed from a climb to an area, or back.
    pub without_object: Vec<String>,
}

/// The ways in which a group finds its old ID, in this order.
#[derive(Clone, Copy)]
enum Step {
    /// Its main object is the main object of the ID.
    Main,
    /// One of its objects was a part of an ID that has no main object any more,
    /// or whose main object is now an area instead of a climb, or the reverse.
    PartOfLostMain,
    /// One of its parts is the main object of an ID.
    MainOfPart,
}

/// `links` are all links of the objects in the answer or in the box of the
/// region, and all other links of the same IDs.
pub fn plan(groups: &[Group], links: &[Link]) -> Plan {
    let what_now: BTreeMap<OsmId, What> = groups
        .iter()
        .flat_map(|group| {
            let parts = group.parts.iter().map(|(id, _)| *id);
            parts.chain([group.main]).map(|id| (id, group.what))
        })
        .collect();
    let has_other_what = |link: &Link| {
        let now = what_now.get(&link.object);
        link.is_in_answer && now.is_some_and(|what| *what != link.what)
    };
    let known = Known::new(links, has_other_what);
    let mut ids: Vec<Option<(&str, Step)>> = vec![None; groups.len()];
    let mut taken: BTreeSet<&str> = BTreeSet::new();
    // Each step ends for all groups before the next one starts.
    for step in [Step::Main, Step::PartOfLostMain, Step::MainOfPart] {
        for (group, id) in groups.iter().zip(&mut ids) {
            if id.is_some() {
                continue;
            }
            let candidates = known.candidates(group, step).into_iter();
            if let Some(found) = candidates.filter(|id| !taken.contains(id)).min() {
                taken.insert(found);
                *id = Some((found, step));
            }
        }
    }

    let mut without_object = Vec::new();
    let mut new_links: BTreeMap<(OsmId, LinkId), bool> = BTreeMap::new();
    for link in links {
        let is_received = taken.contains(link.id.as_str());
        if link.is_in_answer {
            // The main link of an ID that no group received stays: the ID is
            // then another name for the climb that now has the object.
            if !link.is_main || is_received {
                continue;
            }
            if has_other_what(link) {
                without_object.push(link.id.clone());
                continue;
            }
        }
        let is_main = link.is_main && !is_received;
        new_links.insert((link.object, LinkId::Known(link.id.clone())), is_main);
    }
    for (index, (group, id)) in groups.iter().zip(&ids).enumerate() {
        let id = id.map_or(LinkId::New(index), |(id, _)| LinkId::Known(id.to_string()));
        for (part, _) in &group.parts {
            new_links.insert((*part, id.clone()), false);
        }
        new_links.insert((group.main, id), true);
    }

    let assigned = ids.into_iter().map(|id| match id {
        Some((id, Step::Main)) => Assigned::Kept(id.to_string()),
        Some((id, _)) => Assigned::TakenOver(id.to_string()),
        None => Assigned::New,
    });
    Plan {
        assigned: assigned.collect(),
        links: new_links
            .into_iter()
            .map(|((object, id), is_main)| (object, id, is_main))
            .collect(),
        without_object,
    }
}

struct Known<'a> {
    main_of: BTreeMap<OsmId, &'a Link>,
    part_of: BTreeMap<OsmId, Vec<&'a Link>>,
    /// IDs whose main object is still in OSM, and still a climb or still an area.
    with_main: BTreeSet<&'a str>,
}

impl<'a> Known<'a> {
    fn new(links: &'a [Link], has_other_what: impl Fn(&Link) -> bool) -> Known<'a> {
        let mut known = Known {
            main_of: BTreeMap::new(),
            part_of: BTreeMap::new(),
            with_main: BTreeSet::new(),
        };
        for link in links {
            if link.is_main {
                known.main_of.insert(link.object, link);
                if !link.is_missing && !has_other_what(link) {
                    known.with_main.insert(&link.id);
                }
            } else {
                known.part_of.entry(link.object).or_default().push(link);
            }
        }
        known
    }

    /// A climb never takes the ID of an area, and an area never that of a climb.
    fn candidates(&self, group: &Group, step: Step) -> Vec<&'a str> {
        let links: Vec<&Link> = match step {
            Step::Main => self.main_of.get(&group.main).copied().into_iter().collect(),
            Step::PartOfLostMain => {
                // A different climb can end at the top of a deleted one, or start
                // there.
                let parts = group.parts.iter().filter(|(_, why)| *why != Why::Top);
                parts
                    .map(|(id, _)| *id)
                    .chain([group.main])
                    .filter_map(|id| self.part_of.get(&id))
                    .flatten()
                    .copied()
                    .filter(|link| !link.was_top && !self.with_main.contains(link.id.as_str()))
                    .collect()
            }
            Step::MainOfPart => {
                let parts = group.parts.iter();
                parts
                    .filter_map(|(id, _)| self.main_of.get(id))
                    .copied()
                    .collect()
            }
        };
        links
            .into_iter()
            .filter(|link| link.what == group.what)
            .map(|link| link.id.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use beta_core::osm_join::{OsmElement, join};
    use beta_core::source::OsmKind::{self, Node, Relation, Way};

    use super::*;

    /// What the database would contain.
    #[derive(Clone, Default)]
    struct World {
        links: BTreeMap<(OsmId, String), bool>,
        what: BTreeMap<String, What>,
        /// The objects that were a `route_top` in the last answer that had them.
        tops: BTreeSet<OsmId>,
    }

    struct Import {
        /// The ID of each group, by its main object.
        ids: BTreeMap<OsmId, String>,
        plan: Plan,
    }

    impl World {
        /// Imports the same objects twice. The second time must change nothing.
        fn import(&mut self, elements: &[OsmElement]) -> Import {
            let first = self.import_once(elements, &[]);
            let links = self.links.clone();
            let second = self.import_once(elements, &[]);
            assert_eq!(self.links, links, "the second import changed a link");
            assert_eq!(second.ids, first.ids);
            let mut assigned = second.plan.assigned.iter();
            assert!(assigned.all(|a| matches!(a, Assigned::Kept(_))));
            assert!(second.plan.without_object.is_empty());
            first
        }

        fn import_once(&mut self, elements: &[OsmElement], without_position: &[OsmId]) -> Import {
            let elements: BTreeMap<OsmId, OsmElement> =
                elements.iter().map(|e| (e.id(), e.clone())).collect();
            let links: Vec<Link> = self
                .links
                .iter()
                .map(|((object, id), is_main)| {
                    let is_in_answer = elements.contains_key(object);
                    Link {
                        object: *object,
                        id: id.clone(),
                        what: self.what[id],
                        is_main: *is_main,
                        is_missing: !is_in_answer && !without_position.contains(object),
                        is_in_answer,
                        was_top: self.tops.contains(object),
                    }
                })
                .collect();
            for (id, element) in &elements {
                if element.tags["climbing"] == "route_top" {
                    self.tops.insert(*id);
                } else {
                    self.tops.remove(id);
                }
            }
            let groups = join(&elements).groups;
            let plan = plan(&groups, &links);

            let ids: Vec<String> = groups
                .iter()
                .zip(&plan.assigned)
                .map(|(group, assigned)| match assigned {
                    Assigned::Kept(id) | Assigned::TakenOver(id) => {
                        assert_eq!(self.what[id], group.what);
                        id.clone()
                    }
                    Assigned::New => {
                        let id = format!("id-{:06}", self.what.len());
                        self.what.insert(id.clone(), group.what);
                        id
                    }
                })
                .collect();
            let different: BTreeSet<&String> = ids.iter().collect();
            assert_eq!(different.len(), ids.len(), "an ID is used twice");

            self.links = plan
                .links
                .iter()
                .map(|(object, id, is_main)| {
                    let id = match id {
                        LinkId::Known(id) => id.clone(),
                        LinkId::New(index) => ids[*index].clone(),
                    };
                    ((*object, id), *is_main)
                })
                .collect();
            assert_eq!(self.links.len(), plan.links.len(), "a link is there twice");
            self.check_unique_main();
            Import {
                ids: groups.iter().map(|group| group.main).zip(ids).collect(),
                plan,
            }
        }

        /// The unique indexes of the database.
        fn check_unique_main(&self) {
            let mains = || self.links.iter().filter(|(_, is_main)| **is_main);
            let objects: BTreeSet<_> = mains().map(|((object, _), _)| object).collect();
            let ids: BTreeSet<_> = mains().map(|((_, id), _)| id).collect();
            assert_eq!(objects.len(), mains().count());
            assert_eq!(ids.len(), mains().count());
        }
    }

    fn element(id: OsmId, climbing: &str) -> OsmElement {
        OsmElement {
            kind: id.0,
            id: id.1,
            version: 1,
            latitude: 37.7,
            longitude: -83.7,
            tags: BTreeMap::from([("climbing".to_string(), climbing.to_string())]),
            nodes: Vec::new(),
            members: Vec::new(),
        }
    }

    fn named(name: &str, mut element: OsmElement) -> OsmElement {
        element.tags.insert("name".to_string(), name.to_string());
        element
    }

    fn retagged(mut element: OsmElement, climbing: &str) -> OsmElement {
        element.tags.insert("climbing".into(), climbing.into());
        element
    }

    fn bottom(id: u64) -> OsmElement {
        element((Node, id), "route_bottom")
    }

    fn top(id: u64) -> OsmElement {
        element((Node, id), "route_top")
    }

    fn line(id: u64, nodes: &[u64]) -> OsmElement {
        OsmElement {
            nodes: nodes.to_vec(),
            ..element((Way, id), "route")
        }
    }

    fn relation(id: u64, ways: &[u64]) -> OsmElement {
        OsmElement {
            members: ways.iter().map(|way| (Way, *way)).collect(),
            ..element((Relation, id), "route")
        }
    }

    // ---------- The rows of the table in the design ----------

    #[test]
    fn climbs_that_share_a_top_or_a_pitch_keep_their_ids() {
        World::default().import(&[line(1, &[1, 9]), line(2, &[2, 9]), top(9)]);
        World::default().import(&[
            relation(1, &[1, 2]),
            relation(2, &[1, 3]),
            line(1, &[1, 2]),
            line(2, &[2, 3]),
            line(3, &[2, 4]),
        ]);
    }

    #[test]
    fn moving_a_point_to_another_line_keeps_both_ids() {
        let mut world = World::default();
        let before = world.import(&[line(1, &[1, 8]), line(2, &[2, 9]), bottom(1)]);
        let after = world.import(&[line(1, &[3, 8]), line(2, &[1, 9]), bottom(1)]);
        assert_eq!(after.ids, before.ids);
    }

    #[test]
    fn a_line_takes_the_id_of_its_point_and_gives_it_back() {
        let mut world = World::default();
        let id = world.import(&[bottom(1)]).ids[&(Node, 1)].clone();
        let drawn = world.import(&[bottom(1), line(1, &[1, 2])]);
        assert_eq!(drawn.ids, BTreeMap::from([((Way, 1), id.clone())]));
        assert_eq!(drawn.plan.assigned, [Assigned::TakenOver(id.clone())]);

        let deleted = world.clone().import(&[bottom(1)]);
        assert_eq!(deleted.ids, BTreeMap::from([((Node, 1), id.clone())]));
        let replaced = world.import(&[bottom(1), line(2, &[1, 3])]);
        assert_eq!(replaced.ids, BTreeMap::from([((Way, 2), id)]));
    }

    #[test]
    fn a_climb_to_the_top_of_a_deleted_one_is_new() {
        let mut world = World::default();
        let old = world.import(&[line(1, &[1, 9]), top(9)]);
        let new = world.import(&[line(2, &[2, 9]), top(9)]);
        assert_eq!(new.plan.assigned, [Assigned::New]);
        assert_ne!(new.ids[&(Way, 2)], old.ids[&(Way, 1)]);
    }

    #[test]
    fn a_deleted_relation_gives_its_id_to_the_first_pitch() {
        let pitches = [line(1, &[1, 2]), line(2, &[2, 3]), line(3, &[3, 4])];
        let with_relation = |id| [&pitches[..], &[relation(id, &[3, 2, 1])]].concat();

        let mut world = World::default();
        let id = world.import(&with_relation(1)).ids[&(Relation, 1)].clone();
        let deleted = world.import(&pitches);
        assert_eq!(deleted.ids[&(Way, 1)], id);
        let new = |assigned: &&Assigned| **assigned == Assigned::New;
        assert_eq!(deleted.plan.assigned.iter().filter(new).count(), 2);

        // The pitches had IDs of their own before.
        let mut world = World::default();
        let own = world.import(&pitches).ids;
        let id = world.import(&with_relation(1)).ids[&(Relation, 1)].clone();
        assert_eq!(id, own[&(Way, 1)], "the lowest ID");
        assert_eq!(world.clone().import(&pitches).ids, own);
        let replaced = world.import(&with_relation(2));
        assert_eq!(replaced.ids, BTreeMap::from([((Relation, 2), id)]));
    }

    #[test]
    fn climbs_that_are_connected_by_mistake_get_their_ids_back() {
        let mut world = World::default();
        let apart = [line(1, &[1, 2]), bottom(5)];
        let before = world.import(&apart).ids;
        let connected = world.import(&[line(1, &[1, 2, 5]), bottom(5)]);
        assert_eq!(connected.ids[&(Way, 1)], before[&(Way, 1)]);
        // The other ID leads to the climb that now has the point.
        assert!(world.links[&((Node, 5), before[&(Node, 5)].clone())]);
        assert!(!world.links[&((Node, 5), before[&(Way, 1)].clone())]);
        assert_eq!(world.import(&apart).ids, before);
    }

    #[test]
    fn a_restored_object_has_its_old_id() {
        let mut world = World::default();
        let before = world.import(&[bottom(1), bottom(2)]).ids;
        world.import(&[bottom(2)]);
        assert_eq!(world.import(&[bottom(1), bottom(2)]).ids, before);
    }

    #[test]
    fn a_climb_that_is_drawn_again_without_a_shared_point_is_new() {
        let mut world = World::default();
        let old = world.import(&[named("A", bottom(1))]).ids;
        let new = world.import(&[named("A", bottom(2))]).ids;
        assert_ne!(old[&(Node, 1)], new[&(Node, 2)]);
    }

    #[test]
    fn the_ids_stay_with_the_points_if_their_names_are_swapped() {
        let mut world = World::default();
        let before = world.import(&[named("A", bottom(1)), named("B", bottom(2))]);
        let after = world.import(&[named("B", bottom(1)), named("A", bottom(2))]);
        assert_eq!(before.ids, after.ids);
    }

    // ---------- More cases ----------

    #[test]
    fn a_new_line_takes_the_id_of_the_old_line_and_not_of_the_point() {
        let mut world = World::default();
        let before = world.import(&[bottom(1), line(1, &[2, 3])]).ids;
        world.import(&[bottom(1), line(1, &[1, 2, 3])]);
        let replaced = world.import(&[bottom(1), line(2, &[1, 2, 3])]).ids;
        // The ID of the point is older and lower.
        assert_eq!(replaced[&(Way, 2)], before[&(Way, 1)]);

        // The same with a relation, whose ID is not the one of a pitch.
        let mut world = World::default();
        let pitch = line(1, &[1, 2]);
        let before = world.import(&[relation(1, &[2]), line(2, &[5, 6]), pitch.clone()]);
        world.import(&[relation(1, &[1]), pitch.clone()]);
        let replaced = world.import(&[relation(2, &[1]), pitch]).ids;
        assert_eq!(replaced[&(Relation, 2)], before.ids[&(Relation, 1)]);
    }

    #[test]
    fn several_ids_give_the_lowest() {
        let mut world = World::default();
        let before = world.import(&[bottom(1), bottom(2)]).ids;
        let joined = world.import(&[bottom(1), bottom(2), line(1, &[2, 1])]).ids;
        let lowest = before.values().min().unwrap();
        assert_eq!(joined[&(Way, 1)], *lowest);
    }

    #[test]
    fn a_climb_that_becomes_an_area_gets_a_new_id() {
        let mut world = World::default();
        let climb = world.import(&[bottom(1)]).ids[&(Node, 1)].clone();
        let area = world.import(&[element((Node, 1), "crag")]);
        assert_eq!(area.plan.assigned, [Assigned::New]);
        assert_eq!(area.plan.without_object, std::slice::from_ref(&climb));
        assert!(!world.links.contains_key(&((Node, 1), climb)));
    }

    #[test]
    fn a_part_takes_the_id_if_the_main_object_becomes_an_area() {
        let mut world = World::default();
        let id = world.import(&[bottom(1)]).ids[&(Node, 1)].clone();
        world.import(&[bottom(1), line(1, &[1, 2])]);
        let area = element((Way, 1), "crag");
        let after = world.import(&[bottom(1), area.clone()]);
        assert_eq!(after.ids[&(Node, 1)], id);
        assert_ne!(after.ids[&(Way, 1)], id);
        assert!(after.plan.without_object.is_empty());

        // The same with a relation and its pitches.
        let mut world = World::default();
        let pitches = [line(1, &[1, 2]), line(2, &[2, 3])];
        let with = |climbing| [&pitches[..], &[retagged(relation(1, &[1, 2]), climbing)]].concat();
        let id = world.import(&with("route")).ids[&(Relation, 1)].clone();
        assert_eq!(world.import(&with("crag")).ids[&(Way, 1)], id);
    }

    #[test]
    fn a_climb_from_the_top_of_a_deleted_one_is_new() {
        let climb = [line(1, &[1, 9]), top(9)];
        let mut world = World::default();
        let old = world.import(&climb).ids[&(Way, 1)].clone();
        let new = world.clone().import(&[bottom(9)]);
        assert_eq!(new.plan.assigned, [Assigned::New]);
        // Also if the new climb has a line.
        let new = world.import(&[line(2, &[9, 10]), bottom(9)]);
        assert_eq!(new.plan.assigned, [Assigned::New]);
        // The deleted climb still has its ID if it returns.
        assert_eq!(world.import(&climb).ids[&(Way, 1)], old);
    }

    #[test]
    fn an_object_that_is_neither_missing_nor_in_the_answer_keeps_its_id() {
        let mut world = World::default();
        let pitches = [line(1, &[1, 2]), line(2, &[2, 3])];
        let all = [&pitches[..], &[relation(1, &[1, 2])]].concat();
        let before = world.import(&all).ids;
        // The answer has no position for the relation, but its pitches.
        let without = world.import_once(&pitches, &[(Relation, 1)]);
        assert_eq!(without.plan.assigned, [Assigned::New, Assigned::New]);
        assert_eq!(world.import(&all).ids, before);
    }

    // ---------- Random imports ----------

    const SEQUENCES: usize = 2_500;
    const ANSWERS: usize = 4;

    /// The SplitMix64 generator. The fixed start value makes a failure repeatable.
    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: u64) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) % limit
        }

        fn pick<'a>(&mut self, values: &[&'a str]) -> &'a str {
            values[self.below(values.len() as u64) as usize]
        }

        /// Few objects and names, so that they meet often.
        fn answer(&mut self) -> Vec<OsmElement> {
            let mut elements = Vec::new();
            for (kind, count) in [(Node, 5), (Way, 4), (Relation, 3)] {
                for id in 1..=count {
                    if self.below(4) == 0 {
                        continue;
                    }
                    elements.push(self.object(kind, id));
                }
            }
            elements
        }

        fn object(&mut self, kind: OsmKind, id: u64) -> OsmElement {
            let climbing = match kind {
                Node => self.pick(&["route_bottom", "route_bottom", "route_top", "crag"]),
                Way | Relation => self.pick(&["route", "route", "route", "crag"]),
            };
            let mut object = element((kind, id), climbing);
            // About 0, 220 and 440 m to the north.
            object.latitude += self.below(3) as f64 * 0.002;
            let name = self.pick(&["", "", "A", "B"]);
            if !name.is_empty() {
                object = named(name, object);
            }
            for _ in 0..self.below(4) {
                match kind {
                    Node => {}
                    Way => object.nodes.push(1 + self.below(5)),
                    Relation => {
                        let member = if self.below(4) == 0 { Node } else { Way };
                        object.members.push((member, 1 + self.below(4)));
                    }
                }
            }
            object
        }
    }

    #[test]
    fn random_imports_are_stable() {
        let mut random = Random(20_261_224);
        let (mut kept, mut taken_over, mut new) = (0, 0, 0);
        for _ in 0..SEQUENCES {
            let mut world = World::default();
            for _ in 0..ANSWERS {
                // `import` and `import_once` check the rules.
                for assigned in world.import(&random.answer()).plan.assigned {
                    match assigned {
                        Assigned::Kept(_) => kept += 1,
                        Assigned::TakenOver(_) => taken_over += 1,
                        Assigned::New => new += 1,
                    }
                }
            }
        }
        // The answers must reach every case often.
        assert!(kept.min(taken_over).min(new) > 1_000);
    }
}
