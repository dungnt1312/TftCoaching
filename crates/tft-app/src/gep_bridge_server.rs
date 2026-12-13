//! Local endpoint the Overwolf bridge app posts GEP updates to: `POST http://127.0.0.1:47811/gep`
//! with a JSON body (`{"info": {...}}` or `{"events": [...]}`). `GET /health` answers "ok".
//!
//! Hardening (a web page in a browser can also reach 127.0.0.1):
//! - loopback only, 512 KB body cap;
//! - a request carrying an `Origin` header is accepted only from an Overwolf app
//!   (`overwolf-extension://…`); browsers always send `Origin` on cross-site requests, so pages
//!   cannot drive or probe the bridge. Requests without `Origin` (local tools/tests) are allowed;
//! - a bounded queue: if the UI falls behind, extra updates are dropped (GEP resends full state).

use std::thread;
use std::time::Duration;

pub const BRIDGE_ADDR: &str = "127.0.0.1:47811";
/// How long `start` keeps retrying a taken port (the previous process after a self-update).
const BIND_RETRY_FOR: Duration = Duration::from_secs(5);
/// GEP updates are small; anything bigger is not from the bridge.
const MAX_BODY_BYTES: u64 = 512 * 1024;
const QUEUE_CAPACITY: usize = 64;
const ALLOWED_ORIGIN_PREFIX: &str = "overwolf-extension://";

type Response = tiny_http::Response<std::io::Cursor<Vec<u8>>>;

fn with_cors(response: Response, origin: Option<&str>) -> Response {
    let header = |k: &str, v: &str| tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).ok();
    let mut response = response;
    if let Some(origin) = origin {
        // Echo the (already validated) Overwolf origin instead of `*`.
        for h in [
            header("Access-Control-Allow-Origin", origin),
            header("Access-Control-Allow-Methods", "GET, POST, OPTIONS"),
            header("Access-Control-Allow-Headers", "Content-Type"),
        ]
        .into_iter()
        .flatten()
        {
            response = response.with_header(h);
        }
    }
    response
}

fn origin_of(request: &tiny_http::Request) -> Option<String> {
    request.headers().iter().find(|h| h.field.equiv("Origin")).map(|h| h.value.as_str().to_string())
}

/// Starts the listener thread; `None` (with a log line) if the port is taken.
pub fn start() -> Option<async_channel::Receiver<serde_json::Value>> {
    // Right after a self-update restart the old process may not have released the port yet:
    // retry for a few seconds before giving up.
    let started = std::time::Instant::now();
    let server = loop {
        match tiny_http::Server::http(BRIDGE_ADDR) {
            Ok(server) => break server,
            Err(err) if started.elapsed() >= BIND_RETRY_FOR => {
                eprintln!("Không mở được cổng bridge {BRIDGE_ADDR}: {err}");
                return None;
            }
            Err(_) => thread::sleep(Duration::from_millis(250)),
        }
    };
    let (tx, rx) = async_channel::bounded(QUEUE_CAPACITY);
    thread::Builder::new()
        .name("gep-bridge".into())
        .spawn(move || {
            for mut request in server.incoming_requests() {
                let origin = origin_of(&request);
                if origin.as_deref().is_some_and(|o| !o.starts_with(ALLOWED_ORIGIN_PREFIX)) {
                    let _ = request.respond(tiny_http::Response::from_string("forbidden").with_status_code(403));
                    continue;
                }
                let response = match (request.method(), request.url()) {
                    (tiny_http::Method::Options, _) => tiny_http::Response::from_string(""),
                    (tiny_http::Method::Get, "/health") => tiny_http::Response::from_string("ok"),
                    (tiny_http::Method::Post, "/gep") => {
                        let mut body = String::new();
                        let read = std::io::Read::read_to_string(&mut std::io::Read::take(request.as_reader(), MAX_BODY_BYTES), &mut body);
                        match read.ok().and_then(|_| serde_json::from_str::<serde_json::Value>(&body).ok()) {
                            Some(message) => {
                                if tx.is_closed() {
                                    break; // UI closed.
                                }
                                // Full queue → drop this update rather than block or grow.
                                let _ = tx.try_send(message);
                                tiny_http::Response::from_string("ok")
                            }
                            None => tiny_http::Response::from_string("bad json").with_status_code(400),
                        }
                    }
                    _ => tiny_http::Response::from_string("not found").with_status_code(404),
                };
                let _ = request.respond(with_cors(response, origin.as_deref()));
            }
        })
        .ok()?;
    Some(rx)
}
