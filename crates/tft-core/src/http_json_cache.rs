//! Disk cache in front of every MetaTFT JSON request, so the app never spams the API:
//! - each URL is stored under `%APPDATA%\TftCoaching\http\<hash>.{body,meta.json}`;
//! - a cached body younger than its TTL is used with no network at all;
//! - a forced refresh ("Làm mới") still reuses anything fetched in the last `MIN_FORCE_AGE_MS`;
//! - stale entries are revalidated with `If-None-Match` / `If-Modified-Since` when the server gave
//!   an ETag / Last-Modified (304 → keep the body, nothing re-downloaded);
//! - network or server errors fall back to the stale copy instead of failing.
//! `network_requests()` counts real HTTP requests (for tests and the status line).

use crate::http_body_limit::{MAX_JSON_BYTES, read_body_capped};
use crate::meta_cache_store::cache_dir;
use anyhow::{Context, Result, anyhow};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A forced refresh never re-downloads something fetched less than 2 minutes ago.
pub const MIN_FORCE_AGE_MS: u64 = 2 * 60 * 1000;

static NETWORK_REQUESTS: AtomicUsize = AtomicUsize::new(0);

/// Real HTTP requests made by this process through the cache.
pub fn network_requests() -> usize {
    NETWORK_REQUESTS.load(Ordering::Relaxed)
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct EntryMeta {
    url: String,
    fetched_at_ms: u64,
    etag: Option<String>,
    last_modified: Option<String>,
}

/// FNV-1a 64 of the URL: stable file name, no extra dependency.
fn url_hash(url: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in url.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn entry_paths(url: &str) -> (PathBuf, PathBuf) {
    let dir = cache_dir().join("http");
    let hash = url_hash(url);
    (dir.join(format!("{hash}.body")), dir.join(format!("{hash}.meta.json")))
}

fn load_entry(url: &str) -> Option<(EntryMeta, Vec<u8>)> {
    let (body_path, meta_path) = entry_paths(url);
    let meta: EntryMeta = serde_json::from_slice(&std::fs::read(meta_path).ok()?).ok()?;
    // A hash collision would show up as a different URL: treat as a miss.
    (meta.url == url).then_some(())?;
    Some((meta, std::fs::read(body_path).ok()?))
}

fn save_meta(meta: &EntryMeta) {
    let (_, meta_path) = entry_paths(&meta.url);
    if let Ok(bytes) = serde_json::to_vec(meta) {
        let _ = std::fs::write(meta_path, bytes);
    }
}

fn save_entry(meta: &EntryMeta, body: &[u8]) {
    let (body_path, _) = entry_paths(&meta.url);
    if let Some(dir) = body_path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = body_path.with_extension("body.tmp");
    if std::fs::write(&tmp, body).is_ok() && std::fs::rename(&tmp, &body_path).is_ok() {
        save_meta(meta);
    }
}

fn header(response: &reqwest::blocking::Response, name: reqwest::header::HeaderName) -> Option<String> {
    response.headers().get(name).and_then(|v| v.to_str().ok()).map(String::from)
}

/// GET `url` as JSON through the disk cache (see module docs). `ttl_ms` = how long a body is used
/// without asking the server; `force` = user asked for fresh data.
pub fn get_cached_json<T: DeserializeOwned>(client: &reqwest::blocking::Client, url: &str, ttl_ms: u64, force: bool) -> Result<T> {
    let now = crate::metatft_client::now_ms();
    let cached = load_entry(url);
    if let Some((meta, body)) = &cached {
        let age = now.saturating_sub(meta.fetched_at_ms);
        let fresh = if force { age < MIN_FORCE_AGE_MS } else { age < ttl_ms };
        if fresh {
            if let Ok(value) = serde_json::from_slice(body) {
                return Ok(value);
            }
        }
    }
    let stale = |reason: anyhow::Error| -> Result<T> {
        match &cached {
            Some((_, body)) => match serde_json::from_slice(body) {
                Ok(value) => {
                    eprintln!("{url}: dùng dữ liệu cũ trong cache ({reason:#})");
                    Ok(value)
                }
                Err(_) => Err(reason),
            },
            None => Err(reason),
        }
    };

    let mut request = client.get(url);
    if let Some((meta, _)) = &cached {
        if let Some(etag) = &meta.etag {
            request = request.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        if let Some(modified) = &meta.last_modified {
            request = request.header(reqwest::header::IF_MODIFIED_SINCE, modified);
        }
    }
    NETWORK_REQUESTS.fetch_add(1, Ordering::Relaxed);
    let response = match request.send() {
        Ok(r) => r,
        Err(err) => return stale(anyhow!(err).context(format!("không gọi được {url}"))),
    };
    let status = response.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        if let Some((mut meta, body)) = cached {
            meta.fetched_at_ms = now;
            save_meta(&meta);
            return serde_json::from_slice(&body).with_context(|| format!("{url}: cache hỏng"));
        }
    }
    if is_definite_answer(status) {
        // 4xx is an answer (e.g. unknown player), not an outage: no stale fallback.
        return Err(anyhow!("{url} trả về HTTP {status}"));
    }
    if !status.is_success() {
        return stale(anyhow!("{url} trả về HTTP {status}"));
    }
    let meta = EntryMeta {
        url: url.to_string(),
        fetched_at_ms: now,
        etag: header(&response, reqwest::header::ETAG),
        last_modified: header(&response, reqwest::header::LAST_MODIFIED),
    };
    // Capped: an oversized body is refused like a broken download (stale copy, else an error).
    let body = match read_body_capped(response, MAX_JSON_BYTES) {
        Ok(b) => b,
        Err(err) => return stale(err.context(format!("{url}: tải dở dang"))),
    };
    match serde_json::from_slice::<T>(&body) {
        Ok(value) => {
            save_entry(&meta, &body);
            Ok(value)
        }
        Err(err) => stale(anyhow!(err).context(format!("{url}: dữ liệu không đúng định dạng (MetaTFT có thể đã đổi API)"))),
    }
}

/// A 4xx that is the server's real answer (unknown player, bad request). 408 (timeout) and 429
/// (rate limit) say "try later" like a 5xx does, so those fall back to a cached body instead.
pub fn is_definite_answer(status: reqwest::StatusCode) -> bool {
    status.is_client_error() && status != reqwest::StatusCode::REQUEST_TIMEOUT && status != reqwest::StatusCode::TOO_MANY_REQUESTS
}

/// Deletes cached responses fetched more than `max_age_ms` ago (or unreadable). Returns how many.
pub fn prune_older_than(max_age_ms: u64) -> usize {
    let now = crate::metatft_client::now_ms();
    let Ok(entries) = std::fs::read_dir(cache_dir().join("http")) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let Some(hash) = name.strip_suffix(".meta.json") else { continue };
        let fresh = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<EntryMeta>(&b).ok())
            .is_some_and(|m| now.saturating_sub(m.fetched_at_ms) <= max_age_ms);
        if !fresh {
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(path.with_file_name(format!("{hash}.body")));
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::is_definite_answer;
    use reqwest::StatusCode;

    #[test]
    fn rate_limit_and_timeout_are_outages_other_4xx_are_answers() {
        for code in [StatusCode::NOT_FOUND, StatusCode::BAD_REQUEST, StatusCode::FORBIDDEN, StatusCode::GONE] {
            assert!(is_definite_answer(code), "{code}");
        }
        for code in [StatusCode::TOO_MANY_REQUESTS, StatusCode::REQUEST_TIMEOUT, StatusCode::BAD_GATEWAY, StatusCode::OK] {
            assert!(!is_definite_answer(code), "{code}");
        }
    }
}
