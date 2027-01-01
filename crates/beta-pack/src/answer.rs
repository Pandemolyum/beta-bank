//! Makes the answers of the API. The server and the reader of packs both call these
//! functions, and only find the objects in different ways.

use std::collections::BTreeMap;

use beta_core::area::Area;
use beta_core::osm_join::What;
use beta_core::route::Route;
use beta_core::tree::list_key;
use uuid::Uuid;

use crate::collect::to_map;
pub use crate::json::Answer;
use crate::json::{self, AreaEntry, AreaJson, Content, PhotoJson, RouteEntry, RouteJson};
use crate::map::{CragEntry, MapRow};
use crate::object::Loaded;
use crate::photo::LoadedPhoto;
use crate::tree::{Above, Child};

/// How many climbs an area that is not placed is listed with.
const FIRST_CLIMBS: usize = 3;

/// What the page of an area needs. The reader and the server fill it.
pub struct AreaParts {
    pub id: Uuid,
    pub above: Above,
    pub children: Vec<Child>,
    /// The area itself, those above it and those directly in it.
    pub areas: BTreeMap<Uuid, Loaded<Area>>,
    pub climb_counts: BTreeMap<Uuid, i64>,
    /// The children of the areas from [`areas_with_first_climbs`].
    pub in_areas: BTreeMap<Uuid, Vec<Child>>,
    /// The climbs of all these lists.
    pub routes: Vec<Loaded<Route>>,
    pub photos: Photos,
}

/// The areas that are not placed and have climbs. They are listed with their first climbs,
/// because their names repeat.
pub fn areas_with_first_climbs(
    children: &[Child],
    climb_counts: &BTreeMap<Uuid, i64>,
) -> Vec<Uuid> {
    // An area without climbs is not in `climb_counts`.
    let areas = children.iter().filter(|child| {
        child.what == What::Area && !child.is_placed && climb_counts.contains_key(&child.id)
    });
    areas.map(|child| child.id).collect()
}

/// The answer of `/v1/areas`. Only the server needs it.
pub fn areas<'a>(
    start: Option<Uuid>,
    children: &[Child],
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
    climb_counts: &BTreeMap<Uuid, i64>,
) -> Answer<'a> {
    Answer::new(Content::Areas {
        start: start.map(|id| id.to_string()),
        areas: area_entries(children, areas, climb_counts, &BTreeMap::new()),
    })
}

/// `None` if the area itself is not in `areas`.
pub fn area(parts: &AreaParts) -> Option<Answer<'_>> {
    let AreaParts {
        id,
        above,
        children,
        areas,
        climb_counts,
        in_areas,
        routes,
        photos,
    } = parts;
    let first_climbs = in_areas
        .iter()
        .map(|(id, children)| (*id, first_names(children, routes)));
    let first_climbs = to_map(first_climbs);
    let loaded = areas.get(id)?;
    let area = AreaJson {
        id: loaded.item.id(),
        name: loaded.item.name(),
        other_names: loaded.item.other_names(),
        is_placed: above.is_placed,
        paths: json::paths(above, areas),
        records: json::area_records(loaded),
        areas: area_entries(children, areas, climb_counts, &first_climbs),
        routes: route_entries(children, routes),
        photos: photos.json(),
    };
    Some(Answer::new(Content::Area { area }))
}

pub fn route<'a>(
    route: &'a Loaded<Route>,
    above: &Above,
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
    photos: &'a Photos,
) -> Answer<'a> {
    let route = RouteJson {
        id: route.item.id(),
        name: route.item.name(),
        other_names: route.item.other_names(),
        is_placed: above.is_placed,
        paths: json::paths(above, areas),
        grades: json::grades(&route.item),
        grades_conflict: route.item.grades_conflict(),
        may_be_closed: route.item.may_be_closed(),
        records: json::route_records(route),
        photos: photos.json(),
    };
    Answer::new(Content::Route { route })
}

/// `None` if no climb has a line on it.
pub fn photo(photos: &Photos) -> Option<Answer<'_>> {
    let mut photos = photos.json().into_iter();
    let photo = photos.find(|photo| !photo.lines.is_empty())?;
    Some(Answer::new(Content::Photo { photo }))
}

/// The answer of `/v1/map`. Only the server needs it.
pub fn map<'a>(crags: Vec<CragEntry<'a>>, maps: &'a [MapRow]) -> Answer<'a> {
    Answer::new(Content::Map { crags, maps })
}

