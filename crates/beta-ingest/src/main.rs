use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, path};

use beta_ingest::copies::{self, Saved};
use beta_ingest::http::{Body, DELAYS, Server, fetch, fetch_image};
use beta_ingest::region::{REGIONS, Region};
use beta_ingest::report::MatchReport;
use beta_ingest::store;
use beta_ingest::{Error, MIGRATOR, commons, commons_store, openbeta, openbeta_store, overpass};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const USAGE: &str = "usage: beta-ingest osm|openbeta <region> [--file <answer>] [--accept-missing]
       beta-ingest commons <region> [--file <answer>]";
const NO_DATABASE: &str = "Start it from app/ with: npm run db:start";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// So many images are loaded before their copies are stored. An import that is interrupted
/// loses only the last ones, and does not ask Commons for the others again.
const IMAGES_AT_ONCE: usize = 20;

#[derive(Clone, Copy, PartialEq)]
enum Command {
    Osm,
    OpenBeta,
    Commons,
}

struct Arguments {
    command: Command,
    region: &'static Region,
    file: Option<PathBuf>,
    accept_missing: bool,
}

fn main() -> ExitCode {
    let arguments = match read_arguments(env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(problem) => {
            let regions: Vec<&str> = REGIONS.iter().map(|region| region.name).collect();
            eprintln!("{problem}\n{USAGE}\nRegions: {}", regions.join(", "));
            return ExitCode::from(2);
        }
    };
    match run(&arguments) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("The import stopped, and the database is unchanged: {error}");
            ExitCode::FAILURE
        }
    }
}

fn read_arguments(mut texts: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let command = match texts.next().as_deref() {
        Some("osm") => Command::Osm,
        Some("openbeta") => Command::OpenBeta,
        Some("commons") => Command::Commons,
        _ => return Err("the first argument must be osm, openbeta or commons".to_string()),
    };
    let (mut region, mut file, mut accept_missing) = (None, None, false);
    while let Some(text) = texts.next() {
        match text.as_str() {
            "--accept-missing" => accept_missing = true,
            "--file" => {
                let path = texts.next().ok_or("--file needs a path")?;
                file = Some(PathBuf::from(path));
            }
            option if option.starts_with('-') => return Err(format!("unknown option {option}")),
            name if region.is_none() => {
                let found = Region::find(name);
                region = Some(found.ok_or_else(|| format!("unknown region {name}"))?);
            }
            other => return Err(format!("unexpected argument {other}")),
        }
    }
    // Nothing is deleted if photos are gone, so there is no limit to accept.
    if accept_missing && command == Command::Commons {
        return Err("commons has no --accept-missing".to_string());
    }
    Ok(Arguments {
        command,
        region: region.ok_or("the region is missing")?,
        file,
        accept_missing,
    })
}

/// Returns false if a check stopped the import.
fn run(arguments: &Arguments) -> Result<bool, Error> {
    let name = arguments.command.name();
    let address = env::var("DATABASE_URL").map_err(|_| {
        format!("DATABASE_URL is not set. {NO_DATABASE}, and use npm run import:{name}")
    })?;
    if arguments.command == Command::Commons {
        return import_commons(&address, arguments);
    }
    // The download blocks, so it ends before the runtime for the database starts.
    let (file, text) = match &arguments.file {
        Some(file) => read_file(file)?,
        None => download(arguments)?,
    };
    let result = match arguments.command {
        Command::Osm => import_osm(&address, arguments, &file, &text),
        Command::OpenBeta => import_openbeta(&address, arguments, &file, &text),
        Command::Commons => return Err("commons has its own steps".into()),
    };
    let problem = result.map_err(|error| format!("{error}\nAnswer: {}", file.display()))?;
    let Some(problem) = problem else {
        println!("\nImported.");
        return Ok(true);
    };
    println!(
        "\nNOT imported, and the database is unchanged: {problem}.\n\
         If that is right, accept exactly this data with:\n  \
         npm run import:{name} -- {} --accept-missing --file {}",
        arguments.region.name,
        file.display()
    );
    Ok(false)
}

