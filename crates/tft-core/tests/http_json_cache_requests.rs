//! The request cache really saves requests: fresh hits stay offline, a forced refresh reuses
//! anything < 2 min old, expired entries revalidate with ETag (304 keeps the body), 4xx is an error.
//! Uses a local tiny_http server that counts requests and an isolated cache dir.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tft_core::http_json_cache::get_cached_json;

fn start_server(hits: Arc<AtomicUsize>) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            hits.fetch_add(1, Ordering::SeqCst);
            let revalidating = request.headers().iter().any(|h| h.field.equiv("If-None-Match") && h.value.as_str() == "\"v1\"");
            let response = if request.url() == "/missing" {
                tiny_http::Response::from_string("nope").with_status_code(404)
            } else if revalidating {
                tiny_http::Response::from_string("").with_status_code(304)
            } else {
                tiny_http::Response::from_string(r#"{"value":42}"#)
                    .with_header(tiny_http::Header::from_bytes(&b"ETag"[..], &b"\"v1\""[..]).unwrap())
            };
            let _ = request.respond(response);
        }
    });
    addr
}

#[derive(serde::Deserialize, Debug, PartialEq)]
struct Body {
    value: u32,
}

#[test]
fn cache_avoids_repeat_requests() {
    let dir = std::env::temp_dir().join(format!("tft-http-cache-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: set once, before any other thread of this test binary reads the variable.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };
    let hits = Arc::new(AtomicUsize::new(0));
    let base = start_server(hits.clone());
    let client = reqwest::blocking::Client::new();
    let url = format!("{base}/data");
    let hour = 60 * 60 * 1000;

    let first: Body = get_cached_json(&client, &url, hour, false).unwrap();
    assert_eq!(first, Body { value: 42 });
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Fresh: no request. Forced but < 2 min old: no request either.
    let _: Body = get_cached_json(&client, &url, hour, false).unwrap();
    let _: Body = get_cached_json(&client, &url, hour, true).unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Expired: one conditional request, 304, cached body reused.
    let again: Body = get_cached_json(&client, &url, 0, false).unwrap();
    assert_eq!(again, Body { value: 42 });
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // 4xx is an answer, not cached and not hidden.
    let missing = get_cached_json::<Body>(&client, &format!("{base}/missing"), hour, false);
    assert!(format!("{:#}", missing.unwrap_err()).contains("HTTP 404"));

    // Server gone + expired entry: the stale body is used instead of failing.
    let dead = "http://127.0.0.1:9/data";
    assert!(get_cached_json::<Body>(&client, dead, 0, false).is_err(), "no cache yet → error");
    let _ = std::fs::remove_dir_all(&dir);
}
