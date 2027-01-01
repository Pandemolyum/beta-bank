//! The map files, and which areas are points on the map.
//!
//! The design is in `docs/designs/phase-2c-map-view.md`.

use serde::{Deserialize, Serialize};

use crate::format::is_sha256;

const ENDING: &str = ".pmtiles";

/// A map file, in the answer of `/v1/map` and in a pack.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MapRow {
    pub name: String,
    pub bytes: u32,
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
    /// Of the OSM data in it.
    pub data_time: String,
}

/// A region in lower case, 14 digits, and 64 hexadecimal digits in lower case, with `_`
/// between them, and `.pmtiles` at the end. A region has only letters, digits and `-`.
pub fn is_map_name(name: &str) -> bool {
    let Some(name) = name.strip_suffix(ENDING) else {
        return false;
    };
    let mut parts = name.split('_');
    let (Some(region), Some(time), Some(digits), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let in_region = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-');
    !region.is_empty()
        && region.bytes().all(in_region)
        && time.len() == 14
        && time.bytes().all(|byte| byte.is_ascii_digit())
        && is_sha256(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_name_can_not_lead_out_of_its_folder() {
        let digits = "0123456789abcdef".repeat(4);
        let time = "20270101040000";
        for region in ["red-river-gorge", "x", "area-51"] {
            let name = format!("{region}_{time}_{digits}.pmtiles");
            assert!(is_map_name(&name), "{name}");
        }
        for name in [
            format!("../x_{time}_{digits}.pmtiles"),
            format!("x/../y_{time}_{digits}.pmtiles"),
            format!("X_{time}_{digits}.pmtiles"),
            format!("x_{time}_{}.pmtiles", digits.to_uppercase()),
            format!("x_{time}_{}.pmtiles", &digits[1..]),
            format!("x_{time}_{digits}0.pmtiles"),
            format!("x_{}_{digits}.pmtiles", &time[1..]),
            format!("x_2027-01-01T04_{digits}.pmtiles"),
            format!("_{time}_{digits}.pmtiles"),
            format!("{time}_{digits}.pmtiles"),
            format!("a_b_{time}_{digits}.pmtiles"),
            format!("x_{time}_{digits}.jpg"),
            format!("x_{time}_{digits}.pmtiles.part"),
            format!("x_{time}_{digits}"),
            String::new(),
        ] {
            assert!(!is_map_name(&name), "{name}");
        }
    }
}
