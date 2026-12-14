//! Fetches one trait's detail: `api-hc.metatft.com/tft-stat-api/trait_detail` (the endpoint
//! MetaTFT's own trait page uses; unofficial, personal use) for the units, and the explorer's
//! `items_unique` with the trait as its only condition for the items, which `trait_detail` lacks.
//! Both go through `http_json_cache` (1 h TTL), one after the other.
//! Blocking: call off the UI thread.

use crate::http_json_cache::get_cached_json;
use crate::item_detail_client::valid_item_id as valid_trait_id;
use crate::meta_stats_filter::StatsFilter;
use crate::metatft_client::http_client;
use crate::metatft_explorer_client::explorer_url;
use crate::metatft_explorer_query::ExplorerQuery;
use crate::metatft_explorer_result::parse_breakdown;
use crate::trait_detail_raw::{RawTraitDetail, TraitDetailRaw};
use anyhow::{Context, Result, bail};

const STAT_API: &str = "https://api-hc.metatft.com/tft-stat-api";
const TTL_TRAIT_DETAIL: u64 = 60 * 60 * 1000;
/// Item rows kept (best placement first).
const MAX_ITEMS: usize = 60;

/// `…/trait_detail?<global filter>&trait=<id>[_<breakpoint index>]` (no index = every breakpoint).
pub fn detail_url(trait_id: &str, tier: Option<u8>, filter: &StatsFilter) -> String {
    let tier = tier.map(|t| format!("_{t}")).unwrap_or_default();
    format!("{STAT_API}/trait_detail?{}&trait={trait_id}{tier}", filter.query())
}

/// Items on the boards with the trait at `tier`, or at any of its `tiers` breakpoints.
pub fn items_url(trait_id: &str, tier: Option<u8>, tiers: u8, filter: &StatsFilter) -> String {
    let mut query = ExplorerQuery::default();
    query.set_trait(trait_id, tier.unwrap_or(1), tier.unwrap_or(tiers));
    explorer_url("items_unique", filter, &query)
}

/// `tier` = 1-based breakpoint index (`None` = all `tiers` of them). Failing items are logged and
/// left out; the units are required.
pub fn fetch_trait_detail(trait_id: &str, tier: Option<u8>, tiers: u8, filter: StatsFilter, force: bool) -> Result<TraitDetailRaw> {
    if !valid_trait_id(trait_id) {
        bail!("mã tộc/hệ không hợp lệ: {trait_id:?}");
    }
    let client = http_client()?;
    let detail: RawTraitDetail = get_cached_json(&client, &detail_url(trait_id, tier, &filter), TTL_TRAIT_DETAIL, force).context("không tải được thống kê tộc/hệ")?;
    let games = detail.overall.first().map_or(0, |o| o.places.iter().sum());
    let items = get_cached_json::<serde_json::Value>(&client, &items_url(trait_id, tier, tiers, &filter), TTL_TRAIT_DETAIL, force)
        .map(|value| {
            let mut items = parse_breakdown(&value, "items_unique", games);
            items.truncate(MAX_ITEMS);
            items
        })
        .map_err(|err| eprintln!("trait detail items {trait_id}: {err:#}"))
        .ok();
    Ok(TraitDetailRaw { detail, items })
}
