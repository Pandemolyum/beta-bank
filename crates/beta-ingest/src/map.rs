//! Cuts the map of a region out of a Protomaps build, and keeps it as a file.
//!
//! A file is named after its region, the time of its data and its content, so it never
//! changes. The design is in `docs/designs/phase-2c-map-view.md`.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;
use sqlx::PgPool;

use crate::Error;
use crate::copies::{sha256, write};
use crate::http::{Server, USER_AGENT};
use crate::region::{MapBox, Region};

/// Above this, a phone may not be able to read the file as a whole.
const MAX_BYTES: u64 = 25_000_000;

/// The list of all builds.
pub const SERVER: Server = Server {
    name: "Protomaps",
    url: "https://build-metadata.protomaps.dev/builds.json",
    user_agent: USER_AGENT,
};
const BUILDS: &str = "https://build.protomaps.com/";
/// The style in the app needs this version of the tiles.
const VERSION: &str = "4.";

const MAX_ZOOM: u32 = 15;
/// The tool rounds the box to 7 digits. In degrees.
const BOX_TOLERANCE: f64 = 0.000_001_5;
/// In the metadata of a build.
const DATA_TIME: &str = "planetiler:osm:osmosisreplicationtime";

/// What `pmtiles show` says about a file, and the build that it is from.
#[derive(Clone, Debug, PartialEq)]
pub struct MapInfo {
    pub area: MapBox,
    /// Of the OSM data, such as `2027-01-01T04:00:00Z`.
    pub data_time: String,
    pub build: String,
}

/// What [`store`] did.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub name: String,
    pub bytes: u64,
    /// False if the region already had exactly this file.
    pub is_new: bool,
}

#[derive(Deserialize)]
struct Build {
    key: String,
    version: String,
}

#[derive(Deserialize)]
struct Header {
    tile_type: String,
    minzoom: u32,
    maxzoom: u32,
    /// West, south, east and north.
    bounds: [f64; 4],
}

/// The newest build with version 4, from the text of `builds.json`, such as
/// `20270101.pmtiles`.
pub fn newest_build(builds: &str) -> Result<String, Error> {
    let builds: Vec<Build> = serde_json::from_str(builds)
        .map_err(|error| format!("can't read the list of builds of Protomaps: {error}"))?;
    let builds = builds.into_iter();
    let fitting =
        builds.filter(|build| build.version.starts_with(VERSION) && is_build_name(&build.key));
    // The name is the date.
    let newest = fitting.map(|build| build.key).max();
    Ok(newest.ok_or_else(|| {
        format!("Protomaps has no build with version {VERSION}x, which the style in the app needs")
    })?)
}

/// The name becomes a part of an address.
fn is_build_name(key: &str) -> bool {
    key.strip_suffix(".pmtiles")
        .is_some_and(|date| date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()))
}

/// From the answers of `show --header-json` and `show --metadata`. Fails if these are not
/// vector tiles with zoom 0 to 15 and the box of this region.
pub fn read_info(
    header: &str,
    metadata: &str,
    region: &Region,
    build: &str,
) -> Result<MapInfo, Error> {
    let Header {
        tile_type,
        minzoom,
        maxzoom,
        bounds: [west, south, east, north],
    } = serde_json::from_str(header)
        .map_err(|error| format!("can't read the header of the map file: {error}"))?;
    if tile_type != "mvt" {
        return Err(format!("the map has tiles of type {tile_type:?}, not vector tiles").into());
    }
    if (minzoom, maxzoom) != (0, MAX_ZOOM) {
        return Err(format!("the map has zoom {minzoom} to {maxzoom}, not 0 to {MAX_ZOOM}").into());
    }
    let found = MapBox {
        south,
        west,
        north,
        east,
    };
    let expected = region.map_box();
    let sides = [
        (south, expected.south),
        (west, expected.west),
        (north, expected.north),
        (east, expected.east),
    ];
    let fits = |(found, expected): (f64, f64)| (found - expected).abs() <= BOX_TOLERANCE;
    if !sides.into_iter().all(fits) {
        let (found, expected) = (bbox(found), bbox(expected));
        return Err(format!("the map has the box {found}, not {expected}").into());
    }
    let metadata: serde_json::Value = serde_json::from_str(metadata)
        .map_err(|error| format!("can't read the metadata of the map file: {error}"))?;
    let data_time = metadata[DATA_TIME].as_str().unwrap_or_default();
    if time_digits(data_time).is_none() {
        return Err(format!("the map does not say the time of its data: {data_time:?}").into());
    }
    Ok(MapInfo {
        area: found,
        data_time: data_time.to_string(),
        build: build.to_string(),
    })
}

