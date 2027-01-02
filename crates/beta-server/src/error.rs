//! Every answer that is not a success.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

#[derive(Debug)]
pub enum Error {
    /// The question of a search can't be read.
    BadRequest,
    NotFound,
    MethodNotAllowed,
    /// For a pack.
    TooLarge,
    /// The database does not answer. Trying again can help.
    Unavailable(beta_db::Error),
    /// Has the reason.
    Internal(String),
    /// The database names a file that is not there. Has its name and the reason.
    MissingFile(String),
}

#[derive(Serialize)]
struct Body {
    error: &'static str,
}

impl From<beta_db::Error> for Error {
    fn from(error: beta_db::Error) -> Error {
        match &error {
            beta_db::Error::Database(database) if is_unavailable(database) => {
                Error::Unavailable(error)
            }
            beta_db::Error::TooLarge => Error::TooLarge,
            beta_db::Error::Database(_) | beta_db::Error::Data(_) => {
                Error::Internal(format!("{error:?}"))
            }
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Error {
        beta_db::Error::from(error).into()
    }
}

/// No connection, a lost one, or a query that took too long.
fn is_unavailable(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Io(_)
        | sqlx::Error::PoolTimedOut
        | sqlx::Error::PoolClosed
        | sqlx::Error::WorkerCrashed => true,
        // https://www.postgresql.org/docs/18/errcodes-appendix.html
        sqlx::Error::Database(error) => matches!(
            error.code().as_deref(),
            Some(
                // query_canceled, which is also the time limit
                "57014"
                // admin_shutdown, crash_shutdown and cannot_connect_now
                | "57P01" | "57P02" | "57P03"
                // too_many_connections
                | "53300"
            )
        ),
        _ => false,
    }
}

impl IntoResponse for Error {
    /// The reason goes to the log and not into the answer.
    fn into_response(self) -> Response {
        let (status, text) = match &self {
            Error::BadRequest => (StatusCode::BAD_REQUEST, "bad request"),
            Error::NotFound => (StatusCode::NOT_FOUND, "not found"),
            Error::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, "method not allowed"),
            Error::TooLarge => (StatusCode::UNPROCESSABLE_ENTITY, "the area is too large"),
            Error::Unavailable(reason) => {
                eprintln!("503: {reason:?}");
                let text = "the database is not available";
                (StatusCode::SERVICE_UNAVAILABLE, text)
            }
            Error::Internal(reason) => {
                eprintln!("500: {reason}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error")
            }
            Error::MissingFile(reason) => {
                eprintln!("500: {reason}. Run import:commons");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error")
            }
        };
        (status, Json(Body { error: text })).into_response()
    }
}
