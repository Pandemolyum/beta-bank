//! The regions that can be imported.

/// The boxes of two regions must not overlap.
pub const REGIONS: [Region; 2] = [
    // Red River Gorge stays the first one: the tests use REGIONS[0].
    Region {
        name: "red-river-gorge",
        south: 37.5,
        west: -83.95,
        north: 38.0,
        east: -83.4,
        openbeta_path: &[
            // USA, Kentucky, Red River Gorge
            "1db1e8ba-a40e-587c-88a4-64f5ea814b8e",
            "8677a1b5-08b9-5ce8-b15f-0653205bbc48",
            "78da26bc-cd94-5ac8-8e1c-815f7f30a28b",
        ],
    },
    Region {
        name: "falls-of-lana",
        south: 43.89,
        west: -73.09,
        north: 43.92,
        east: -73.04,
        openbeta_path: &[
            // USA, Vermont, 2. Central Vermont, Lake Dunmore/Falls of Lana
            "1db1e8ba-a40e-587c-88a4-64f5ea814b8e",
            "f0144402-e84e-5e32-88ee-648033ed0e77",
            "4b266931-f754-5834-9d11-813d23362a3e",
            "db550d35-0ffd-5fd4-8b27-a8e0907e8d79",
        ],
    },
];

/// How far the map reaches beyond the box of a region, in degrees, so that the drive to
/// the crags and the surroundings are on it. About 11 km to the north and south.
const MAP_MARGIN: f64 = 0.1;

/// The box of a map file, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapBox {
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub name: &'static str,
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
    /// UUIDs in OpenBeta, from the country to the region.
    pub openbeta_path: &'static [&'static str],
}

impl Region {
    pub fn find(name: &str) -> Option<&'static Region> {
        REGIONS.iter().find(|region| region.name == name)
    }

    /// The box with a margin.
    pub fn map_box(&self) -> MapBox {
        MapBox {
            south: self.south - MAP_MARGIN,
            west: self.west - MAP_MARGIN,
            north: self.north + MAP_MARGIN,
            east: self.east + MAP_MARGIN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: &Region, b: &Region) -> bool {
        a.south <= b.north && b.south <= a.north && a.west <= b.east && b.west <= a.east
    }

    #[test]
    fn a_map_has_a_margin() {
        let found = REGIONS[0].map_box();
        let found = [found.south, found.west, found.north, found.east];
        for (value, expected) in found.into_iter().zip([37.4, -84.05, 38.1, -83.3]) {
            assert!((value - expected).abs() < 1e-9, "{value} {expected}");
        }
    }

    #[test]
    fn no_two_boxes_overlap() {
        for (index, region) in REGIONS.iter().enumerate() {
            assert!(region.south < region.north && region.west < region.east);
            for other in &REGIONS[index + 1..] {
                assert!(!overlap(region, other), "{} {}", region.name, other.name);
            }
        }
        let [region, _] = &REGIONS;
        let beside = Region {
            west: region.east - 0.1,
            east: region.east + 0.1,
            ..region.clone()
        };
        assert!(overlap(region, &beside));
    }
}