/// Photos need the database several times. In between, the connection is closed, because
/// each download blocks. Returns false if only the copies failed.
fn import_commons(address: &str, arguments: &Arguments) -> Result<bool, Error> {
    let region = arguments.region;
    let folder = env::var_os("BETA_PHOTOS").filter(|folder| !folder.is_empty());
    let folder = folder.ok_or("BETA_PHOTOS is not set. Use npm run import:commons")?;
    let folder = path::absolute(folder)?;
    let mut files = with_database(address, async |pool| {
        commons_store::files(pool, region).await
    })?;
    if files.is_empty() {
        println!(
            "No climb in this region has a line on a photo. \
             If that is wrong, run import:osm first."
        );
        return Ok(true);
    }
    let (file, text) = match &arguments.file {
        Some(file) => read_file(file)?,
        None => {
            files.retain(|file| !commons::is_forbidden(file));
            println!(
                "Asking Commons for {} photos of {}",
                files.len(),
                region.name
            );
            let seconds = seconds_now()?;
            let answers = commons::download(&files, seconds, &DELAYS)?;
            let text = serde_json::to_string(&answers)?;
            (save("commons", region, seconds, "json", &text)?, text)
        }
    };
    let result = commons::read(&text).and_then(|answer| {
        with_database(address, async |pool| {
            commons_store::import(pool, region, &answer).await
        })
    });
    let mut report = result.map_err(|error| format!("{error}\nAnswer: {}", file.display()))?;
    report.file = Some(file.display().to_string());
    if arguments.file.is_some() {
        println!("\n{report}\nNo image was loaded, because the answer is a saved one.\nImported.");
        return Ok(true);
    }
    let copies = copy_images(address, region, &folder);
    let problem = match copies {
        Ok(copies) => {
            report.copies = Some(copies);
            None
        }
        Err(error) => Some(error),
    };
    println!("\n{report}\nImported.");
    if let Some(error) = &problem {
        eprintln!("The credits are saved, but not all copies of the images: {error}");
    }
    Ok(problem.is_none())
}

/// Loads the images that are missing in the folder.
fn copy_images(address: &str, region: &Region, folder: &Path) -> Result<Saved, Error> {
    let wanted = with_database(address, async |pool| {
        copies::wanted(pool, region, folder).await
    })?;
    if wanted.is_empty() {
        return Ok(Saved::default());
    }
    println!("Loading {} images into {}", wanted.len(), folder.display());
    let mut all = Saved::default();
    for wanted in wanted.chunks(IMAGES_AT_ONCE) {
        let saved = copies::save_all(wanted, folder, |url| {
            fetch_image(
                &Server {
                    url,
                    ..commons::SERVER
                },
                &DELAYS,
            )
        })?;
        with_database(address, async |pool| {
            copies::store(pool, &saved.copies).await
        })?;
        all.copies.extend(saved.copies);
        all.failed.extend(saved.failed);
    }
    Ok(all)
}

/// The absolute path and the text of a saved answer.
fn read_file(file: &Path) -> Result<(PathBuf, String), Error> {
    let file = path::absolute(file)?;
    let text = fs::read_to_string(&file)
        .map_err(|error| format!("can't read {}: {error}", file.display()))?;
    Ok((file, text))
}

/// Prints the report, and returns why a check stopped the import.
fn import_osm(
    address: &str,
    arguments: &Arguments,
    file: &Path,
    text: &str,
) -> Result<Option<String>, Error> {
    let answer = overpass::read(text)?;
    let outcome = with_database(address, async |pool| {
        store::import(pool, arguments.region, &answer, arguments.accept_missing).await
    })?;
    let (mut report, is_imported) = outcome.into_report();
    report.file = Some(file.display().to_string());
    save_matches(arguments.region, report.matching.as_mut());
    print!("\n{report}");
    let problem = format!("{} of {} objects are gone", report.newly_gone, report.known);
    Ok((!is_imported).then_some(problem))
}