/// The files on which these climbs have a line, each once. A climb whose objects are all
/// gone has none.
pub fn files<'a>(routes: impl Iterator<Item = &'a Loaded<Route>>) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    let routes = routes.filter(|route| route.missing_since.is_empty());
    for file in routes.flat_map(|route| route.item.photos()) {
        if !files.iter().any(|other| other == file) {
            files.push(file.to_string());
        }
    }
    files
}

/// Photos with all climbs on them.
pub struct Photos {
    /// The order of the answer.
    files: Vec<String>,
    photos: BTreeMap<String, LoadedPhoto>,
    climbs_on: BTreeMap<String, Vec<Uuid>>,
    climbs: BTreeMap<String, Loaded<Route>>,
}

impl Photos {
    /// `climbs` are those in `climbs_on`. Leaves out climbs that are gone.
    pub fn new(
        files: Vec<String>,
        photos: BTreeMap<String, LoadedPhoto>,
        climbs_on: BTreeMap<String, Vec<Uuid>>,
        climbs: Vec<Loaded<Route>>,
    ) -> Photos {
        let climbs = climbs.into_iter();
        Photos {
            files,
            photos,
            climbs_on,
            climbs: to_map(
                climbs
                    .filter(|climb| climb.missing_since.is_empty())
                    .map(|climb| (climb.item.id().to_string(), climb)),
            ),
        }
    }

    /// Photos that can't be shown are left out.
    fn json(&self) -> Vec<PhotoJson<'_>> {
        let photos = self.files.iter().filter_map(|file| {
            let climbs = self.climbs_on.get(file).into_iter().flatten();
            let climbs = climbs.filter_map(|id| self.climbs.get(&id.to_string()));
            Some(json::photo(file, self.photos.get(file)?, climbs))
        });
        photos.collect()
    }
}

/// The areas among `children`, in the order of a list.
fn area_entries<'a>(
    children: &[Child],
    areas: &'a BTreeMap<Uuid, Loaded<Area>>,
    counts: &BTreeMap<Uuid, i64>,
    first_climbs: &BTreeMap<Uuid, Vec<&'a str>>,
) -> Vec<AreaEntry<'a>> {
    let children = children.iter().filter(|child| child.what == What::Area);
    let mut found: Vec<(&Child, &Area)> = children
        .filter_map(|child| Some((child, &areas.get(&child.id)?.item)))
        .collect();
    found.sort_by_cached_key(|(child, area)| {
        list_key(child.is_placed, child.wall_order, area.name(), area.id())
    });
    let found = found.into_iter();
    found
        .map(|(child, area)| {
            let count = counts.get(&child.id).copied().unwrap_or_default();
            let first_climbs = first_climbs.get(&child.id).cloned().unwrap_or_default();
            json::area_entry(child.is_placed, area, count, first_climbs)
        })
        .collect()
}

/// The climbs among `children`, in the order of a list.
fn route_entries<'a>(children: &[Child], routes: &'a [Loaded<Route>]) -> Vec<RouteEntry<'a>> {
    let found = sorted_routes(children, routes).into_iter();
    found
        .map(|(child, route)| json::route_entry(child, &route.item))
        .collect()
}

/// The climbs directly in an area, in the order of its list.
pub fn sorted_routes<'a, 'c>(
    children: &'c [Child],
    routes: &'a [Loaded<Route>],
) -> Vec<(&'c Child, &'a Loaded<Route>)> {
    let by_id = to_map(children.iter().map(|child| (child.id.to_string(), child)));
    let mut found: Vec<(&Child, &Loaded<Route>)> = routes
        .iter()
        .filter_map(|route| Some((*by_id.get(route.item.id())?, route)))
        .collect();
    found.sort_by_cached_key(|(child, route)| {
        let route = &route.item;
        list_key(child.is_placed, child.wall_order, route.name(), route.id())
    });
    found
}

/// The names of the first climbs in the list of an area. Climbs without a name are
/// skipped.
fn first_names<'a>(children: &[Child], routes: &'a [Loaded<Route>]) -> Vec<&'a str> {
    let entries = route_entries(children, routes).into_iter();
    let names = entries.filter_map(|entry| entry.climb.name);
    names.take(FIRST_CLIMBS).collect()
}
