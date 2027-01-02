//! Reads the stored area tree.

use std::collections::BTreeMap;

use beta_core::osm_join::What;
use beta_pack::map::{Children, Parents};
pub use beta_pack::tree::{Above, Child, Step};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::Error;
use crate::object::read_what;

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

/// How many climbs are in each area directly in `parent`, at any depth. An area
/// without climbs is not in the map.
pub async fn climb_counts(
    db: &mut PgConnection,
    parent: Option<Uuid>,
) -> Result<BTreeMap<Uuid, i64>, Error> {
    // `UNION` without `ALL` ends a loop, and counts a climb in two areas once. There
    // are two queries for the same reason as in `children`.
    let query = match parent {
        Some(parent) => sqlx::query_as(
            "WITH RECURSIVE below (top, id) AS (
                 SELECT t.child, t.child
                 FROM tree_link t JOIN climbing_id a ON a.id = t.child
                 WHERE t.parent = $1 AND a.what = 'area'
                 UNION
                 SELECT b.top, t.child FROM below b JOIN tree_link t ON t.parent = b.id
             )
             SELECT b.top, count(*) FROM below b JOIN climbing_id c ON c.id = b.id
             WHERE c.what = 'route' GROUP BY b.top",
        )
        .bind(parent),
        None => sqlx::query_as(
            "WITH RECURSIVE below (top, id) AS (
                 SELECT t.child, t.child
                 FROM tree_link t JOIN climbing_id a ON a.id = t.child
                 WHERE t.parent IS NULL AND a.what = 'area'
                 UNION
                 SELECT b.top, t.child FROM below b JOIN tree_link t ON t.parent = b.id
             )
             SELECT b.top, count(*) FROM below b JOIN climbing_id c ON c.id = b.id
             WHERE c.what = 'route' GROUP BY b.top",
        ),
    };
    let rows: Vec<(Uuid, i64)> = query.fetch_all(db).await?;
    Ok(rows.into_iter().collect())
}

/// A child, its kind, its parent, the order along the wall, and if it is placed.
type Link = (Uuid, String, Option<Uuid>, Option<i64>, bool);

/// All links, from above and from below.
pub async fn whole_tree(db: &mut PgConnection) -> Result<(Children, Parents), Error> {
    let rows: Vec<Link> = sqlx::query_as(
        "SELECT t.child, c.what, t.parent, t.wall_order, t.is_placed
         FROM tree_link t JOIN climbing_id c ON c.id = t.child ORDER BY t.child",
    )
    .fetch_all(db)
    .await?;
    let (mut children, mut parents) = (Children::new(), Parents::new());
    for (id, what, parent, wall_order, is_placed) in rows {
        parents.entry(id).or_default().push((parent, is_placed));
        if let Some(parent) = parent {
            children.entry(parent).or_default().push(Child {
                id,
                what: read_what(&what)?,
                wall_order,
                is_placed,
            });
        }
    }
    Ok((children, parents))
}

/// The area that the app opens first. Goes down from the top while there is exactly
/// one area and no climb.
pub async fn start(db: &mut PgConnection) -> Result<Option<Uuid>, Error> {
    // The last one is the area that we are in.
    let mut visited: Vec<Uuid> = Vec::new();
    loop {
        let area = visited.last().copied();
        match children(db, area).await?.as_slice() {
            [child] if child.what == What::Area && !visited.contains(&child.id) => {
                visited.push(child.id);
            }
            _ => return Ok(area),
        }
    }
}

pub async fn above(db: &mut PgConnection, id: Uuid) -> Result<Above, Error> {
    // `UNION` without `ALL` also ends a loop.
    let links = sqlx::query_as(
        "WITH RECURSIVE above (child, parent, is_placed) AS (
             SELECT child, parent, is_placed FROM tree_link WHERE child = $1
             UNION
             SELECT l.child, l.parent, l.is_placed
             FROM above JOIN tree_link l ON l.child = above.parent
         )
         SELECT child, parent, is_placed FROM above",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    Ok(beta_pack::tree::above(id, links))
}
