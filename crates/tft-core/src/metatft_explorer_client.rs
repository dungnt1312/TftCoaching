//! Fetches one Explorer query from MetaTFT (`api-hc.metatft.com/tft-explorer-api`, unofficial,
//! personal use). Six or seven GETs in parallel, each through `http_json_cache` (1 h TTL, ETag
//! aware): `total` (required), `units_unique`, `items_unique` / `unit_items_unique`, `traits`
//! (breakdown tables), `recent_matches` (sample boards), `exact_units_traits2` (exact comps) and,
//! with a unit in the query, `unit_builds/<unit>` (its item sets), plus the one split picked in
//! `ExplorerOptions` (`extra_traits`, `level`, or `server` / `rank` + their no-condition baseline). A failing
//! secondary table is reported in `missing`.
//! Blocking: call off the UI thread.

use crate::http_json_cache::get_cached_json;
use crate::meta_stats_filter::StatsFilter;
use crate::metatft_client::http_client;
use crate::metatft_explorer_builds_comps::{DEFAULT_COMP_SIZE, parse_exact_comps, parse_unit_builds};
use crate::metatft_explorer_splits::{SplitKind, parse_extra_traits, parse_group_split};
use crate::metatft_explorer_query::ExplorerQuery;
use crate::metatft_explorer_result::{ExplorerResult, parse_boards, parse_breakdown, parse_sample_games, parse_total, parse_unit_items};
use anyhow::{Context, Result};
use serde_json::Value;

const EXPLORER_API: &str = "https://api-hc.metatft.com/tft-explorer-api";
/// Rows are kept down to the parsers' absolute minimum (20 games), not a share of the query: the page
/// has its own "min games" box.
const KEEP_RARE_ROWS: u64 = 0;
/// One query's responses are reused for an hour (the data moves slowly).
const TTL_EXPLORER: u64 = 60 * 60 * 1000;

/// `https://…/<endpoint>?<global filter>&compact=true&formatnoarray=true<query conditions>`.
pub fn explorer_url(endpoint: &str, filter: &StatsFilter, query: &ExplorerQuery) -> String {
    format!("{EXPLORER_API}/{endpoint}?{}&compact=true&formatnoarray=true{}", filter.query(), query.params())
}

/// View choices that change what is fetched (not the query itself).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExplorerOptions {
    /// Units per board of the exact-comps table (`COMP_SIZES`).
    pub comp_size: u8,
    pub split: SplitKind,
}

impl Default for ExplorerOptions {
    fn default() -> Self {
        Self { comp_size: DEFAULT_COMP_SIZE, split: SplitKind::default() }
    }
}

/// `explorer_url` over every rank (the rank split).
fn explorer_url_all_ranks(endpoint: &str, filter: &StatsFilter, query: &ExplorerQuery) -> String {
    format!("{EXPLORER_API}/{endpoint}?{}&compact=true&formatnoarray=true{}", filter.query_all_ranks(), query.params())
}

