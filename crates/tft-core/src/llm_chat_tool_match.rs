//! AI chat tool `get_match_detail`: one finished match by its Riot match id ("VN2_1667872406")
//! for a player — the whole lobby (8 final boards, levels, rounds, gold left, ranks, meta comps)
//! plus the app's post-game analysis of that player (board strength, level/items vs lobby, comp
//! fit, missing units, carry items vs popular items, notes). The model gets only the id from the
//! "Hỏi AI phân tích trận" button and gathers everything itself. Blocking (MetaTFT, HTTP cache).
//! Augments are never part of the data. Round by round: `llm_chat_tool_match_rounds`.

use crate::llm_chat_tool_player::resolve_player;
use crate::llm_chat_tool_registry::{ChatTool, ToolContext};
use crate::match_analysis::{NoteTone, analyze_match};
use crate::match_detail::{LobbyPlayer, MatchDetail, fetch_match_detail};
use crate::meta_snapshot::MetaSnapshot;
use crate::player_coaching_analysis::match_meta_comp;
use crate::player_history_insights::round_label;
use crate::player_profile::{PlayerMatch, PlayerProfile, fetch_profile};
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

/// MetaTFT's match JSON host when the profile does not list the match (older than its history).
const MATCH_HOST: &str = "https://matches3.metatft.com";

/// "VN2_1667872406"-shaped ids only (platform letters/digits, underscore, digits).
fn valid_match_id(id: &str) -> bool {
    let Some((platform, number)) = id.split_once('_') else { return false };
    !platform.is_empty() && platform.chars().all(|c| c.is_ascii_alphanumeric()) && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
}

