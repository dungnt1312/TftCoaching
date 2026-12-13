//! Downloads one meta refresh from MetaTFT's public JSON endpoints (unofficial, personal use only).
//! Every request goes through `http_json_cache` with its own TTL, so a refresh only hits the
//! network for what actually expired (a filter switch re-downloads just the 4 stat tables, and
//! only if that filter was not fetched in the last hours). Blocking: call it off the UI thread.

use crate::http_body_limit::{MAX_JSON_BYTES, read_body_capped};
use crate::http_json_cache::get_cached_json;
use crate::meta_snapshot::MetaSnapshot;
use crate::meta_snapshot_builder::build_snapshot;
use crate::meta_stats_filter::StatsFilter;
use crate::metatft_raw_lookup::RawLookup;
use crate::metatft_raw_models::{RawAugmentTiers, RawCompsData, RawPatch, RawPlacesStats, RawSources, RawUnitItems};
use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const STAT_API: &str = "https://api-hc.metatft.com/tft-stat-api";
const COMPS_API: &str = "https://api-hc.metatft.com/tft-comps-api";
const LOOKUP_URL: &str = "https://data.metatft.com/lookups";
/// Vietnamese names first, English when that locale is missing.
const LOOKUP_LOCALES: [&str; 2] = ["vi_vn", "en_us"];

const MINUTE: u64 = 60 * 1000;
const HOUR: u64 = 60 * MINUTE;
/// How long each response is used without asking MetaTFT again.
const TTL_PATCH: u64 = 30 * MINUTE;
const TTL_COMPS: u64 = 3 * HOUR;
/// Placement tables for one rank/day filter.
const TTL_STATS: u64 = 3 * HOUR;
const TTL_UNIT_ITEMS: u64 = 6 * HOUR;
const TTL_AUGMENT_TIERS: u64 = 12 * HOUR;
/// Names/recipes/icons only change with a patch; revalidated cheaply (ETag → 304) after this.
const TTL_LOOKUP: u64 = 24 * HOUR;

/// A host that does not answer the TCP/TLS connect is given up after this, instead of holding a
/// download thread for the whole request timeout.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub fn http_client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent("tftcoaching/0.1 (personal use)")
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(Duration::from_secs(40))
        .build()
        .context("không tạo được HTTP client")
}

pub fn get_json<T: DeserializeOwned>(client: &reqwest::blocking::Client, url: &str) -> Result<T> {
    let response = client.get(url).send().with_context(|| format!("không gọi được {url}"))?;
    let status = response.status();
    anyhow::ensure!(status.is_success(), "{url} trả về HTTP {status}");
    let body = read_body_capped(response, MAX_JSON_BYTES).with_context(|| format!("{url}: tải dở dang"))?;
    serde_json::from_slice(&body).with_context(|| format!("{url}: dữ liệu không đúng định dạng (MetaTFT có thể đã đổi API)"))
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn join<T>(handle: std::thread::ScopedJoinHandle<'_, Result<T>>) -> Result<T> {
    handle.join().unwrap_or_else(|_| Err(anyhow::anyhow!("luồng tải bị lỗi")))
}

fn fetch_lookup(client: &reqwest::blocking::Client, set: &str, force: bool) -> Result<RawLookup> {
    let mut last_error = None;
    for locale in LOOKUP_LOCALES {
        match get_cached_json::<RawLookup>(client, &format!("{LOOKUP_URL}/{set}_latest_{locale}.json"), TTL_LOOKUP, force) {
            Ok(found) => return Ok(found),
            Err(err) => last_error = Some(err),
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("không có lookup")).context("không tải được dữ liệu tướng/trang bị"))
}

/// Builds the snapshot for `filter` (from cache where still valid). Comps and the lookup are
/// required; a failing secondary table (unit/item/trait stats, augment tiers) leaves that page
/// empty. `force` = the user pressed "Làm mới" (still never re-downloads anything < 2 min old).
pub fn fetch_snapshot(filter: StatsFilter, force: bool) -> Result<MetaSnapshot> {
    let client = http_client()?;
    let q = filter.query();
    let comps: RawCompsData = get_cached_json(&client, &format!("{COMPS_API}/comps_data?queue={}", filter.queue.id()), TTL_COMPS, force)?;
    let set = comps.results.data.tft_set.clone();
    anyhow::ensure!(!set.is_empty(), "comps_data không có tft_set (MetaTFT có thể đã đổi API)");
    // New season: drop the previous season's icons and cached responses; prune old entries.
    crate::season_cache::on_set_seen(&set);
    crate::season_cache::prune_once();

    let c = &client;
    let (patch, comp_stats, lookup, unit_stats, item_stats, trait_stats, unit_items, augment_tiers) = std::thread::scope(|s| {
        let patch = s.spawn(|| get_cached_json::<RawPatch>(c, &format!("{STAT_API}/patch"), TTL_PATCH, force));
        let comp_stats = s.spawn(|| get_cached_json::<RawPlacesStats>(c, &format!("{COMPS_API}/comps_stats?{q}"), TTL_STATS, force));
        let lookup = s.spawn(|| fetch_lookup(c, &set, force));
        let units = s.spawn(|| get_cached_json::<RawPlacesStats>(c, &format!("{STAT_API}/units?{q}"), TTL_STATS, force));
        let items = s.spawn(|| get_cached_json::<RawPlacesStats>(c, &format!("{STAT_API}/items_matches?{q}"), TTL_STATS, force));
        let traits = s.spawn(|| get_cached_json::<RawPlacesStats>(c, &format!("{STAT_API}/traits?{q}"), TTL_STATS, force));
        let unit_items = s.spawn(|| get_cached_json::<RawUnitItems>(c, &format!("{COMPS_API}/unit_items_processed"), TTL_UNIT_ITEMS, force));
        let tiers = s.spawn(|| get_cached_json::<RawAugmentTiers>(c, &format!("{STAT_API}/augments_tiers"), TTL_AUGMENT_TIERS, force));
        (join(patch), join(comp_stats), join(lookup), join(units), join(items), join(traits), join(unit_items), join(tiers))
    });

    let raw = RawSources {
        patch: patch.unwrap_or_default(),
        comps,
        comp_stats: comp_stats?,
        lookup: lookup?,
        unit_stats: unit_stats.unwrap_or_default(),
        item_stats: item_stats.unwrap_or_default(),
        trait_stats: trait_stats.unwrap_or_default(),
        unit_items: unit_items.unwrap_or_default(),
        augment_tiers: augment_tiers.unwrap_or_default(),
    };
    let snapshot = build_snapshot(raw, now_ms(), filter);
    anyhow::ensure!(!snapshot.comps.is_empty(), "MetaTFT không trả về đội hình nào");
    Ok(snapshot)
}