/// Prints the report, and returns why a check stopped the import.
fn import_openbeta(
    address: &str,
    arguments: &Arguments,
    file: &Path,
    text: &str,
) -> Result<Option<String>, Error> {
    let answer = openbeta::read(text, arguments.region)?;
    let outcome = with_database(address, async |pool| {
        openbeta_store::import(pool, arguments.region, &answer, arguments.accept_missing).await
    })?;
    let (mut report, is_imported) = outcome.into_report();
    report.file = Some(file.display().to_string());
    save_matches(arguments.region, report.matching.as_mut());
    print!("\n{report}");
    let mut problems = Vec::new();
    if report.too_many_gone {
        problems.push(format!(
            "{} of {} areas and climbs are gone",
            report.areas.newly_gone + report.climbs.newly_gone,
            report.areas.known + report.climbs.known
        ));
    }
    if report.too_few_climbs {
        problems.push(format!(
            "the answer has {} climbs, but the region says {}",
            report.climbs.read, answer.total_climbs
        ));
    }
    Ok((!is_imported).then(|| problems.join(", and ")))
}

/// Returns the path and the text of the saved answer.
fn download(arguments: &Arguments) -> Result<(PathBuf, String), Error> {
    let region = arguments.region;
    // The time of the request, because the answer of OpenBeta has none.
    let seconds = seconds_now()?;
    let text = match arguments.command {
        Command::Osm => {
            println!("Asking Overpass for {}", region.name);
            let query = overpass::query(region);
            fetch(&overpass::SERVER, &Body::Form(&[("data", &query)]), &DELAYS)?
        }
        Command::OpenBeta => {
            println!("Asking OpenBeta for {}", region.name);
            let query = serde_json::json!({ "query": openbeta::query(region) }).to_string();
            let answer = fetch(&openbeta::SERVER, &Body::Json(&query), &DELAYS)?;
            openbeta::wrap(seconds, &answer)
        }
        Command::Commons => return Err("commons has its own steps".into()),
    };
    let file = save(arguments.command.name(), region, seconds, "json", &text)?;
    Ok((file, text))
}

/// Also if a check stopped the import, because the report describes its matches.
/// The import has ended, so a failure here is only a warning.
fn save_matches(region: &Region, matching: Option<&mut MatchReport>) {
    let Some(matching) = matching else {
        return;
    };
    let saved = seconds_now()
        .and_then(|seconds| save("matches", region, seconds, "txt", &matching.list_text()));
    match saved {
        Ok(file) => matching.list = Some(file.display().to_string()),
        Err(error) => eprintln!("The list of matches was not saved: {error}"),
    }
}

/// Since 1970.
fn seconds_now() -> Result<u64, Error> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

/// Saves a text in `target/<folder>`. An answer from Overpass contains the names of
/// mappers, so it must not be passed on.
fn save(
    folder: &str,
    region: &Region,
    seconds: u64,
    extension: &str,
    text: &str,
) -> Result<PathBuf, Error> {
    let folder = Path::new("target").join(folder);
    fs::create_dir_all(&folder)?;
    let name = format!("{}-{seconds}.{extension}", region.name);
    let file = path::absolute(folder.join(name))?;
    fs::write(&file, text)?;
    Ok(file)
}

/// Connects to the database, updates its tables, and runs one import.
fn with_database<R>(
    address: &str,
    import: impl AsyncFnOnce(&PgPool) -> Result<R, Error>,
) -> Result<R, Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(CONNECT_TIMEOUT)
            .connect(address)
            .await
            .map_err(|error| format!("the database does not answer ({error}). {NO_DATABASE}"))?;
        MIGRATOR.run(&pool).await?;
        let result = import(&pool).await;
        pool.close().await;
        result
    })
}

impl Command {
    /// The name in the command line, and of the folder in `target/`.
    fn name(self) -> &'static str {
        match self {
            Command::Osm => "osm",
            Command::OpenBeta => "openbeta",
            Command::Commons => "commons",
        }
    }
}
