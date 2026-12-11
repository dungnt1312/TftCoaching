//! Fetches the data of one champion's detail view from the endpoints MetaTFT's own unit page uses
//! (`api-hc.metatft.com/tft-stat-api/unit_detail_overall` and `unit_detail_items`; unofficial,
//! personal use). Both go through `http_json_cache` (1 h TTL), so toggling the star / artifact
//! chips only costs the items request and reopening a champion costs nothing.
//! Blocking: call off the UI thread; `fetch_unit_detail` runs the two GETs in parallel.

use crate::http_json_cache::get_cached_json;
use crate::meta_stats_filter::StatsFilter;
use crate::metatft_client::http_client;
use crate::unit_detail_raw::{RawItems, RawOverall, UnitDetailRaw};
use crate::unit_detail_stats::UnitDetailQuery;
use anyhow::{Context, Result, bail};

const STAT_API: &str = "https://api-hc.metatft.com/tft-stat-api";
const TTL_UNIT_DETAIL: u64 = 60 * 60 * 1000;

/// Unit ids are `DA_Name19`-like; anything else never reaches a URL.
fn valid_unit_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `…/unit_detail_overall?<global filter>&unit=<id>`: independent of the chips.
pub fn overall_url(unit: &str, filter: &StatsFilter) -> String {
    format!("{STAT_API}/unit_detail_overall?{}&unit={unit}", filter.query())
}

/// `…/unit_detail_items?<global filter>&unit=<id>[&tier=1,2][&num_items=3][&artifact_count=0]`.
pub fn items_url(unit: &str, filter: &StatsFilter, query: &UnitDetailQuery) -> String {
    let mut url = format!("{STAT_API}/unit_detail_items?{}&unit={unit}", filter.query());
    let mut stars = query.stars.clone();
    stars.sort_unstable();
    stars.dedup();
    if !stars.is_empty() {
        let list: Vec<String> = stars.iter().map(u8::to_string).collect();
        url.push_str(&format!("&tier={}", list.join(",")));
    }
    if query.num_items > 0 {
        url.push_str(&format!("&num_items={}", query.num_items));
    }
    if !query.artifacts {
        url.push_str("&artifact_count=0");
    }
    url
}

pub fn fetch_unit_detail(unit: &str, filter: StatsFilter, query: &UnitDetailQuery, force: bool) -> Result<UnitDetailRaw> {
    if !valid_unit_id(unit) {
        bail!("mã tướng không hợp lệ: {unit:?}");
    }
    // One fetch at a time process-wide: a second caller for the same champion (list + modal,
    // quick row changes) waits and then hits the disk cache the first one just wrote.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let client = http_client()?;
    let (overall_url, items_url) = (overall_url(unit, &filter), items_url(unit, &filter, query));
    let (overall, items) = std::thread::scope(|s| {
        let a = s.spawn(|| get_cached_json::<RawOverall>(&client, &overall_url, TTL_UNIT_DETAIL, force));
        let b = s.spawn(|| get_cached_json::<RawItems>(&client, &items_url, TTL_UNIT_DETAIL, force));
        let lost = || anyhow::anyhow!("luồng tải bị lỗi");
        (a.join().unwrap_or_else(|_| Err(lost())), b.join().unwrap_or_else(|_| Err(lost())))
    });
    let overall: RawOverall = overall.context("không tải được thống kê tướng")?;
    // An items failure is an error too: empty items would read as "no data" and hide the outage.
    let items: RawItems = items.context("không tải được danh sách trang bị")?;
    Ok(UnitDetailRaw { overall, items })
}
