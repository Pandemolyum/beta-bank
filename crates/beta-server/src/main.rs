use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use beta_server::{check, pool, router};
use sqlx::postgres::PgConnectOptions;
use tokio::net::TcpListener;

/// Reachable only from this computer.
const DEFAULT_ADDRESS: &str = "127.0.0.1:3000";
const NO_DATABASE: &str = "Start it from app/ with: npm run db:start";
const NO_TREE: &str = "Run one import from app/, for example: \
     npm run import:osm -- red-river-gorge\n\
     It needs data from both sources, so also run import:openbeta if you never did.";

/// The state of a table that does not exist.
const UNDEFINED_TABLE: &str = "42P01";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("The server stopped: {problem}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let database = env::var("DATABASE_URL")
        .map_err(|_| format!("DATABASE_URL is not set. {NO_DATABASE}, and use npm run server"))?;
    let options: PgConnectOptions = database
        .parse()
        .map_err(|error| format!("can't read DATABASE_URL: {error}"))?;
    let photos = env::var_os("BETA_PHOTOS").filter(|folder| !folder.is_empty());
    let photos = photos.ok_or("BETA_PHOTOS is not set. Use npm run server")?;
    let address = env::var("BETA_LISTEN").unwrap_or_else(|_| DEFAULT_ADDRESS.to_string());

    let pool = pool(options);
    let has_tree = check(&pool).await.map_err(|error| explain(&error))?;
    if !has_tree {
        println!("The database has no area tree yet. {NO_TREE}");
    }
    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("can't listen on {address}: {error}"))?;
    let address = listener.local_addr().map_err(|error| error.to_string())?;
    println!("Listening on http://{address}/v1/areas");
    axum::serve(listener, router(pool, PathBuf::from(photos)))
        .await
        .map_err(|error| error.to_string())
}

fn explain(error: &beta_db::Error) -> String {
    let code = match error {
        beta_db::Error::Database(sqlx::Error::Database(error)) => error.code(),
        _ => None,
    };
    if code.as_deref() == Some(UNDEFINED_TABLE) {
        format!("the database is older than this server. {NO_TREE}")
    } else {
        format!("the database does not answer ({error}). {NO_DATABASE}")
    }
}
