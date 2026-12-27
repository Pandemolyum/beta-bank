//! Reads the OSM objects of a region from the Overpass API.

use std::collections::BTreeMap;

use beta_core::osm_join::{OsmElement, OsmId};
use beta_core::source::OsmKind;
use serde::Deserialize;

use crate::Error;
use crate::http::{Server, USER_AGENT};
use crate::region::Region;
use crate::report::escape;

pub const SERVER: Server = Server {
    name: "Overpass",
    url: "https://overpass-api.de/api/interpreter",
    user_agent: USER_AGENT,
};

/// The names and IDs of mappers are left out on purpose.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// `osm3s.timestamp_osm_base`, UTC.
    pub data_time: String,
    pub elements: BTreeMap<OsmId, OsmElement>,
    /// What the tables need, but the join does not.
    pub details: BTreeMap<OsmId, Details>,
    pub without_position: Vec<OsmId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Details {
    pub edited_at: String,
    /// For a relation, one role for each member.
    pub roles: Vec<String>,
}

pub fn query(region: &Region) -> String {
    let Region {
        south,
        west,
        north,
        east,
        ..
    } = region;
    format!(
        "[out:json][timeout:90][bbox:{south},{west},{north},{east}];\n\
         nwr[\"climbing\"~\"^(area|crag|boulder|route|route_bottom|route_top)$\"];\n\
         out meta center;"
    )
}

#[derive(Deserialize)]
struct RawAnswer {
    remark: Option<String>,
    osm3s: Option<RawHeader>,
    #[serde(default)]
    elements: Vec<RawElement>,
}

#[derive(Deserialize)]
struct RawHeader {
    timestamp_osm_base: Option<String>,
}

#[derive(Deserialize)]
struct RawElement {
    #[serde(rename = "type")]
    kind: RawKind,
    id: u64,
    version: u32,
    timestamp: String,
    lat: Option<f64>,
    lon: Option<f64>,
    center: Option<RawPosition>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
    #[serde(default)]
    nodes: Vec<u64>,
    #[serde(default)]
    members: Vec<RawMember>,
}

#[derive(Deserialize)]
struct RawPosition {
    lat: f64,
    lon: f64,
}

#[derive(Deserialize)]
struct RawMember {
    #[serde(rename = "type")]
    kind: RawKind,
    #[serde(rename = "ref")]
    id: u64,
    role: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RawKind {
    Node,
    Way,
    Relation,
}

impl From<RawKind> for OsmKind {
    fn from(kind: RawKind) -> OsmKind {
        match kind {
            RawKind::Node => OsmKind::Node,
            RawKind::Way => OsmKind::Way,
            RawKind::Relation => OsmKind::Relation,
        }
    }
}

/// Fails if the answer was cut off or has no objects. Overpass answers with
/// HTTP 200 also if it ran out of time or memory, and then adds a `remark`.
pub fn read(text: &str) -> Result<Answer, Error> {
    let raw: RawAnswer = serde_json::from_str(text)
        .map_err(|error| format!("the answer is not complete JSON from Overpass: {error}"))?;
    if let Some(remark) = raw.remark {
        return Err(format!("the answer was cut off: {}", escape(&remark)).into());
    }
    let data_time = raw
        .osm3s
        .and_then(|header| header.timestamp_osm_base)
        .filter(|time| !time.is_empty())
        .ok_or("the answer does not say how old its data is")?;

    let mut answer = Answer {
        data_time,
        elements: BTreeMap::new(),
        details: BTreeMap::new(),
        without_position: Vec::new(),
    };
    for raw in raw.elements {
        let id: OsmId = (raw.kind.into(), raw.id);
        let own_position = raw.lat.zip(raw.lon);
        let Some((latitude, longitude)) = own_position.or(raw.center.map(|c| (c.lat, c.lon)))
        else {
            answer.without_position.push(id);
            continue;
        };
        let (members, roles) = raw
            .members
            .into_iter()
            .map(|member| ((member.kind.into(), member.id), member.role))
            .unzip();
        answer.elements.insert(
            id,
            OsmElement {
                kind: id.0,
                id: id.1,
                version: raw.version,
                latitude,
                longitude,
                tags: raw.tags,
                nodes: raw.nodes,
                members,
            },
        );
        let edited_at = raw.timestamp;
        answer.details.insert(id, Details { edited_at, roles });
    }
    if answer.elements.is_empty() {
        return Err("the answer has no objects with a position".into());
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::REGIONS;

    #[test]
    fn the_query_has_the_box_of_the_region() {
        let query = query(&REGIONS[0]);
        assert!(query.contains("[bbox:37.5,-83.95,38,-83.4]"), "{query}");
    }
}