/// The 14 digits of a time such as `2027-01-01T04:00:00Z`. `None` for any other text.
fn time_digits(time: &str) -> Option<String> {
    let pattern = "0000-00-00T00:00:00Z";
    let fits = |(byte, expected): (u8, u8)| match expected {
        b'0' => byte.is_ascii_digit(),
        _ => byte == expected,
    };
    let is_time = time.len() == pattern.len() && time.bytes().zip(pattern.bytes()).all(fits);
    is_time.then(|| time.chars().filter(char::is_ascii_digit).collect())
}

/// As the tool wants it: west, south, east and north.
fn bbox(
    MapBox {
        south,
        west,
        north,
        east,
    }: MapBox,
) -> String {
    format!("{west:.6},{south:.6},{east:.6},{north:.6}")
}

/// A file that was cut out and checked. It is deleted at the end, also after an error.
pub struct Cut {
    pub file: PathBuf,
}

impl Drop for Cut {
    fn drop(&mut self) {
        // If this fails, the next import overwrites the file.
        let _ = fs::remove_file(&self.file);
    }
}

/// Cuts the region out of the build, into `<region>.part` in the folder, and checks the
/// result. `image` is the Docker image of the tool.
pub fn cut(
    image: &str,
    region: &Region,
    build: &str,
    folder: &Path,
) -> Result<(Cut, MapInfo), Error> {
    fs::create_dir_all(folder)
        .map_err(|error| format!("can't create {}: {error}", folder.display()))?;
    let name = format!("{}.part", region.name);
    let cut = Cut {
        file: folder.join(&name),
    };
    // What an interrupted import left.
    if cut.file.exists() {
        fs::remove_file(&cut.file)
            .map_err(|error| format!("can't delete {}: {error}", cut.file.display()))?;
    }
    let inside = format!("/out/{name}");
    let tool = Tool { image, folder };
    let bbox = format!("--bbox={}", bbox(region.map_box()));
    let source = format!("{BUILDS}{build}");
    tool.run(&["extract", &source, &inside, &bbox], Stdio::inherit())?;
    check_size(&cut.file)?;
    tool.run(&["verify", &inside], Stdio::inherit())?;
    let header = tool.run(&["show", &inside, "--header-json"], Stdio::piped())?;
    let metadata = tool.run(&["show", &inside, "--metadata"], Stdio::piped())?;
    let info = read_info(&header, &metadata, region, build)?;
    Ok((cut, info))
}

/// Fails if the file is too large for a phone.
pub fn check_size(file: &Path) -> Result<(), Error> {
    let bytes = fs::metadata(file)
        .map_err(|error| format!("can't read {}: {error}", file.display()))?
        .len();
    if bytes > MAX_BYTES {
        return Err(format!(
            "the map has {bytes} bytes, and a phone can read at most {MAX_BYTES}. \
             The region needs a smaller box"
        )
        .into());
    }
    Ok(())
}

struct Tool<'a> {
    image: &'a str,
    /// The tool sees it as `/out`.
    folder: &'a Path,
}

impl Tool<'_> {
    /// Returns what the tool printed, if `output` is piped. Its messages go to the terminal.
    fn run(&self, arguments: &[&str], output: Stdio) -> Result<String, Error> {
        let mut volume = OsString::from(self.folder);
        volume.push(":/out");
        let result = Command::new("docker")
            .args(["run", "--rm", "--volume"])
            .arg(volume)
            .arg(self.image)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(Stdio::inherit())
            .output()
            .map_err(|error| format!("can't run docker: {error}"))?;
        let name = arguments.first().copied().unwrap_or_default();
        if !result.status.success() {
            return Err(format!(
                "pmtiles {name} failed ({}). Is Docker running?",
                result.status
            )
            .into());
        }
        Ok(String::from_utf8(result.stdout)?)
    }
}

