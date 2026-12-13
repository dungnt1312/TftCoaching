//! Fetches one item's detail from the endpoints MetaTFT's own item page uses
//! (`api-hc.metatft.com/tft-stat-api/item_detail` and `item_stage_detail`; unofficial, personal
//! use). Both go through `http_json_cache` (1 h TTL), so reopening an item costs nothing.
//! Blocking: call off the UI thread. The two GETs run one after the other (never hammer MetaTFT).

use crate::http_json_cache::get_cached_json;
use crate::item_detail_raw::{ItemDetailRaw, RawItemDetail, RawItemStages};
use crate::meta_stats_filter::StatsFilter;
use crate::metatft_client::http_client;
use anyhow::{Context, Result, bail};

const STAT_API: &str = "https://api-hc.metatft.com/tft-stat-api";
const TTL_ITEM_DETAIL: u64 = 60 * 60 * 1000;

/// Item ids are `DA_Name19_Emblem`-like; anything else never reaches a URL. Trait ids have the
/// same form (`trait_detail_client`).
pub(crate) fn valid_item_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `…/item_detail?<global filter>&itemName=<id>`.
pub fn detail_url(item: &str, filter: &StatsFilter) -> String {
    format!("{STAT_API}/item_detail?{}&itemName={item}", filter.query())
}

/// `…/item_stage_detail?<global filter>&item=<id>`.
pub fn stages_url(item: &str, filter: &StatsFilter) -> String {
    format!("{STAT_API}/item_stage_detail?{}&item={item}", filter.query())
}

pub fn fetch_item_detail(item: &str, filter: StatsFilter, force: bool) -> Result<ItemDetailRaw> {
    if !valid_item_id(item) {
        bail!("mã trang bị không hợp lệ: {item:?}");
    }
    // One item fetch at a time across the app (list row + modal, fast row changes): the second
    // caller then finds the answer in the fresh disk cache instead of asking MetaTFT again.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let client = http_client()?;
    let detail: RawItemDetail = get_cached_json(&client, &detail_url(item, &filter), TTL_ITEM_DETAIL, force).context("không tải được thống kê trang bị")?;
    let stages: RawItemStages = get_cached_json(&client, &stages_url(item, &filter), TTL_ITEM_DETAIL, force).context("không tải được thống kê theo giai đoạn")?;
    Ok(ItemDetailRaw { detail, stages })
}
