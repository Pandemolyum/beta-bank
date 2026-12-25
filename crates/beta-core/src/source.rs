//! Where a record comes from.

use std::collections::BTreeMap;
use std::fmt;

/// One object of one source. Its text form is `osm/node/7123582791`,
/// `openbeta/climb/<uuid>`, `commons/<file name>` or `user/<id>`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Osm(OsmKind, u64),
    OpenBeta(OpenBetaKind, String),
    /// The file name without `File:`, see [`crate::photo::file_name`].
    Commons(String),
    /// The ID of one contribution, not of an account.
    User(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OsmKind {
    Node,
    Way,
    Relation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpenBetaKind {
    Climb,
    Area,
}

/// The source of every value in a record.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceInfo {
    pub source: Source,
    /// OSM: the version of the object. Commons: the upload time.
    pub version: Option<String>,
    /// An SPDX ID for OSM and OpenBeta, and the name that Commons gives for a
    /// photo. The same license can have two texts, such as `CC0-1.0` and `CC0`.
    pub license: String,
    /// UTC, such as `2026-12-14T09:30:00Z`, given by the caller.
    pub synced_at: String,
    /// The data as the source wrote it. The fields of a record are read from
    /// it, and can be read again if a parser improves.
    pub original: BTreeMap<String, String>,
}

impl Source {
    /// Reads the text form. `None` for any other text.
    pub fn parse(text: &str) -> Option<Source> {
        let (start, rest) = text.split_once('/')?;
        let source = match start {
            "osm" => {
                let (kind, id) = rest.split_once('/')?;
                let kind = match kind {
                    "node" => OsmKind::Node,
                    "way" => OsmKind::Way,
                    "relation" => OsmKind::Relation,
                    _ => return None,
                };
                Source::Osm(kind, id.parse().ok()?)
            }
            "openbeta" => {
                let (kind, uuid) = rest.split_once('/')?;
                let kind = match kind {
                    "climb" => OpenBetaKind::Climb,
                    "area" => OpenBetaKind::Area,
                    _ => return None,
                };
                Source::OpenBeta(kind, uuid.to_string())
            }
            "commons" => Source::Commons(rest.to_string()),
            "user" => Source::User(rest.to_string()),
            _ => return None,
        };
        // Leaves out other ways to write a number, such as `+1`, and empty IDs.
        (source.to_string() == text && !text.ends_with('/')).then_some(source)
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Source::Osm(OsmKind::Node, id) => write!(f, "osm/node/{id}"),
            Source::Osm(OsmKind::Way, id) => write!(f, "osm/way/{id}"),
            Source::Osm(OsmKind::Relation, id) => write!(f, "osm/relation/{id}"),
            Source::OpenBeta(OpenBetaKind::Climb, uuid) => write!(f, "openbeta/climb/{uuid}"),
            Source::OpenBeta(OpenBetaKind::Area, uuid) => write!(f, "openbeta/area/{uuid}"),
            Source::Commons(name) => write!(f, "commons/{name}"),
            Source::User(id) => write!(f, "user/{id}"),
        }
    }
}

/// What routes and areas need to manage their records in the same way.
pub(crate) trait Record {
    fn source(&self) -> &Source;
}

/// Replaces the record with the same source, or adds it at the end.
pub(crate) fn set_record<R: Record>(records: &mut Vec<R>, record: R) {
    match records.iter_mut().find(|r| r.source() == record.source()) {
        Some(old) => *old = record,
        None => records.push(record),
    }
}

pub(crate) fn remove_record<R: Record>(records: &mut Vec<R>, source: &Source) -> Option<R> {
    let index = records.iter().position(|r| r.source() == source)?;
    Some(records.remove(index))
}

pub(crate) fn has_local_edits<R: Record>(records: &[R]) -> bool {
    records
        .iter()
        .any(|r| matches!(r.source(), Source::User(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_has_a_text_form() {
        let sources = [
            (Source::Osm(OsmKind::Node, 1), "osm/node/1"),
            (Source::Osm(OsmKind::Way, 2), "osm/way/2"),
            (Source::Osm(OsmKind::Relation, 3), "osm/relation/3"),
            (
                Source::OpenBeta(OpenBetaKind::Climb, "a-b".into()),
                "openbeta/climb/a-b",
            ),
            (
                Source::OpenBeta(OpenBetaKind::Area, "c-d".into()),
                "openbeta/area/c-d",
            ),
            (
                Source::Commons("El Krakonoš.jpg".into()),
                "commons/El Krakonoš.jpg",
            ),
            (Source::User("x".into()), "user/x"),
        ];
        for (source, text) in sources {
            assert_eq!(source.to_string(), text);
            assert_eq!(Source::parse(text), Some(source));
        }
        for text in [
            "",
            "osm",
            "osm/1",
            "osm/node/",
            "osm/node/x",
            "osm/node/+1",
            "osm/node/01",
            "osm/node/1/2",
            "osm/other/1",
            "openbeta/climb/",
            "openbeta/crag/a-b",
            "commons/",
            "user/",
            "other/1",
        ] {
            assert_eq!(Source::parse(text), None, "{text:?}");
        }
    }
}