/// Copies the file into the folder under its name, and writes the row. The file comes first,
/// so a row never names a file that was not complete.
pub async fn store(
    pool: &PgPool,
    region: &Region,
    file: &Path,
    info: &MapInfo,
    folder: &Path,
) -> Result<Stored, Error> {
    let content =
        fs::read(file).map_err(|error| format!("can't read {}: {error}", file.display()))?;
    let time = time_digits(&info.data_time)
        .ok_or_else(|| format!("{:?} is not a time", info.data_time))?;
    let name = format!("{}_{time}_{}.pmtiles", region.name, sha256(&content));
    write(folder, &name, &content)?;
    let result = sqlx::query(
        "INSERT INTO map_file (region, name, bytes, south, west, north, east, data_time, build)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::timestamptz, $9)
         ON CONFLICT (region) DO UPDATE SET
             name = EXCLUDED.name, bytes = EXCLUDED.bytes,
             south = EXCLUDED.south, west = EXCLUDED.west,
             north = EXCLUDED.north, east = EXCLUDED.east,
             data_time = EXCLUDED.data_time, build = EXCLUDED.build, imported_at = now()
         WHERE map_file.name <> EXCLUDED.name",
    )
    .bind(region.name)
    .bind(&name)
    .bind(i32::try_from(content.len())?)
    .bind(info.area.south)
    .bind(info.area.west)
    .bind(info.area.north)
    .bind(info.area.east)
    .bind(&info.data_time)
    .bind(&info.build)
    .execute(pool)
    .await?;
    Ok(Stored {
        name,
        bytes: content.len() as u64,
        is_new: result.rows_affected() > 0,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::region::REGIONS;

    #[test]
    fn the_newest_build_has_version_4() {
        let build = |key: &str, version: &str| json!({ "key": key, "size": 1, "version": version });
        let builds = json!([
            build("20261230.pmtiles", "4.9.0"),
            build("20261231.pmtiles", "4.15.2"),
            build("20270101.pmtiles", "5.0.0"),
            build("20240101.pmtiles", "4.0.0"),
            build("../20270101.pmtiles", "4.15.2"),
        ]);
        assert_eq!(
            newest_build(&builds.to_string()).unwrap(),
            "20261231.pmtiles"
        );
        let error = |text: &str| newest_build(text).unwrap_err().to_string();
        let newer = json!([build("20270101.pmtiles", "5.0.0")]).to_string();
        for text in [&newer, "[]"] {
            assert!(error(text).contains("no build with version 4"), "{text}");
        }
        for text in ["<html>", "{}", r#"[{"name": "x"}]"#] {
            assert!(error(text).contains("list of builds"), "{text}");
        }
    }

    /// As the tool prints it for Red River Gorge.
    fn header() -> Value {
        json!({
            "tile_compression": "gzip", "tile_type": "mvt", "minzoom": 0, "maxzoom": 15,
            "bounds": [-84.05, 37.4, -83.3000001, 38.0999999], "center": [-83.675, 37.75, 0]
        })
    }

    const TIME: &str = "2027-01-01T04:00:00Z";

    fn read(header: &Value, metadata: &Value) -> Result<MapInfo, String> {
        let (header, metadata) = (header.to_string(), metadata.to_string());
        read_info(&header, &metadata, &REGIONS[0], "20270101.pmtiles")
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_map_must_be_as_expected() {
        let metadata = json!({ DATA_TIME: TIME, "version": "4.15.2" });
        let expected = MapInfo {
            area: MapBox {
                south: 37.4,
                west: -84.05,
                north: 38.099_999_9,
                east: -83.300_000_1,
            },
            data_time: TIME.to_string(),
            build: "20270101.pmtiles".to_string(),
        };
        assert_eq!(read(&header(), &metadata), Ok(expected));

        for (key, value, problem) in [
            ("tile_type", json!("png"), "not vector tiles"),
            ("minzoom", json!(12), "zoom 12 to 15"),
            ("maxzoom", json!(14), "zoom 0 to 14"),
            ("bounds", json!([-84.05, 37.4, -83.3, 38.0]), "the box"),
            ("bounds", json!([-84.05]), "the header"),
        ] {
            let mut header = header();
            header[key] = value;
            let error = read(&header, &metadata).unwrap_err();
            assert!(error.contains(problem), "{error}");
        }
        for metadata in [
            json!({}),
            json!({ DATA_TIME: "2027-01-01" }),
            json!({ DATA_TIME: "2027-01-01T04:00:00+01:00" }),
            json!({ DATA_TIME: 20270101 }),
        ] {
            let error = read(&header(), &metadata).unwrap_err();
            assert!(error.contains("time of its data"), "{error}");
        }
    }

    #[test]
    fn a_region_becomes_a_box_for_the_tool() {
        let text = bbox(REGIONS[0].map_box());
        assert_eq!(text, "-84.050000,37.400000,-83.300000,38.100000");
    }
}
