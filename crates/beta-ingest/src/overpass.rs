//! Fetches and reads OSM objects from the Overpass API.

use std::collections::BTreeMap;
use std::thread::sleep;
use std::time::Duration;

use beta_core::osm_join::{OsmElement, OsmId};
use beta_core::source::OsmKind;
use serde::Deserialize;

use crate::Error;
use crate::report::escape;

pub const URL: &str = "https://overpass-api.de/api/interpreter";

/// The waiting time before each new try.
pub const DELAYS: [Duration; 3] = [
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

const TIMEOUT: Duration = Duration::from_secs(120);

/// Red River Gorge has 921 KB. A larger answer needs another source.
const MAX_ANSWER_BYTES: u64 = 200_000_000;

const MAX_ERROR_CHARS: usize = 1_000;

/// The boxes of two regions must not overlap.
pub const REGIONS: [Region; 1] = [Region {
    name: "red-river-gorge",
    south: 37.5,
    west: -83.95,
    north: 38.0,
    east: -83.4,
}];

#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub name: &'static str,
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
}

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

impl Region {
    pub fn find(name: &str) -> Option<&'static Region> {
        REGIONS.iter().find(|region| region.name == name)
    }

    fn query(&self) -> String {
        let Region {
            south,
            west,
            north,
            east,
            ..
        } = self;
        format!(
            "[out:json][timeout:90][bbox:{south},{west},{north},{east}];\n\
             nwr[\"climbing\"~\"^(area|crag|boulder|route|route_bottom|route_top)$\"];\n\
             out meta center;"
        )
    }
}

/// Sends one query, and tries it again after each of the `delays` if the server
/// has a temporary error.
pub fn fetch(region: &Region, url: &str, delays: &[Duration]) -> Result<String, Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent(concat!("beta-bank-ingest/", env!("CARGO_PKG_VERSION")))
        // An error can then show the server's text.
        .http_status_as_error(false)
        .build()
        .into();
    let query = region.query();
    let mut delays = delays.iter();
    loop {
        let (error, is_temporary) = match request(&agent, url, &query) {
            Ok((200, text)) => return Ok(text),
            Ok((status, text)) => {
                let text: String = text.trim().chars().take(MAX_ERROR_CHARS).collect();
                (
                    format!("Overpass answered with HTTP {status}: {}", escape(&text)).into(),
                    matches!(status, 429 | 502 | 503 | 504),
                )
            }
            Err(error) => {
                let is_temporary = matches!(
                    error,
                    ureq::Error::Io(_)
                        | ureq::Error::Timeout(_)
                        | ureq::Error::ConnectionFailed
                        | ureq::Error::HostNotFound
                );
                (Error::from(error), is_temporary)
            }
        };
        match delays.next() {
            Some(delay) if is_temporary => {
                eprintln!("{error}\nTrying again in {} seconds.", delay.as_secs());
                sleep(*delay);
            }
            _ => return Err(error),
        }
    }
}

fn request(agent: &ureq::Agent, url: &str, query: &str) -> Result<(u16, String), ureq::Error> {
    let mut response = agent.post(url).send_form([("data", query)])?;
    let status = response.status().as_u16();
    let body = response.body_mut().with_config().limit(MAX_ANSWER_BYTES);
    Ok((status, body.read_to_string()?))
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
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::{JoinHandle, spawn};

    use super::*;

    /// Answers one request with each status, and returns the requests.
    fn server(statuses: &'static [u16]) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let requests = spawn(move || {
            statuses
                .iter()
                .map(|status| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut request = Vec::new();
                    // The query ends with `out meta center;`, encoded for a form.
                    while !request.ends_with(b"center%3B") {
                        let mut buffer = [0; 1024];
                        let length = stream.read(&mut buffer).unwrap();
                        assert!(length > 0, "the request ended early");
                        request.extend_from_slice(&buffer[..length]);
                    }
                    let body = format!("text for {status}");
                    write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                    String::from_utf8(request).unwrap()
                })
                .collect()
        });
        (url, requests)
    }

    fn fetch_from(statuses: &'static [u16]) -> (Result<String, String>, Vec<String>) {
        let (url, requests) = server(statuses);
        let result = fetch(&REGIONS[0], &url, &[Duration::ZERO; 3]);
        let result = result.map_err(|error| error.to_string());
        (result, requests.join().unwrap())
    }

    #[test]
    fn a_temporary_error_is_tried_again() {
        let (result, requests) = fetch_from(&[502, 200]);
        assert_eq!(result.unwrap(), "text for 200");
        assert_eq!(requests.len(), 2);
        let request = requests[0].to_lowercase();
        assert!(request.starts_with("post / "), "{request}");
        assert!(
            request.contains("user-agent: beta-bank-ingest/"),
            "{request}"
        );
    }

    #[test]
    fn a_lasting_error_shows_the_text_of_the_server() {
        // The server stops after these requests, so one more would also fail.
        let (result, requests) = fetch_from(&[502, 502, 502, 502]);
        let error = result.unwrap_err();
        assert!(error.contains("502: text for 502"), "{error}");
        assert_eq!(requests.len(), 4);

        let error = fetch_from(&[400]).0.unwrap_err();
        assert!(error.contains("400: text for 400"), "{error}");
    }

    #[test]
    fn the_query_has_the_box_of_the_region() {
        let query = REGIONS[0].query();
        assert!(query.contains("[bbox:37.5,-83.95,38,-83.4]"), "{query}");
    }
}
