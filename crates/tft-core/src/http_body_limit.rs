//! Size caps for everything the app downloads into memory (the self-update download has its own
//! streaming path): a broken or hostile server must not make the app buffer an endless body.
//! The limits are far above what is really fetched (largest MetaTFT JSON seen ≈ 1.4 MB unpacked,
//! largest picture ≈ 0.2 MB), so they only ever stop something that is wrong.

use anyhow::{Result, anyhow};
use std::io::Read;

const MB: u64 = 1024 * 1024;
/// MetaTFT JSON (comps, stat tables, lookups, player profiles).
pub const MAX_JSON_BYTES: u64 = 32 * MB;
/// Icons, profile pictures, rank emblems.
pub const MAX_PICTURE_BYTES: u64 = 4 * MB;
/// One Chat Completions answer of the owner's LLM provider.
pub const MAX_LLM_RESPONSE_BYTES: u64 = 8 * MB;

/// Reads the whole body unless it is larger than `limit` bytes: refused up front when the server
/// announces a bigger `Content-Length`, else cut off while reading (chunked / gzip bodies have no
/// length; the cap counts unpacked bytes). Too large is a plain error, like a failed download.
/// The error text never holds the request URL (it may carry a key), callers add what is safe.
pub fn read_body_capped(response: reqwest::blocking::Response, limit: u64) -> Result<Vec<u8>> {
    let too_large = || anyhow!("phản hồi quá lớn (hơn {} MB)", limit / MB);
    if response.content_length().is_some_and(|len| len > limit) {
        return Err(too_large());
    }
    let mut body = Vec::new();
    // One byte past the limit tells "exactly the limit" from "more than the limit".
    response.take(limit.saturating_add(1)).read_to_end(&mut body).map_err(without_url)?;
    if body.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(body)
}

/// reqwest wraps its own error (whose text ends with the full URL) in the `io::Error` of a body read.
fn without_url(err: std::io::Error) -> anyhow::Error {
    let kind = err.kind();
    match err.into_inner().map(|inner| inner.downcast::<reqwest::Error>()) {
        Some(Ok(reqwest_error)) => anyhow!(reqwest_error.without_url()),
        Some(Err(other)) => anyhow!("{other}"),
        None => anyhow!(std::io::Error::from(kind)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serves `size` bytes of 'a' at `/sized` (with Content-Length) and `/chunked` (without).
    fn start_server(size: usize) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", server.server_addr().to_ip().unwrap());
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                let body = vec![b'a'; size];
                let length = (request.url() == "/sized").then_some(size);
                let _ = request.respond(tiny_http::Response::new(tiny_http::StatusCode(200), Vec::new(), std::io::Cursor::new(body), length, None));
            }
        });
        addr
    }

    fn get(url: &str) -> reqwest::blocking::Response {
        reqwest::blocking::Client::new().get(url).send().unwrap()
    }

    #[test]
    fn bodies_up_to_the_limit_are_read_whole() {
        let base = start_server(1000);
        for path in ["sized", "chunked"] {
            assert_eq!(read_body_capped(get(&format!("{base}/{path}")), 1000).unwrap().len(), 1000, "{path}");
        }
    }

    #[test]
    fn larger_bodies_are_an_error_with_or_without_content_length() {
        let base = start_server(1001);
        for path in ["sized", "chunked"] {
            let url = format!("{base}/{path}?key=secret");
            let err = read_body_capped(get(&url), 1000).unwrap_err().to_string();
            assert!(err.contains("quá lớn"), "{path}: {err}");
            assert!(!err.contains("secret"), "{path}: {err}");
        }
    }
}
