//! Checks the lists in `fixtures/expected/` in the native build.
//! `app/wasm-tests/` checks the same lists in the WASM build.

use beta_core::grade::{Grade, System};
use beta_core::length::{Covers, Length, Unit};
use beta_core::topo::{Marker, TopoPath, distance};
use serde_json::Value;

fn entries(json: &str) -> Vec<Value> {
    let entries: Vec<Value> = serde_json::from_str(json).unwrap();
    assert!(!entries.is_empty());
    entries
}

fn text(entry: &Value) -> &str {
    entry["text"].as_str().unwrap()
}

fn is_unreadable(entry: &Value) -> bool {
    entry["unreadable"] == true
}

#[test]
fn grades() {
    for entry in entries(include_str!("../../../fixtures/expected/grades.json")) {
        let system = System::from_name(entry["system"].as_str().unwrap());
        let grade = Grade::read(system, text(&entry));
        assert_eq!(grade.rows().is_none(), is_unreadable(&entry), "{entry}");
        if is_unreadable(&entry) {
            continue;
        }
        assert_eq!(
            grade.uncertain(),
            entry["uncertain"].as_bool().unwrap(),
            "{entry}"
        );
        for (target, expected) in entry["convert"].as_object().unwrap() {
            let range = grade.convert(&System::from_name(target));
            let range = range.map_or(Value::Null, |(low, high)| Value::from(vec![low, high]));
            assert_eq!(&range, expected, "to {target}: {entry}");
        }
    }
}

#[test]
fn lengths() {
    for entry in entries(include_str!("../../../fixtures/expected/lengths.json")) {
        let length = Length::read(text(&entry), Covers::NotStated);
        assert_eq!(length.metres.is_none(), is_unreadable(&entry), "{entry}");
        if let Some(metres) = length.metres {
            let expected = entry["metres"].as_f64().unwrap();
            assert!((metres - expected).abs() < 0.000_001, "{metres}: {entry}");
            assert_eq!(
                length.unit.is_some(),
                entry["unit_stated"].as_bool().unwrap(),
                "{entry}"
            );
            for name in ["m", "ft"] {
                let expected = &entry["convert"][name];
                assert!(expected.is_number() || expected.is_null(), "{entry}");
                let converted = length.convert(Unit::from_name(name).unwrap());
                assert_eq!(converted, expected.as_f64(), "to {name}: {entry}");
            }
        }
    }
}

#[test]
fn topo_lines() {
    for entry in entries(include_str!("../../../fixtures/expected/topo-lines.json")) {
        let path = TopoPath::parse(text(&entry));
        assert_eq!(path.is_none(), is_unreadable(&entry), "{entry}");
        let Some(mut path) = path else { continue };
        assert_eq!(path.encode(), text(&entry));

        let expected = entry["points"].as_array().unwrap();
        assert_eq!(path.points().len(), expected.len(), "{entry}");
        for (point, expected) in path.points().iter().zip(expected) {
            assert_eq!(point.x.number(), expected["x"].as_f64().unwrap(), "{entry}");
            assert_eq!(point.y.number(), expected["y"].as_f64().unwrap(), "{entry}");
            let marker = point.marker.as_ref().map_or("", Marker::as_str);
            assert_eq!(marker, expected["marker"].as_str().unwrap(), "{entry}");
            assert_eq!(
                point.dotted_after,
                expected["dotted"].as_bool().unwrap(),
                "{entry}"
            );
        }

        if let Some(step) = entry.get("move") {
            let index = step["index"].as_u64().unwrap() as usize;
            assert!(path.move_point(
                index,
                step["x"].as_f64().unwrap(),
                step["y"].as_f64().unwrap()
            ));
            assert_eq!(path.encode(), step["result"].as_str().unwrap());
        }
    }
}

#[test]
fn line_distances() {
    let pair = |value: &Value| (value[0].as_f64().unwrap(), value[1].as_f64().unwrap());
    for entry in entries(include_str!(
        "../../../fixtures/expected/line-distances.json"
    )) {
        let points = entry["points"].as_array().unwrap().iter();
        let points: Vec<(f64, f64)> = points.map(pair).collect();
        let found = distance(&points, pair(&entry["at"]), pair(&entry["size"]));
        let expected = entry["distance"].as_f64();
        assert_eq!(found.is_some(), expected.is_some(), "{entry}");
        let difference = found.unwrap_or(0.0) - expected.unwrap_or(0.0);
        assert!(difference.abs() < 0.000_001, "{found:?}: {entry}");
    }
}
