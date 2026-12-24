use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, path};

use beta_ingest::Error;
use beta_ingest::overpass::{self, Answer, DELAYS, REGIONS, Region, URL};
use beta_ingest::store::{Outcome, import};
use sqlx::postgres::PgPoolOptions;

const USAGE: &str = "usage: beta-ingest osm <region> [--file <answer>] [--accept-missing]";
const NO_DATABASE: &str = "Start it from app/ with: npm run db:start";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

struct Arguments {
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
    if texts.next().as_deref() != Some("osm") {
        return Err("the first argument must be osm".to_string());
    }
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
    Ok(Arguments {
        region: region.ok_or("the region is missing")?,
        file,
        accept_missing,
    })
}

/// Returns false if a check stopped the import.
fn run(arguments: &Arguments) -> Result<bool, Error> {
    let address = env::var("DATABASE_URL").map_err(|_| {
        format!("DATABASE_URL is not set. {NO_DATABASE}, and use npm run import:osm")
    })?;
    // The download blocks, so it ends before the runtime for the database starts.
    let (file, text) = match &arguments.file {
        Some(file) => {
            let file = path::absolute(file)?;
            let text = fs::read_to_string(&file)
                .map_err(|error| format!("can't read {}: {error}", file.display()))?;
            (file, text)
        }
        None => {
            println!("Asking Overpass for {}", arguments.region.name);
            let text = overpass::fetch(arguments.region, URL, &DELAYS)?;
            (save(arguments.region, &text)?, text)
        }
    };
    let outcome = overpass::read(&text).and_then(|answer| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(store(&address, arguments, &answer))
    });
    match outcome.map_err(|error| format!("{error}\nAnswer: {}", file.display()))? {
        Outcome::Imported(mut report) => {
            report.file = Some(file.display().to_string());
            print!("\n{report}");
            println!("\nImported.");
            Ok(true)
        }
        Outcome::TooManyGone(mut report) => {
            report.file = Some(file.display().to_string());
            print!("\n{report}");
            println!(
                "\nNOT imported, and the database is unchanged: {} of {} objects are gone.\n\
                 If that is right, accept exactly this data with:\n  \
                 npm run import:osm -- {} --accept-missing --file {}",
                report.newly_gone,
                report.known,
                arguments.region.name,
                file.display()
            );
            Ok(false)
        }
    }
}

/// The file contains the names of mappers, so it must not be passed on.
fn save(region: &Region, text: &str) -> Result<PathBuf, Error> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let folder = Path::new("target").join("osm");
    fs::create_dir_all(&folder)?;
    let file = path::absolute(folder.join(format!("{}-{seconds}.json", region.name)))?;
    fs::write(&file, text)?;
    Ok(file)
}

async fn store(address: &str, arguments: &Arguments, answer: &Answer) -> Result<Outcome, Error> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(CONNECT_TIMEOUT)
        .connect(address)
        .await
        .map_err(|error| format!("the database does not answer ({error}). {NO_DATABASE}"))?;
    sqlx::migrate!().run(&pool).await?;
    let outcome = import(&pool, arguments.region, answer, arguments.accept_missing).await;
    pool.close().await;
    outcome
}
