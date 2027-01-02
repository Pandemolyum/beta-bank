//! The area tree, and the paths in it.

use beta_core::osm_join::What;
use uuid::Uuid;

use crate::map::Parents;

/// More paths than this are not sent.
const MAX_PATHS: usize = 10;

/// A climb or an area directly in an area.
#[derive(Clone, Debug, PartialEq)]
pub struct Child {
    pub id: Uuid,
    pub what: What,
    pub wall_order: Option<i64>,
    pub is_placed: bool,
}

/// Those of one kind.
pub fn child_ids(children: &[Child], what: What) -> impl Iterator<Item = Uuid> {
    let children = children.iter().filter(move |child| child.what == what);
    children.map(|child| child.id)
}

/// An area in a path. `is_placed` is that of its link to the area before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub id: Uuid,
    pub is_placed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Above {
    /// `None` without a tree link.
    pub is_placed: Option<bool>,
    /// From the top down to the direct parent.
    pub paths: Vec<Vec<Step>>,
}

/// The lowest parent is first, and an empty one is last, as in PostgreSQL. The order decides
/// which paths are kept, and which link says if an area is placed.
pub(crate) fn parent_order(parent: Option<Uuid>) -> (bool, Option<Uuid>) {
    (parent.is_none(), parent)
}

/// The paths above an ID. `links` are those of the ID and of every area above it: a child,
/// its parent, and `is_placed`, in any order.
pub fn above(id: Uuid, links: Vec<(Uuid, Option<Uuid>, bool)>) -> Above {
    let mut by_child = Parents::new();
    for (child, parent, is_placed) in links {
        // Each at its place, because sorting would make the WASM package 26 KB larger. There
        // are only a few parents.
        let parents = by_child.entry(child).or_default();
        let is_after =
            |(other, _): &(Option<Uuid>, bool)| parent_order(*other) > parent_order(parent);
        let place = parents.iter().position(is_after);
        parents.insert(place.unwrap_or(parents.len()), (parent, is_placed));
    }
    let links = by_child;
    let mut paths = Vec::new();
    let own = links.get(&id).map_or(&[][..], Vec::as_slice);
    for parent in own.iter().filter_map(|(parent, _)| *parent) {
        walk(&links, parent, &mut vec![id], &mut Vec::new(), &mut paths);
    }
    Above {
        is_placed: own.first().map(|(_, is_placed)| *is_placed),
        paths,
    }
}

/// Adds every path that goes through `area` and then `below`, which has the steps
/// from the bottom up. `visited` has the same areas, and the start.
fn walk(
    links: &Parents,
    area: Uuid,
    visited: &mut Vec<Uuid>,
    below: &mut Vec<Step>,
    paths: &mut Vec<Vec<Step>>,
) {
    if visited.contains(&area) {
        return;
    }
    visited.push(area);
    for (parent, is_placed) in links.get(&area).into_iter().flatten() {
        if paths.len() == MAX_PATHS {
            break;
        }
        below.push(Step {
            id: area,
            is_placed: *is_placed,
        });
        match parent {
            Some(parent) => walk(links, *parent, visited, below, paths),
            None => paths.push(below.iter().rev().cloned().collect()),
        }
        below.pop();
    }
    visited.pop();
}