pub fn fetch_explorer(query: &ExplorerQuery, filter: StatsFilter, opts: ExplorerOptions, force: bool) -> Result<ExplorerResult> {
    let comp_size = opts.comp_size;
    let client = http_client()?;
    let get = |url: String| get_cached_json::<Value>(&client, &url, TTL_EXPLORER, force);
    // With a unit in the query the items table lists what that unit holds (`unit_items_unique`)
    // and the builds table its full item sets.
    let items_unit = query.main_unit().map(str::to_string);
    let items_endpoint = if items_unit.is_some() { "unit_items_unique" } else { "items_unique" };
    let url = |endpoint: &str| explorer_url(endpoint, &filter, query);
    let mut urls = vec![
        url("total"),
        url("units_unique"),
        url(items_endpoint),
        url("traits"),
        url("recent_matches"),
        format!("{}&num_unit_slots={comp_size}", url("exact_units_traits2")),
    ];
    let split_url = |q: &ExplorerQuery| match opts.split.all_ranks() {
        true => explorer_url_all_ranks(opts.split.endpoint(), &filter, q),
        false => explorer_url(opts.split.endpoint(), &filter, q),
    };
    urls.push(split_url(&opts.split.query(query)));
    if opts.split.has_baseline() {
        urls.push(split_url(&ExplorerQuery::default()));
    }
    if let Some(unit) = &items_unit {
        urls.push(url(&format!("unit_builds/{unit}")));
    }
    let mut responses = std::thread::scope(|s| {
        let handles: Vec<_> = urls.into_iter().map(|u| s.spawn(move || get(u))).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("luồng tải bị lỗi")))).collect::<Vec<_>>().into_iter()
    });
    let mut next = || responses.next().unwrap_or_else(|| Err(anyhow::anyhow!("thiếu phản hồi")));
    let (total, units, items, traits, recent, exact) = (next(), next(), next(), next(), next(), next());
    let split = next();
    let split_base = opts.split.has_baseline().then(&mut next);
    let builds = items_unit.as_ref().map(|_| next());

    let total = total.context("không tải được thống kê tổng")?;
    let sample_games = parse_sample_games(&total);
    let (stats, filter_adjusted) = parse_total(&total)
        .context("MetaTFT trả về dữ liệu tổng không đúng định dạng (có thể đã đổi API)")?;
    let mut result = ExplorerResult { stats, sample_games, filter_adjusted, comp_size, split: opts.split, ..Default::default() };
    // A failed secondary table is logged, listed in `missing` and left empty.
    fn ok_or_missing(name: &'static str, value: Result<Value>, missing: &mut Vec<&'static str>) -> Option<Value> {
        value.map_err(|err| {
            eprintln!("explorer {name}: {err:#}");
            missing.push(name);
        })
        .ok()
    }
    let m = &mut result.missing;
    result.units = ok_or_missing("tướng", units, m).map(|v| parse_breakdown(&v, "units_unique", KEEP_RARE_ROWS)).unwrap_or_default();
    result.items = ok_or_missing("trang bị", items, m)
        .map(|v| match &items_unit {
            Some(unit) => parse_unit_items(&v, unit, KEEP_RARE_ROWS),
            None => parse_breakdown(&v, "items_unique", KEEP_RARE_ROWS),
        })
        .unwrap_or_default();
    result.traits = ok_or_missing("tộc hệ", traits, m).map(|v| parse_breakdown(&v, "traits", KEEP_RARE_ROWS)).unwrap_or_default();
    result.boards = ok_or_missing("đội hình", recent, m).map(|v| parse_boards(&v)).unwrap_or_default();
    result.exact_comps = ok_or_missing("đội hình đầy đủ", exact, m).map(|v| parse_exact_comps(&v, KEEP_RARE_ROWS)).unwrap_or_default();
    let base = split_base.and_then(|b| ok_or_missing("so sánh", b, m));
    result.splits = ok_or_missing("phân tích thêm", split, m)
        .map(|v| match opts.split {
            SplitKind::ExtraTraits => parse_extra_traits(&v, stats.games),
            kind => parse_group_split(&v, base.as_ref(), kind),
        })
        .unwrap_or_default();
    // A widened rank filter (small sample) is not applied to the no-condition baseline, so the
    // per-server ratio would compare different rank ranges: drop it (the rank split has no rank filter).
    if filter_adjusted && opts.split == SplitKind::Server {
        result.splits.iter_mut().for_each(|r| r.popularity = None);
    }
    if let (Some(unit), Some(builds)) = (&items_unit, builds) {
        result.builds = ok_or_missing("bộ trang bị", builds, m).map(|v| parse_unit_builds(&v, unit, KEEP_RARE_ROWS)).unwrap_or_default();
    }
    result.items_on = items_unit;
    // The query's own conditions are always 100% (0% when excluded): not "add more" suggestions.
    result.units.retain(|r| !query.has_unit(&r.id));
    let on = result.items_on.clone();
    result.items.retain(|r| !query.items.iter().any(|c| c.item == r.id && (on.is_none() || c.on_unit == on)));
    result.traits.retain(|r| !query.has_trait(&r.id));
    Ok(result)
}
