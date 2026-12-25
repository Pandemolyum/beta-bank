//! Reads the stored area tree.

use std::collections::BTreeMap;

use beta_core::osm_join::What;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::Error;
use crate::object::read_what;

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

/// The parents of each area, and if it is placed there. The lowest parent is first.
type Links = BTreeMap<Uuid, Vec<(Option<Uuid>, bool)>>;

/// The areas and climbs directly in an area, or those with nothing above them.
pub async fn children(db: &mut PgConnection, parent: Option<Uuid>) -> Result<Vec<Child>, Error> {
    // `IS NOT DISTINCT FROM` would need only one query, but can't use the index.
    let query = match parent {
        Some(parent) => sqlx::query_as(
            "SELECT t.child, c.what, t.wall_order, t.is_placed
             FROM tree_link t JOIN climbing_id c ON c.id = t.child
             WHERE t.parent = $1 ORDER BY t.child",
        )
        .bind(parent),
        None => sqlx::query_as(
            "SELECT t.child, c.what, t.wall_order, t.is_placed
             FROM tree_link t JOIN climbing_id c ON c.id = t.child
             WHERE t.parent IS NULL ORDER BY t.child",
        ),
    };
    let rows: Vec<(Uuid, String, Option<i64>, bool)> = query.fetch_all(db).await?;
    let children = rows.into_iter().map(|(id, what, wall_order, is_placed)| {
        Ok(Child {
            id,
            what: read_what(&what)?,
            wall_order,
            is_placed,
        })
    });
    children.collect()
}

pub async fn above(db: &mut PgConnection, id: Uuid) -> Result<Above, Error> {
    // `UNION` without `ALL` also ends a loop.
    let rows: Vec<(Uuid, Option<Uuid>, bool)> = sqlx::query_as(
        "WITH RECURSIVE above (child, parent, is_placed) AS (
             SELECT child, parent, is_placed FROM tree_link WHERE child = $1
             UNION
             SELECT l.child, l.parent, l.is_placed
             FROM above JOIN tree_link l ON l.child = above.parent
         )
         SELECT child, parent, is_placed FROM above ORDER BY child, parent",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let mut links = Links::new();
    for (child, parent, is_placed) in rows {
        links.entry(child).or_default().push((parent, is_placed));
    }
    let mut paths = Vec::new();
    let own = links.get(&id).map_or(&[][..], Vec::as_slice);
    for parent in own.iter().filter_map(|(parent, _)| *parent) {
        walk(&links, parent, &mut vec![id], &mut Vec::new(), &mut paths);
    }
    Ok(Above {
        is_placed: own.first().map(|(_, is_placed)| *is_placed),
        paths,
    })
}

/// Adds every path that goes through `area` and then `below`, which has the steps
/// from the bottom up. `visited` has the same areas, and the start.
fn walk(
    links: &Links,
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
