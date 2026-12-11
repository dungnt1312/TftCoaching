//! AI chat player tools: `get_player_history` (owner "me", a Riot ID + server, or a bare name
//! found with the MetaTFT search) and `search_players` (list namesakes). Helpers live in
//! `llm_chat_tool_player`. Blocking (MetaTFT through the HTTP cache).

use crate::llm_chat_tool_player::{
    CANDIDATES_MAX, RECENT_MATCHES_DEFAULT, RECENT_MATCHES_MAX, SearchPick, is_me, normalize_region, pick_searched_player, player_history_json, resolve_player,
};
use crate::llm_chat_tool_registry::{ChatTool, ToolContext};
use crate::player_profile::fetch_profile;
use crate::player_search::{PlayerHit, search_players};
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

fn hits_json(hits: &[PlayerHit]) -> Vec<Value> {
    hits.iter().take(CANDIDATES_MAX).map(|h| json!({"riot_id": h.riot_id, "region": h.region, "rank": h.rating, "ranked_games": h.games})).collect()
}

pub struct GetPlayerHistory;

impl ChatTool for GetPlayerHistory {
    fn name(&self) -> &'static str {
        "get_player_history"
    }
    fn description(&self) -> &'static str {
        "Lịch sử đấu gần đây của một người chơi (MetaTFT): rank, báo cáo đội hình đã chơi so với meta, thói quen lên cấp / đồ, mẹo tính sẵn, từng ván gần nhất (tướng, sao, đồ, tộc hệ, cấp, vòng, LP)."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "player": {"type": "string", "description": "\"me\" cho chính người dùng, Riot ID dạng Tên#TAG, hoặc chỉ tên (sẽ tìm trên MetaTFT)"},
            "region": {"type": "string", "description": "Server: VN2, NA1, EUW1, EUN1, KR, JP1, SG2, TW2, OC1, BR1, LA1, LA2, TR1, ME1 (NA/EUW/... cũng được; mặc định server của người dùng)"},
            "recent_matches": {"type": "integer", "description": "Số ván gần nhất kèm chi tiết, mặc định 10, tối đa 20"}},
            "required": ["player"]})
    }
    fn label(&self, args: &Value) -> String {
        match args["player"].as_str().filter(|p| !is_me(p)) {
            Some(p) => format!("Tải lịch sử đấu của {}", p.trim()),
            None => "Tải lịch sử đấu của anh".into(),
        }
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let (mut region, mut riot_id) = resolve_player(&ctx.player, args["player"].as_str().unwrap_or(""), args["region"].as_str())?;
        if !riot_id.contains('#') {
            match pick_searched_player(search_players(&riot_id)?, &region) {
                None => return Err(anyhow!("Không tìm thấy người chơi tên \"{riot_id}\" trên MetaTFT: hỏi anh Riot ID đầy đủ (Tên#TAG)")),
                Some(SearchPick::Many(hits)) => {
                    return Ok(json!({
                        "multiple_players_found": hits_json(&hits),
                        "total": hits.len(),
                        "instruction": "Có nhiều người trùng tên: liệt kê ngắn các Riot ID (kèm rank) và hỏi anh muốn xem ai, rồi gọi lại với Riot ID đầy đủ.",
                    }));
                }
                Some(SearchPick::One(hit)) => (region, riot_id) = (hit.region, hit.riot_id),
            }
        }
        let recent = args["recent_matches"].as_u64().map_or(RECENT_MATCHES_DEFAULT, |n| (n as usize).clamp(1, RECENT_MATCHES_MAX));
        let profile = fetch_profile(&region, &riot_id, &s.set_name, false).map_err(|e| anyhow!("{riot_id} ({region}): {e:#}"))?;
        Ok(player_history_json(s, &profile, recent))
    }
}

pub struct SearchPlayers;

impl ChatTool for SearchPlayers {
    fn name(&self) -> &'static str {
        "search_players"
    }
    fn description(&self) -> &'static str {
        "Tìm người chơi theo tên (không cần #TAG) trên MetaTFT: danh sách Riot ID trùng tên, server, rank, số trận rank mùa này."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"name": {"type": "string", "description": "Tên trước dấu #"},
            "region": {"type": "string", "description": "Chỉ giữ người ở server này (tùy chọn)"}}, "required": ["name"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Tìm người chơi {}", args["name"].as_str().unwrap_or("").trim())
    }
    fn run(&self, _ctx: &ToolContext, args: &Value) -> Result<Value> {
        let mut hits = search_players(args["name"].as_str().unwrap_or(""))?;
        if let Some(region) = args["region"].as_str().filter(|r| !r.trim().is_empty()) {
            let region = normalize_region(region);
            hits.retain(|h| h.region == region);
        }
        Ok(json!({"players": hits_json(&hits), "total": hits.len()}))
    }
}

pub struct ListFollowedPlayers;

impl ChatTool for ListFollowedPlayers {
    fn name(&self) -> &'static str {
        "list_followed_players"
    }
    fn description(&self) -> &'static str {
        "Danh sách người chơi anh đang theo dõi ở trang Lịch sử đấu (Riot ID + server). Dùng khi anh nói 'bạn em', 'mấy người em theo dõi', rồi xem từng người bằng get_player_history."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {}})
    }
    fn label(&self, _args: &Value) -> String {
        "Xem danh sách đang theo dõi".into()
    }
    fn run(&self, _ctx: &ToolContext, _args: &Value) -> Result<Value> {
        let list: Vec<Value> = crate::followed_players_store::load_followed().iter().map(|p| json!({"riot_id": p.riot_id, "region": p.region})).collect();
        Ok(json!({"followed": list}))
    }
}
