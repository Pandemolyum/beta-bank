//! Loads objects from `fixtures/`, and makes others up.

// Each test file uses only a part of this module.
#![allow(dead_code)]

use std::collections::BTreeMap;

use beta_core::openbeta::OpenBetaObject;
use beta_core::osm_join::{OsmElement, OsmId};
use beta_core::source::OsmKind::{self, Node, Relation, Way};
use serde_json::Value;

pub type Elements = BTreeMap<OsmId, OsmElement>;

// ---------- OSM ----------

/// Loads only these objects, because the files also contain others.
pub fn osm_elements(files: &[&str], ids: &[OsmId]) -> Elements {
    let elements = files.iter().flat_map(|file| all_osm_elements(file));
    let elements: Elements = elements.filter(|(id, _)| ids.contains(id)).collect();
    assert_eq!(elements.len(), ids.len(), "an object is not in the files");
    elements
}

pub fn all_osm_elements(file: &str) -> Elements {
    let answer: Value = serde_json::from_str(file).unwrap();
    all(answer["elements"].as_array().unwrap().iter().map(element))
}

fn element(json: &Value) -> OsmElement {
    let position = json.get("center").unwrap_or(json);
    let list = |key: &str| json[key].as_array().cloned().unwrap_or_default();
    OsmElement {
        kind: kind(&json["type"]),
        id: json["id"].as_u64().unwrap(),
        version: json["version"].as_u64().unwrap() as u32,
        latitude: position["lat"].as_f64().unwrap(),
        longitude: position["lon"].as_f64().unwrap(),
        tags: json["tags"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_string()))
            .collect(),
        nodes: list("nodes").iter().map(|n| n.as_u64().unwrap()).collect(),
        members: list("members")
            .iter()
            .map(|m| (kind(&m["type"]), m["ref"].as_u64().unwrap()))
            .collect(),
    }
}

fn kind(json: &Value) -> OsmKind {
    match json.as_str().unwrap() {
        "node" => Node,
        "way" => Way,
        "relation" => Relation,
        other => panic!("unknown type {other}"),
    }
}

/// An empty name means no `name` tag.
pub fn made_up(id: OsmId, climbing: &str, name: &str) -> OsmElement {
    let mut tags = BTreeMap::from([("climbing".to_string(), climbing.to_string())]);
    if !name.is_empty() {
        tags.insert("name".to_string(), name.to_string());
    }
    OsmElement {
        kind: id.0,
        id: id.1,
        version: 1,
        latitude: 37.7,
        longitude: -83.7,
        tags,
        nodes: Vec::new(),
        members: Vec::new(),
    }
}

pub fn point(id: u64, name: &str) -> OsmElement {
    made_up((Node, id), "route_bottom", name)
}

pub fn line(id: u64, climbing: &str, name: &str, nodes: &[u64]) -> OsmElement {
    OsmElement {
        nodes: nodes.to_vec(),
        ..made_up((Way, id), climbing, name)
    }
}

pub fn relation(id: u64, climbing: &str, name: &str, members: &[OsmId]) -> OsmElement {
    OsmElement {
        members: members.to_vec(),
        ..made_up((Relation, id), climbing, name)
    }
}

/// Moves an object to the north.
pub fn north(metres: f64, element: OsmElement) -> OsmElement {
    OsmElement {
        latitude: element.latitude + (metres / 6_371_000.0).to_degrees(),
        ..element
    }
}

pub fn all(elements: impl IntoIterator<Item = OsmElement>) -> Elements {
    elements.into_iter().map(|e| (e.id(), e)).collect()
}

// ---------- OpenBeta ----------

pub fn openbeta_climbs(file: &str) -> Vec<OpenBetaObject> {
    objects(file, "climbs", |json| json["parent"].get("uuid").cloned())
}

/// The ancestors of an area end with the area itself.
pub fn openbeta_areas(file: &str) -> Vec<OpenBetaObject> {
    objects(file, "areas", |json| {
        let ancestors = json["ancestors"].as_array().unwrap();
        ancestors.iter().rev().nth(1).cloned()
    })
}

fn objects(
    file: &str,
    list: &str,
    parent: impl Fn(&Value) -> Option<Value>,
) -> Vec<OpenBetaObject> {
    let file: Value = serde_json::from_str(file).unwrap();
    let objects = file[list].as_array().unwrap().iter();
    objects
        .map(|json| openbeta_object(json, parent(json).as_ref()))
        .collect()
}

fn openbeta_object(json: &Value, parent: Option<&Value>) -> OpenBetaObject {
    let mut fields = BTreeMap::new();
    flatten("", json, &mut fields);
    OpenBetaObject {
        uuid: json["uuid"].as_str().unwrap().to_string(),
        parent: parent.map(as_text),
        latitude: json["metadata"]["lat"].as_f64(),
        longitude: json["metadata"]["lng"].as_f64(),
        fields,
    }
}

/// At the position of [`made_up`].
pub fn object(uuid: &str, key: &str, name: &str, parent: &str) -> OpenBetaObject {
    OpenBetaObject {
        uuid: uuid.to_string(),
        parent: Some(parent.to_string()),
        latitude: Some(37.7),
        longitude: Some(-83.7),
        fields: BTreeMap::from([(key.to_string(), name.to_string())]),
    }
}

pub fn crag(uuid: &str, name: &str) -> OpenBetaObject {
    object(uuid, "areaName", name, "region")
}

pub fn climb(uuid: &str, name: &str, crag: &str) -> OpenBetaObject {
    object(uuid, "name", name, crag)
}

/// A text as it is, and any other value as JSON.
pub fn as_text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

/// Joins the names inside an object with a dot, and leaves out `null`.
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
        value => {
            fields.insert(prefix.to_string(), as_text(value));
        }
    }
}
