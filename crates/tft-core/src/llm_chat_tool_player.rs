//! Helpers of the AI chat player tools (`llm_chat_tool_player_tools`): who "me" is, server name
//! normalization, picking among namesakes from the MetaTFT search, and the history JSON — the
//! coaching report (comps played vs meta, level/board/item habits, LP trend), rule tips and a
//! compact list of recent boards. Profiles have no augments, so none are sent.

use crate::llm_chat_tool_meta::round2;
use crate::meta_snapshot::MetaSnapshot;
use crate::player_coaching_analysis::{analyze, match_meta_comp};
use crate::player_coaching_tips::coaching_tips;
use crate::player_profile::{NORMAL_QUEUE, PlayerMatch, PlayerProfile, RANKED_QUEUE};
use crate::player_search::PlayerHit;
use anyhow::Result;
use serde_json::{Value, json};

pub(crate) const RECENT_MATCHES_DEFAULT: usize = 10;
pub(crate) const RECENT_MATCHES_MAX: usize = 20;
/// Namesakes listed for the owner to choose from.
pub(crate) const CANDIDATES_MAX: usize = 10;
/// MetaTFT region used when neither the call nor the owner's last search gives one.
pub const FALLBACK_REGION: &str = "VN2";

/// Who "me" is and the region to assume, from the chat settings / last search.
#[derive(Debug, Clone, Default)]
pub struct PlayerContext {
    /// Owner's `Tên#TAG`; empty when unknown.
    pub owner_riot_id: String,
    /// Region of the owner (MetaTFT spelling, `VN2`).
    pub region: String,
}

/// The `player` argument means the owner (empty, "me", or a Vietnamese first-person word).
pub(crate) fn is_me(player: &str) -> bool {
    matches!(player.trim().to_lowercase().as_str(), "" | "me" | "owner" | "tôi" | "toi" | "anh" | "mình")
}

/// MetaTFT region id for what people type ("NA", "euw", "VN", "OCE" → `NA1`, `EUW1`, `VN2`, `OC1`).
pub fn normalize_region(region: &str) -> String {
    let r = region.trim().to_uppercase();
    let mapped = match r.as_str() {
        "NA" => "NA1",
        "EUW" => "EUW1",
        "EUNE" | "EUN" => "EUN1",
        "VN" => "VN2",
        "JP" => "JP1",
        "BR" => "BR1",
        "OCE" | "OC" => "OC1",
        "TR" => "TR1",
        "LAN" | "LA" => "LA1",
        "LAS" => "LA2",
        "SG" => "SG2",
        "TW" => "TW2",
        "ME" => "ME1",
        _ => return r,
    };
    mapped.to_string()
}

/// (region, riot id) for a `player` argument. A bare name (no `#TAG`) is returned as is and
/// looked up with the MetaTFT search (`pick_searched_player`).
pub fn resolve_player(ctx: &PlayerContext, player: &str, region: Option<&str>) -> Result<(String, String)> {
    let region = region.map(str::trim).filter(|r| !r.is_empty()).map(normalize_region).unwrap_or_else(|| {
        if ctx.region.trim().is_empty() { FALLBACK_REGION.to_string() } else { normalize_region(&ctx.region) }
    });
    if is_me(player) {
        anyhow::ensure!(!ctx.owner_riot_id.trim().is_empty(), "Chưa biết Riot ID của chủ app: hỏi người dùng Riot ID (Tên#TAG) hoặc nhờ họ nhập ở cài đặt khung chat");
        return Ok((region, ctx.owner_riot_id.trim().to_string()));
    }
    Ok((region, player.trim().to_string()))
}

/// What a bare name resolves to: one player, or several namesakes for the owner to choose from.
pub enum SearchPick {
    One(PlayerHit),
    Many(Vec<PlayerHit>),
}

/// Namesakes in `region` win over other regions; exactly one → that player.
pub fn pick_searched_player(hits: Vec<PlayerHit>, region: &str) -> Option<SearchPick> {
    let (local, other): (Vec<PlayerHit>, Vec<PlayerHit>) = hits.into_iter().partition(|h| h.region.eq_ignore_ascii_case(region));
    let mut pool = if local.is_empty() { other } else { local };
    match pool.len() {
        0 => None,
        1 => pool.pop().map(SearchPick::One),
        _ => Some(SearchPick::Many(pool)),
    }
}

fn queue_label(queue: u32) -> &'static str {
    match queue {
        RANKED_QUEUE => "ranked",
        NORMAL_QUEUE => "normal",
        1130 => "hyper_roll",
        1160 => "double_up",
        _ => "other",
    }
}

fn match_row(s: &MetaSnapshot, m: &PlayerMatch) -> Value {
    let comp = match_meta_comp(s, m).map(|i| s.comps[i].title.clone());
    let units: Vec<String> = m
        .units
        .iter()
        .map(|u| {
            let items: Vec<String> = u.items.iter().map(|i| s.item_name(i)).collect();
            let stars = "★".repeat(u.stars.max(1) as usize);
            if items.is_empty() { format!("{} {stars}", s.unit_name(&u.id)) } else { format!("{} {stars} [{}]", s.unit_name(&u.id), items.join(", ")) }
        })
        .collect();
    let mut traits: Vec<&(String, u8)> = m.traits.iter().filter(|(_, tier)| *tier > 0).collect();
    traits.sort_by(|a, b| b.1.cmp(&a.1));
    json!({
        "placement": m.placement,
        "queue": queue_label(m.queue_id),
        "patch": m.patch,
        "level": m.level,
        "last_round": m.last_round,
        "lp_change": m.lp_delta,
        "meta_comp": comp,
        "traits": traits.iter().map(|(t, tier)| format!("{} ({tier})", s.trait_name(t))).collect::<Vec<_>>(),
        "units": units,
    })
}

/// The tool result for one fetched profile.
pub fn player_history_json(s: &MetaSnapshot, profile: &PlayerProfile, recent: usize) -> Value {
    let report = analyze(profile, s);
    let tips: Vec<String> = coaching_tips(&report, s).iter().map(|t| format!("{}: {}", t.title, t.detail)).collect();
    let matches: Vec<Value> = profile.matches.iter().take(recent).map(|m| match_row(s, m)).collect();
    let mut report_json = serde_json::to_value(&report).unwrap_or(Value::Null);
    // Comp ids mean nothing to the model; titles are already there.
    if let Some(comps) = report_json["comps"].as_array_mut() {
        for c in comps {
            if let Some(o) = c.as_object_mut() {
                o.remove("comp_id");
            }
        }
    }
    json!({
        "riot_id": profile.riot_id,
        "region": profile.region,
        "rank": profile.rank_text,
        "peak": profile.peak_text,
        "ranked_games_this_set": profile.ranked_games,
        "avg_place_report": round2(report.summary.avg_place),
        "report": report_json,
        "rule_based_tips": tips,
        "recent_matches_newest_first": matches,
    })
}
