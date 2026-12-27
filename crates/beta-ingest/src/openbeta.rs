//! Reads the climbs and areas of a region from the OpenBeta API.

use std::collections::{BTreeMap, BTreeSet};

use beta_core::openbeta::OpenBetaObject;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::Error;
use crate::http::{Server, USER_AGENT};
use crate::region::Region;
use crate::report::escape;

pub const SERVER: Server = Server {
    name: "OpenBeta",
    url: "https://api.openbeta.io",
    user_agent: USER_AGENT,
};

/// `parent` must not be in the query: inside `bulkAreas`, the API answers with an
/// error and an empty value for every climb. The names of OpenBeta users are not
/// requested.
const FIELDS: &str = "{
    ...area
    totalClimbs
    children { uuid }
    climbs {
      uuid name fa length boltsCount safety
      grades { yds vscale french font uiaa ewbank brazilianCrux wi }
      type { trad sport bouldering deepwatersolo alpine snow ice mixed aid tr }
      metadata { lat lng leftRightIndex }
      content { description location protection }
      pitches { id }
    }
  }
}
fragment area on Area {
  uuid areaName ancestors
  metadata { leaf isBoulder isDestination lat lng leftRightIndex }
  content { description }
}";

#[derive(Clone, Debug, PartialEq)]
pub struct OpenBetaAnswer {
    /// When the answer was requested, in seconds since 1970.
    pub fetched_at: u64,
    /// The areas above the region, from the country on.
    pub above: Vec<OpenBetaObject>,
    pub areas: Vec<OpenBetaObject>,
    pub climbs: Vec<OpenBetaObject>,
    /// What the region says about itself.
    pub total_climbs: u64,
    /// Areas whose `totalClimbs` disagrees.
    pub other_totals: Vec<OtherTotal>,
}

/// `counted` includes the climbs of all areas inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherTotal {
    pub area: String,
    pub stated: u64,
    pub counted: u64,
}

/// The saved answer. The answer is a text, so that one that is not JSON can be
/// saved too.
#[derive(Deserialize)]
struct SavedFile {
    fetched_at: u64,
    answer: String,
}

#[derive(Deserialize)]
struct RawAnswer {
    errors: Option<Vec<RawError>>,
    data: Option<RawData>,
}