/// The meta comp a board matches: title, tier, meta average placement, levelling plan and the
/// recommended carry builds (what "đúng bài" looks like for this board).
fn meta_comp_json(s: &MetaSnapshot, p: &LobbyPlayer) -> Value {
    let Some(comp) = match_meta_comp(s, &PlayerMatch { units: p.units.clone(), ..Default::default() }).and_then(|i| s.comps.get(i)) else {
        return Value::Null;
    };
    json!({
        "title": comp.title,
        "tier": comp.tier.letter(),
        "meta_avg_place": (comp.stats.avg_place * 100.).round() / 100.,
        "levelling": comp.levelling,
        "core_units": comp.units.iter().map(|u| s.unit_name(u)).collect::<Vec<_>>(),
        "three_star_targets": comp.three_star.iter().map(|u| s.unit_name(u)).collect::<Vec<_>>(),
        "carry_builds": comp.carries.iter().map(|c| json!({"unit": s.unit_name(&c.unit), "items": c.items.iter().map(|i| s.item_name(i)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}

fn board_json(s: &MetaSnapshot, p: &LobbyPlayer, board_rank: Option<u8>) -> Value {
    json!({
        "placement": p.placement,
        "riot_id": p.riot_id,
        "rank": p.rank_text,
        "level": p.level,
        "eliminated_round": round_label(p.last_round),
        "eliminated_minute": p.time_eliminated_s / 60,
        "players_eliminated": p.players_eliminated,
        "gold_left": p.gold_left,
        "board_strength_rank": board_rank,
        "three_star_units": p.units.iter().filter(|u| u.stars >= 3).count(),
        "meta_comp": meta_comp_json(s, p),
        // "Dũng Sĩ 4 (mốc 2/3)": units of the trait and the breakpoint reached / how many exist.
        "traits": p.traits.iter().map(|t| format!("{} {} (mốc {}/{})", s.trait_name(&t.id), t.num_units, t.tier_current, t.tier_total)).collect::<Vec<_>>(),
        "units": p.units.iter().map(|u| json!({
            "name": s.unit_name(&u.id), "stars": u.stars, "cost": s.unit_cost(&u.id),
            "needs_unlock": s.units.get(&u.id).is_some_and(|i| i.unlock.is_some()),
            "items": u.items.iter().map(|i| s.item_name(i)).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn detail_json(s: &MetaSnapshot, d: &MatchDetail, me: Option<usize>, lp_delta: Option<i32>, has_round_data: bool) -> Value {
    let analysed = me.map(|me| analyze_match(d, me, s));
    let analysis = analysed.as_ref().map(|a| {
        let row = a.my_row();
        json!({
            "placement": d.players[a.me].placement,
            "lp_change": lp_delta,
            "board_strength_rank": row.board_rank,
            "board_value": row.board_value,
            "lobby_avg_level": (a.level_avg * 10.).round() / 10.,
            "my_items": row.items,
            "lobby_avg_items": (a.items_avg * 10.).round() / 10.,
            "missing_units_of_meta_comp": a.missing_units.iter().map(|u| s.unit_name(u)).collect::<Vec<_>>(),
            "same_comp_players": a.contested_by.len(),
            "carries": a.carries.iter().map(|c| json!({
                "unit": s.unit_name(&c.unit),
                "items": c.items.iter().map(|i| s.item_name(i)).collect::<Vec<_>>(),
                "popular_items": c.popular.iter().map(|i| s.item_name(i)).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "notes": a.notes.iter().map(|n| {
                let tone = match n.tone { NoteTone::Good => "tốt", NoteTone::Info => "thông tin", NoteTone::Warn => "cần chú ý", NoteTone::Bad => "xấu" };
                format!("[{tone}] {}", n.text)
            }).collect::<Vec<_>>(),
        })
    });
    json!({
        "match_id": d.match_id,
        "patch": d.patch,
        "queue": match d.queue_id { 1100 => "Xếp hạng", 1090 => "Thường", _ => "Khác" },
        "game_length_min": d.game_length_s / 60,
        "player_index_in_lobby": me,
        "player_analysis": analysis,
        "lobby_by_placement": d.players.iter().enumerate().map(|(i, p)| board_json(s, p, analysed.as_ref().map(|a| a.rows[i].board_rank))).collect::<Vec<_>>(),
        "has_round_data": has_round_data,
        "note": if has_round_data { "Đây là dữ liệu cuối trận (không có lõi). Diễn biến từng vòng: get_match_rounds." } else { "Dữ liệu cuối trận (không có diễn biến từng vòng, không có lõi)." },
    })
}

/// The match and player a tool call is about. The profile is missing when the player is unknown or
/// MetaTFT has no page for them: the lobby is still readable.
pub(crate) struct LocatedMatch {
    match_id: String,
    /// (server, Riot ID).
    who: Option<(String, String)>,
    profile: Option<PlayerProfile>,
}

impl LocatedMatch {
    /// The match in the player's history (`None` when older than it).
    pub(crate) fn listed(&self) -> Option<&PlayerMatch> {
        self.profile.as_ref()?.matches.iter().find(|m| m.match_id.eq_ignore_ascii_case(&self.match_id))
    }
}

/// Reads `match_id` / `player` / `region` and loads the player's profile (HTTP cache).
pub(crate) fn locate_match(ctx: &ToolContext, args: &Value) -> Result<LocatedMatch> {
    let match_id = args["match_id"].as_str().unwrap_or("").trim().to_uppercase();
    anyhow::ensure!(valid_match_id(&match_id), "Mã trận không hợp lệ: cần dạng SERVER_SỐ, ví dụ VN2_1667872406");
    let platform = match_id.split_once('_').map(|(p, _)| p.to_string()).unwrap_or_default();
    let region = args["region"].as_str().filter(|r| !r.trim().is_empty()).map(str::to_string).unwrap_or(platform);
    // The player is optional for the lobby: without a known Riot ID only the lobby is returned.
    let who = resolve_player(&ctx.player, args["player"].as_str().unwrap_or("me"), Some(&region)).ok();
    let profile = who.as_ref().and_then(|(region, riot_id)| fetch_profile(region, riot_id, &ctx.snapshot.set_name, false).ok());
    Ok(LocatedMatch { match_id, who, profile })
}

pub struct GetMatchDetail;

impl ChatTool for GetMatchDetail {
    fn name(&self) -> &'static str {
        "get_match_detail"
    }
    fn description(&self) -> &'static str {
        "Chi tiết một trận đã đấu theo mã trận (VD VN2_1667872406): cả phòng 8 người (đội hình cuối, sao, đồ, tộc hệ, cấp, vòng bị loại, vàng thừa, rank, đội hình meta) và phân tích sẵn của người chơi đó (sức mạnh đội hình so với phòng, cấp/đồ so với TB phòng, tướng còn thiếu, đồ chủ lực so với đồ hay dùng, nhận xét). Dùng khi người dùng đưa mã trận hoặc muốn phân tích một trận cụ thể."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "match_id": {"type": "string", "description": "Mã trận Riot, dạng SERVER_SỐ (VD VN2_1667872406)"},
            "player": {"type": "string", "description": "Người cần phân tích trong trận: \"me\" (mặc định) hoặc Riot ID Tên#TAG"},
            "region": {"type": "string", "description": "Server của người chơi (mặc định lấy theo mã trận)"}},
            "required": ["match_id"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Tải chi tiết trận {}", args["match_id"].as_str().unwrap_or("").trim())
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let found = locate_match(ctx, args)?;
        let listed = found.listed();
        let match_id = &found.match_id;
        let url = listed.map(|m| m.detail_url.clone()).filter(|u| !u.is_empty()).unwrap_or_else(|| format!("{MATCH_HOST}/{match_id}.json"));
        let detail = fetch_match_detail(&url, false).map_err(|e| anyhow!("Trận {match_id}: {e:#}"))?;
        let me = match (&found.profile, &found.who) {
            (Some(p), _) => detail.player_index(&p.puuid, &p.riot_id),
            (None, Some((_, riot_id))) => detail.player_index("", riot_id),
            _ => None,
        };
        Ok(detail_json(s, &detail, me, listed.and_then(|m| m.lp_delta), listed.is_some_and(|m| !m.timeline_url.is_empty())))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn match_id_shape() {
        assert!(super::valid_match_id("VN2_1667872406"));
        assert!(!super::valid_match_id("VN2-1667872406"));
        assert!(!super::valid_match_id("../x_1"));
        assert!(!super::valid_match_id("VN2_12a"));
    }
}
