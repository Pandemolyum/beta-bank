//! Sends one request to the server of a source.

use std::thread::sleep;
use std::time::Duration;

use crate::Error;
use crate::report::escape;

/// The waiting time before each new try.
pub const DELAYS: [Duration; 3] = [
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

const TIMEOUT: Duration = Duration::from_secs(120);

/// Red River Gorge has 0.9 MB in OSM and 1.6 MB in OpenBeta. A larger answer
/// needs another source.
const MAX_ANSWER_BYTES: u64 = 200_000_000;

/// The largest of 20 photos at a width of 3840 pixels has 23 MB. We ask for 1920.
const MAX_IMAGE_BYTES: u64 = 30_000_000;

/// For the answers of the APIs, as `ureq` does it by default.
const MAX_REDIRECTS: u32 = 10;

const MAX_ERROR_CHARS: usize = 1_000;

/// For the sources that don't ask for more.
pub const USER_AGENT: &str = concat!("beta-bank-ingest/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Server<'a> {
    /// For error messages.
    pub name: &'a str,
    pub url: &'a str,
    pub user_agent: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body<'a> {
    /// The fields of a form, for Overpass and Commons.
    Form(&'a [(&'a str, &'a str)]),
    /// For OpenBeta.
    Json(&'a str),
}

/// An answer that is an image, or at least says so.
#[derive(Clone, Debug, PartialEq)]
pub struct FetchedImage {
    /// Such as `image/jpeg`, without parameters. Empty if the server does not say it.
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// Another status than 200, and the text of the server.
struct Refusal {
    status: u16,
    text: String,
}

/// Tries again after each of the `delays` if the server has a temporary error.
pub fn fetch(server: &Server, body: &Body, delays: &[Duration]) -> Result<String, Error> {
    let agent = agent(server, MAX_REDIRECTS);
    with_retries(server.name, delays, || {
        let request = agent.post(server.url);
        let mut response = match body {
            Body::Form(fields) => request.send_form(fields.iter().copied())?,
            Body::Json(json) => request.content_type("application/json").send(*json)?,
        };
        let status = response.status().as_u16();
        let body = response.body_mut().with_config().limit(MAX_ANSWER_BYTES);
        let text = body.read_to_string()?;
        Ok(match status {
            200 => Ok(text),
            _ => Err(Refusal { status, text }),
        })
    })
}

/// A GET for a text. Tries again after each of the `delays` if the server has a temporary
/// error.
pub fn fetch_text(server: &Server, delays: &[Duration]) -> Result<String, Error> {
    let agent = agent(server, MAX_REDIRECTS);
    with_retries(server.name, delays, || {
        let mut response = agent.get(server.url).call()?;
        let status = response.status().as_u16();
        let body = response.body_mut().with_config().limit(MAX_ANSWER_BYTES);
        let text = body.read_to_string()?;
        Ok(match status {
            200 => Ok(text),
            _ => Err(Refusal { status, text }),
        })
    })
}

/// Tries again after each of the `delays` if the server has a temporary error. A GET,
/// without redirects, and with at most 30,000,000 bytes.
pub fn fetch_image(server: &Server, delays: &[Duration]) -> Result<FetchedImage, Error> {
    fetch_image_up_to(MAX_IMAGE_BYTES, server, delays)
}

fn fetch_image_up_to(
    max_bytes: u64,
    server: &Server,
    delays: &[Duration],
) -> Result<FetchedImage, Error> {
    let agent = agent(server, 0);
    with_retries(server.name, delays, || {
        let mut response = agent.get(server.url).call()?;
        let status = response.status().as_u16();
        let content_type = response.body().mime_type().unwrap_or_default();
        let content_type = content_type.to_ascii_lowercase();
        let body = response.body_mut().with_config().limit(max_bytes);
        let bytes = body.read_to_vec()?;
        Ok(match status {
            200 => Ok(FetchedImage {
                content_type,
                bytes,
            }),
            _ => Err(Refusal {
                status,
                text: String::from_utf8_lossy(&bytes).into_owned(),
            }),
        })
    })
}

fn agent(server: &Server, max_redirects: u32) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent(server.user_agent)
        // An error can then show the server's text.
        .http_status_as_error(false)
        .max_redirects(max_redirects)
        .build()
        .into()
}

fn with_retries<T>(
    name: &str,
    delays: &[Duration],
    send: impl Fn() -> Result<Result<T, Refusal>, ureq::Error>,
) -> Result<T, Error> {
    let mut delays = delays.iter();
    loop {
        let (error, is_temporary) = match send() {
            Ok(Ok(answer)) => return Ok(answer),
            Ok(Err(Refusal { status, text })) => {
                let text: String = text.trim().chars().take(MAX_ERROR_CHARS).collect();
                (
                    format!("{name} answered with HTTP {status}: {}", escape(&text)).into(),
                    matches!(status, 429 | 502 | 503 | 504),
                )
            }
            Err(error) => {
                let is_temporary = matches!(
                    error,
                    ureq::Error::Io(_)
                        | ureq::Error::Timeout(_)
                        | ureq::Error::ConnectionFailed
                        | ureq::Error::HostNotFound
                );
                (Error::from(error), is_temporary)
            }
        };
        match delays.next() {
            Some(delay) if is_temporary => {
                eprintln!("{error}\nTrying again in {} seconds.", delay.as_secs());
                sleep(*delay);
            }
            _ => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread::{JoinHandle, spawn};

    use super::*;

    /// Answers one request with each status, and returns the requests.
    fn server(statuses: &'static [u16]) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let requests = spawn(move || {
            statuses
                .iter()
                .map(|status| {
                    let (stream, _) = listener.accept().unwrap();
                    let mut stream = BufReader::new(stream);
                    let mut request = String::new();
                    while !request.ends_with("\r\n\r\n") {
                        let length = stream.read_line(&mut request).unwrap();
                        assert!(length > 0, "the request ended early");
                    }
                    let length = request
                        .lines()
                        .filter_map(|line| line.split_once(':'))
                        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                        .map(|(_, length)| length.trim().parse().unwrap());
                    // A GET has none.
                    let mut body = vec![0; length.unwrap_or(0)];
                    stream.read_exact(&mut body).unwrap();
                    request.push_str(&String::from_utf8(body).unwrap());

                    let answer = format!("text for {status}");
                    write!(
                        stream.get_mut(),
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\
                         Content-Type: image/JPEG; x=y\r\nLocation: /other\r\n\r\n{answer}",
                        answer.len()
                    )
                    .unwrap();
                    request
                })
                .collect()
        });
        (url, requests)
    }

    fn fetch_from(statuses: &'static [u16], body: Body) -> (Result<String, String>, Vec<String>) {
        let (url, requests) = server(statuses);
        let server = Server {
            name: "The server",
            url: &url,
            user_agent: "beta-bank-ingest/1 (someone)",
        };
        let result = fetch(&server, &body, &[Duration::ZERO; 3]);
        let result = result.map_err(|error| error.to_string());
        (result, requests.join().unwrap())
    }

    #[test]
    fn a_temporary_error_is_tried_again() {
        let (result, requests) = fetch_from(
            &[502, 200],
            Body::Form(&[("data", "a b;"), ("other", "é|")]),
        );
        assert_eq!(result.unwrap(), "text for 200");
        assert_eq!(requests.len(), 2);
        let request = requests[0].to_lowercase();
        assert!(request.starts_with("post / "), "{request}");
        assert!(
            request.contains("user-agent: beta-bank-ingest/1 (someone)\r\n"),
            "{request}"
        );
        assert!(request.contains("\r\n\r\ndata=a"), "{request}");
        assert!(request.ends_with("b%3b&other=%c3%a9%7c"), "{request}");
    }

    #[test]
    fn a_lasting_error_shows_the_text_of_the_server() {
        // The server stops after these requests, so one more would also fail.
        let (result, requests) = fetch_from(&[502, 502, 502, 502], Body::Form(&[]));
        let error = result.unwrap_err();
        assert!(
            error.contains("The server answered with HTTP 502: text for 502"),
            "{error}"
        );
        assert_eq!(requests.len(), 4);

        let error = fetch_from(&[400], Body::Form(&[])).0.unwrap_err();
        assert!(error.contains("400: text for 400"), "{error}");
    }

    #[test]
    fn a_text_is_loaded_with_a_get() {
        let get = |statuses| {
            let (url, requests) = server(statuses);
            let server = Server {
                name: "The server",
                url: &url,
                user_agent: USER_AGENT,
            };
            let result = fetch_text(&server, &[Duration::ZERO; 3]);
            let result = result.map_err(|error| error.to_string());
            (result, requests.join().unwrap())
        };
        let (result, requests) = get(&[503, 200]);
        assert_eq!(result.unwrap(), "text for 200");
        assert_eq!(requests.len(), 2);
        let request = requests[0].to_lowercase();
        assert!(request.starts_with("get / "), "{request}");
        assert!(
            request.contains("user-agent: beta-bank-ingest/"),
            "{request}"
        );
        let error = get(&[404]).0.unwrap_err();
        assert!(error.contains("HTTP 404: text for 404"), "{error}");
    }

    fn image_from(
        statuses: &'static [u16],
        max_bytes: u64,
    ) -> (Result<FetchedImage, String>, Vec<String>) {
        let (url, requests) = server(statuses);
        let server = Server {
            name: "The server",
            url: &url,
            user_agent: "beta-bank-ingest/1 (someone)",
        };
        let result = fetch_image_up_to(max_bytes, &server, &[Duration::ZERO; 3]);
        let result = result.map_err(|error| error.to_string());
        (result, requests.join().unwrap())
    }

    #[test]
    fn an_image_is_loaded_with_its_type() {
        let (result, requests) = image_from(&[503, 200], 12);
        let expected = FetchedImage {
            content_type: "image/jpeg".to_string(),
            bytes: b"text for 200".to_vec(),
        };
        assert_eq!(result.unwrap(), expected);
        assert_eq!(requests.len(), 2);
        let request = requests[0].to_lowercase();
        assert!(request.starts_with("get / "), "{request}");
        assert!(
            request.contains("user-agent: beta-bank-ingest/1 (someone)\r\n"),
            "{request}"
        );
    }

    #[test]
    fn an_image_that_is_not_as_expected_is_an_error() {
        // The server answers only once, so a second request would also fail.
        let error = image_from(&[404], 100).0.unwrap_err();
        assert!(error.contains("HTTP 404: text for 404"), "{error}");
        // A redirect is not followed.
        let error = image_from(&[302], 100).0.unwrap_err();
        assert!(error.contains("HTTP 302"), "{error}");
        let error = image_from(&[200], 11).0.unwrap_err();
        assert!(error.contains("larger than"), "{error}");
    }

    #[test]
    fn json_is_sent_as_it_is() {
        let json = r#"{"query": "{ é }"}"#;
        let (result, requests) = fetch_from(&[200], Body::Json(json));
        assert_eq!(result.unwrap(), "text for 200");
        assert!(requests[0].ends_with(json), "{}", requests[0]);
        let request = requests[0].to_lowercase();
        assert!(
            request.contains("content-type: application/json\r\n"),
            "{request}"
        );
    }
}
