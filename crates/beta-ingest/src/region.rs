//! The regions that can be imported.

/// The boxes of two regions must not overlap.
pub const REGIONS: [Region; 1] = [Region {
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
}];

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
}