#[derive(Deserialize)]
struct RawError {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct RawData {
    #[serde(rename = "bulkAreas")]
    areas: Option<Vec<Map<String, Value>>>,
    #[serde(flatten)]
    above: Map<String, Value>,
}

#[derive(Deserialize)]
struct RawChild {
    uuid: String,
}

struct Area {
    object: OpenBetaObject,
    /// They end with the area itself.
    ancestors: Vec<String>,
}

pub fn query(region: &Region) -> String {
    let path = region.openbeta_path;
    let above = path.iter().rev().skip(1).rev().enumerate();
    let above: String = above
        .map(|(index, uuid)| format!("  above{index}: area(uuid: \"{uuid}\") {{ ...area }}\n"))
        .collect();
    let path: Vec<String> = path.iter().map(|uuid| format!("\"{uuid}\"")).collect();
    let path = path.join(", ");
    format!("{{\n{above}  bulkAreas(ancestors: [{path}]) {FIELDS}")
}

/// The text of the saved file.
pub fn wrap(fetched_at: u64, answer: &str) -> String {
    json!({ "fetched_at": fetched_at, "answer": answer }).to_string()
}

/// Reads the text of the saved file. Fails if the answer has errors, or does not
/// contain the whole region. OpenBeta answers with HTTP 200 also if it has errors.
pub fn read(file: &str, region: &Region) -> Result<OpenBetaAnswer, Error> {
    let file: SavedFile = serde_json::from_str(file)
        .map_err(|error| format!("this is not a saved answer from OpenBeta: {error}"))?;
    let raw: RawAnswer = serde_json::from_str(&file.answer)
        .map_err(|error| format!("the answer is not complete JSON from OpenBeta: {error}"))?;
    let errors = raw.errors.unwrap_or_default();
    if let Some(first) = errors.first() {
        let (count, message) = (errors.len(), escape(&first.message));
        return Err(format!("the answer has {count} errors. The first one: {message}").into());
    }
    let mut data = raw.data.ok_or("the answer has no data")?;
    let raw_areas = data.areas.ok_or("the answer has no bulkAreas")?;

    let mut above = Vec::new();
    for index in 0..region.openbeta_path.len().saturating_sub(1) {
        let Some(Value::Object(area)) = data.above.remove(&format!("above{index}")) else {
            return Err("an area above the region is not in the answer".into());
        };
        let area = read_area(area)?;
        check_path(&area, &region.openbeta_path[..=index])?;
        above.push(area.object);
    }

    let mut areas: BTreeMap<String, Area> = BTreeMap::new();
    let mut order = Vec::new();
    let mut children = Vec::new();
    let mut stated = Vec::new();
    let mut climbs = Vec::new();
    let mut counted: BTreeMap<String, u64> = BTreeMap::new();
    for mut raw in raw_areas {
        let inside: Option<Vec<RawChild>> = take(&mut raw, "children")?;
        let raw_climbs: Option<Vec<Map<String, Value>>> = take(&mut raw, "climbs")?;
        let total: u64 = take(&mut raw, "totalClimbs")?;
        let area = read_area(raw)?;
        let uuid = area.object.uuid.clone();
        children.extend(inside.into_iter().flatten().map(|c| (uuid.clone(), c.uuid)));
        let raw_climbs = raw_climbs.unwrap_or_default();
        for ancestor in &area.ancestors {
            *counted.entry(ancestor.clone()).or_default() += u64::try_from(raw_climbs.len())?;
        }
        for climb in raw_climbs {
            climbs.push(object(climb, Some(uuid.clone()))?);
        }
        stated.push((uuid.clone(), total));
        order.push(uuid.clone());
        if areas.insert(uuid.clone(), area).is_some() {
            return Err(format!("two areas have the UUID {}", escape(&uuid)).into());
        }
    }

    let region_uuid = region.openbeta_path.last().copied().unwrap_or_default();
    let region_area = areas
        .get(region_uuid)
        .ok_or("the region is not in the answer")?;
    check_path(region_area, region.openbeta_path)?;
    for (area, child) in &children {
        if !areas.contains_key(child) {
            return Err(incomplete(area, "names a child", child));
        }
    }
    for (uuid, area) in &areas {
        let parent = area.object.parent.as_deref().unwrap_or("none");
        if uuid != region_uuid && !areas.contains_key(parent) {
            return Err(incomplete(uuid, "has a parent", parent));
        }
    }
    let mut seen = BTreeSet::new();
    if let Some(climb) = climbs.iter().find(|climb| !seen.insert(&climb.uuid)) {
        return Err(format!("two climbs have the UUID {}", escape(&climb.uuid)).into());
    }
    if climbs.is_empty() {
        return Err("the answer has no climbs".into());
    }

    let mut total_climbs = 0;
    let mut other_totals = Vec::new();
    for (area, stated) in stated {
        let counted = counted.get(&area).copied().unwrap_or_default();
        if area == region_uuid {
            total_climbs = stated;
        }
        if stated != counted {
            other_totals.push(OtherTotal {
                area,
                stated,
                counted,
            });
        }
    }
    let areas = order
        .iter()
        .filter_map(|uuid| areas.remove(uuid))
        .map(|area| area.object)
        .collect();
    Ok(OpenBetaAnswer {
        fetched_at: file.fetched_at,
        above,
        areas,
        climbs,
        total_climbs,
        other_totals,
    })
}

fn check_path(area: &Area, path: &[&str]) -> Result<(), Error> {
    if area.ancestors == path {
        return Ok(());
    }
    Err(format!(
        "the area {} has moved in OpenBeta. Expected the path {}, found {}",
        escape(&area.object.uuid),
        path.join(" > "),
        escape(&area.ancestors.join(" > "))
    )
    .into())
}

fn incomplete(area: &str, what: &str, other: &str) -> Error {
    let (area, other) = (escape(area), escape(other));
    format!("the area {area} {what} that is not in the answer: {other}").into()
}

fn read_area(mut raw: Map<String, Value>) -> Result<Area, Error> {
    let ancestors: Vec<String> = take(&mut raw, "ancestors")?;
    let parent = ancestors.iter().rev().nth(1).cloned();
    Ok(Area {
        object: object(raw, parent)?,
        ancestors,
    })
}

/// Removes a value that is not one of the stored fields.
fn take<T: DeserializeOwned>(raw: &mut Map<String, Value>, key: &str) -> Result<T, Error> {
    let value = raw.remove(key).unwrap_or(Value::Null);
    serde_json::from_value(value)
        .map_err(|error| format!("an area has a wrong value for {key}: {error}").into())
}

fn object(raw: Map<String, Value>, parent: Option<String>) -> Result<OpenBetaObject, Error> {
    let raw = Value::Object(raw);
    let uuid = raw["uuid"].as_str().ok_or("an object has no UUID")?;
    let mut fields = BTreeMap::new();
    flatten("", &raw, &mut fields);
    Ok(OpenBetaObject {
        uuid: uuid.to_string(),
        parent,
        latitude: raw["metadata"]["lat"].as_f64(),
        longitude: raw["metadata"]["lng"].as_f64(),
        fields,
    })
}

/// Joins the names inside an object with a dot, and leaves out `null`. A list is
/// kept as JSON. The character U+0000 is removed, because PostgreSQL can't store it.
fn flatten(prefix: &str, value: &Value, fields: &mut BTreeMap<String, String>) {
    match value {
        Value::Null => {}
        Value::Object(object) => {
            for (key, value) in object {
                let key = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(&key, value, fields);
            }
        }
        Value::String(text) => {
            fields.insert(prefix.to_string(), text.replace('\0', ""));
        }
        value => {
            fields.insert(prefix.to_string(), value.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::REGIONS;

    #[test]
    fn the_query_has_the_path_of_the_region() {
        let query = query(&REGIONS[0]);
        let [usa, kentucky, gorge] = REGIONS[0].openbeta_path else {
            panic!("another path");
        };
        for text in [
            format!("above0: area(uuid: \"{usa}\") {{ ...area }}"),
            format!("above1: area(uuid: \"{kentucky}\") {{ ...area }}"),
            format!("bulkAreas(ancestors: [\"{usa}\", \"{kentucky}\", \"{gorge}\"]) {{"),
        ] {
            assert!(query.contains(&text), "{query}");
        }
        // `parent` gives errors, and the others are names of users and photos.
        for text in ["above2", "parent", "authorMetadata", "media"] {
            assert!(!query.contains(text), "{text} is in {query}");
        }
        assert_eq!(query.matches('{').count(), query.matches('}').count());
    }
}
