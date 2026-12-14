//! AI chat tool `get_match_rounds`: how a finished match went round by round (health, gold, level,
//! rolls, results, boards, damage), from the MetaTFT app recording shown in the match modal's round
//! tabs (`match_timeline`). Only matches whose player had that app on have one; the others answer
//! `available: false`. The overview is one short line per round; boards, shops and damage are sent
//! only for the rounds the model asks for. Augments and win chances are never part of the data.

use crate::llm_chat_tool_match::locate_match;
use crate::llm_chat_tool_registry::{ChatTool, ToolContext, string_list};
use crate::match_timeline::{MatchTimeline, PlacedUnit, RoundOutcome, TimelineRound, UnitDamage};
use crate::match_timeline_parsing::fetch_match_timeline;
use crate::match_timeline_summary::{Streak, summarize_timeline};
use crate::meta_snapshot::MetaSnapshot;
use anyhow::Result;
use serde_json::{Value, json};

/// Rounds sent with boards and damage in one call (each is a few KB).
const MAX_DETAILED: usize = 4;
/// Champions listed per damage table.
const MAX_DAMAGE_ROWS: usize = 5;
const CELLS_PER_ROW: u8 = 7;

/// "Vayne 2★ [Vô Cực Kiếm, Cung Xanh]".
fn unit_text(s: &MetaSnapshot, p: &PlacedUnit) -> String {
    let items: Vec<String> = p.unit.items.iter().map(|i| s.item_name(i)).collect();
    let items = if items.is_empty() { String::new() } else { format!(" [{}]", items.join(", ")) };
    format!("{} {}★{items}", s.unit_name(&p.unit.id), p.unit.stars)
}

/// `unit_text` + where it stands: row 1 = back … 4 = front, column 1–7 from the left.
fn placed_text(s: &MetaSnapshot, p: &PlacedUnit) -> String {
    let cell = p.cell.saturating_sub(1);
    format!("{} (hàng {}, cột {})", unit_text(s, p), cell / CELLS_PER_ROW + 1, cell % CELLS_PER_ROW + 1)
}

fn result_text(r: &TimelineRound) -> &'static str {
    match r.outcome {
        Some(RoundOutcome::Win) => "thắng",
        Some(RoundOutcome::Loss) => "thua",
        None => "không rõ kết quả",
    }
}

/// Place by health after the round (players level on health share the better place).
fn place_after(t: &MatchTimeline, r: &TimelineRound) -> Option<usize> {
    let mine = r.standings.iter().find(|p| p.riot_id == t.riot_id)?.health;
    Some(1 + r.standings.iter().filter(|p| p.health > mine).count())
}

/// "4-2: thua T1701 | máu 45→31 (thứ 5) | vàng 12 | cấp 8 | roll 5".
fn round_line(t: &MatchTimeline, r: &TimelineRound) -> String {
    let who = if r.pvp { format!("{} {}", result_text(r), r.opponent_name()) } else { "đánh quái".to_string() };
    let place = place_after(t, r).map(|p| format!(" (thứ {p})")).unwrap_or_default();
    let mut parts = vec![format!("{}: {}", r.label, who.trim_end()), format!("máu {}→{}{place}", r.health_before, r.health)];
    parts.extend(r.gold.map(|g| format!("vàng {g}")));
    if r.level > 0 {
        parts.push(format!("cấp {}", r.level));
    }
    if r.rolls > 0 {
        parts.push(format!("roll {}", r.rolls));
    }
    parts.join(" | ")
}

/// Level changes: "cấp 7 từ 3-5" (the level the round ended with).
fn level_ups(t: &MatchTimeline) -> Vec<String> {
    let mut seen = 0;
    let mut out = Vec::new();
    for r in t.rounds.iter().filter(|r| r.stage() >= 2) {
        if r.level > seen {
            seen = r.level;
            out.push(format!("cấp {} từ {}", r.level, r.label));
        }
    }
    out
}

/// The board at the end of each stage (last fight against a player), to see how it was built.
fn boards_by_stage(s: &MetaSnapshot, t: &MatchTimeline) -> Value {
    let mut out: Vec<(u8, &TimelineRound)> = Vec::new();
    for r in t.rounds.iter().filter(|r| r.pvp && !r.board.is_empty()) {
        match out.last_mut() {
            Some(last) if last.0 == r.stage() => last.1 = r,
            _ => out.push((r.stage(), r)),
        }
    }
    Value::Array(out.into_iter().map(|(_, r)| json!({ "round": r.label, "board": r.board.iter().map(|p| unit_text(s, p)).collect::<Vec<_>>() })).collect())
}

fn damage_json(s: &MetaSnapshot, rows: &[UnitDamage]) -> Vec<Value> {
    rows.iter()
        .take(MAX_DAMAGE_ROWS)
        .map(|d| json!({ "unit": s.unit_name(&d.unit), "damage": d.total, "physical": d.physical, "magic": d.magic, "blocked": d.blocked, "healed": d.healed }))
        .collect()
}

fn round_detail(s: &MetaSnapshot, t: &MatchTimeline, r: &TimelineRound) -> Value {
    let placed = |units: &[PlacedUnit]| units.iter().map(|p| placed_text(s, p)).collect::<Vec<_>>();
    json!({
        "round": round_line(t, r),
        "board": placed(&r.board),
        "bench": r.bench.iter().map(|p| unit_text(s, p)).collect::<Vec<_>>(),
        "items_not_used": r.item_bench.iter().filter(|(id, _)| s.items.contains_key(id)).map(|(id, n)| if *n > 1 { format!("{} ×{n}", s.item_name(id)) } else { s.item_name(id) }).collect::<Vec<_>>(),
        "bought": r.shops.iter().flatten().filter(|slot| slot.bought).map(|slot| s.unit_name(&slot.unit)).collect::<Vec<_>>(),
        "damage": damage_json(s, &r.damage),
        "opponent_board": placed(&r.opponent_board),
        "opponent_damage": damage_json(s, &r.opponent_damage),
    })
}

/// The tool's answer for a loaded recording; `wanted` = round labels to show in full.
pub fn match_rounds_json(s: &MetaSnapshot, t: &MatchTimeline, wanted: &[String]) -> Value {
    let sum = summarize_timeline(t);
    let label = |i: usize| t.rounds[i].label.as_str();
    let streak = |k: Option<Streak>| k.filter(|k| k.fights >= 2).map(|k| format!("{} trận, {} đến {}", k.fights, label(k.from), label(k.to)));
    let wanted: Vec<&str> = wanted.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect();
    let details: Vec<&TimelineRound> = wanted.iter().filter_map(|w| t.rounds.iter().find(|r| r.label == *w)).take(MAX_DETAILED).collect();
    let missing: Vec<&&str> = wanted.iter().filter(|w| !details.iter().any(|r| r.label == **w)).collect();
    if !details.is_empty() {
        return json!({
            "available": true,
            "player": t.riot_id,
            "round_details": details.into_iter().map(|r| round_detail(s, t, r)).collect::<Vec<_>>(),
            "rounds_not_shown": missing,
            "note": "hàng 1 = sau cùng, hàng 4 = trước nhất, cột tính từ trái. opponent_board có thể thiếu tướng (bản ghi không thấy hết), opponent_damage đủ hơn. rounds_not_shown = vòng không có trong bản ghi hoặc quá giới hạn một lần gọi.",
        });
    }
    json!({
        "available": true,
        "player": t.riot_id,
        "rounds": t.rounds.iter().map(|r| round_line(t, r)).collect::<Vec<_>>(),
        "level_ups": level_ups(t),
        "phases": sum.phases.iter().map(|p| json!({
            "phase": p.label, "wins": p.wins, "fights": p.fights,
            "top_damage": p.mvp.as_ref().map(|m| format!("{} (TB {}/trận, cao nhất {})", s.unit_name(&m.unit), m.average, m.best)),
        })).collect::<Vec<_>>(),
        "longest_win_streak": streak(sum.win_streak),
        "longest_loss_streak": streak(sum.loss_streak),
        "worst_loss": sum.worst_loss.map(|i| round_line(t, &t.rounds[i])),
        "total_rolls": sum.rolls,
        "rolls_by_level": sum.rolls_by_level.iter().map(|(level, rolls)| format!("cấp {level}: {rolls}")).collect::<Vec<_>>(),
        "most_gold_kept": sum.richest.and_then(|i| Some(format!("{} vàng ở {}", t.rounds[i].gold?, label(i)))),
        "boards_by_stage": boards_by_stage(s, t),
        "rounds_not_shown": missing,
        "note": "Máu, vàng, cấp là lúc kết thúc vòng; (thứ n) = hạng theo máu trong phòng sau vòng đó. Roll = số lần làm mới cửa hàng trong vòng. Không có lõi. Muốn xem bàn hai bên, mua gì, sát thương của vòng nào thì gọi lại với rounds.",
    })
}

pub struct GetMatchRounds;

impl ChatTool for GetMatchRounds {
    fn name(&self) -> &'static str {
        "get_match_rounds"
    }
    fn description(&self) -> &'static str {
        "Diễn biến từng vòng của một trận đã đấu: máu, vàng, cấp, số lần roll, thắng thua với ai, chuỗi, bàn cờ cuối mỗi giai đoạn. Truyền rounds (VD [\"4-2\"]) để xem kỹ vòng đó: bàn và vị trí hai bên, hàng chờ, tướng đã mua, sát thương. Chỉ có với trận người chơi bật app MetaTFT (get_match_detail trả về has_round_data = true). Dùng khi cần biết trận xoay chuyển lúc nào, nhịp lên cấp / roll, hoặc vì sao thua một vòng."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "match_id": {"type": "string", "description": "Mã trận Riot, dạng SERVER_SỐ (VD VN2_1667872406)"},
            "player": {"type": "string", "description": "Người cần xem: \"me\" (mặc định) hoặc Riot ID Tên#TAG"},
            "region": {"type": "string", "description": "Server của người chơi (mặc định lấy theo mã trận)"},
            "rounds": {"type": "array", "items": {"type": "string"}, "maxItems": MAX_DETAILED, "description": "Vòng cần xem kỹ, VD [\"4-2\", \"5-1\"]. Bỏ trống = tổng quan cả trận"}},
            "required": ["match_id"]})
    }
    fn label(&self, args: &Value) -> String {
        let rounds = string_list(args, "rounds");
        if rounds.is_empty() { "Xem diễn biến từng vòng".to_string() } else { format!("Xem kỹ vòng {}", rounds.join(", ")) }
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let found = locate_match(ctx, args)?;
        let Some(m) = found.listed().filter(|m| !m.timeline_url.is_empty()) else {
            return Ok(json!({ "available": false, "note": "Trận này không có bản ghi từng vòng của người chơi đó (chỉ có khi họ bật app MetaTFT lúc chơi). Chỉ dùng dữ liệu cuối trận, không đoán diễn biến." }));
        };
        let timeline = fetch_match_timeline(&m.timeline_url, m.placement)?;
        Ok(match_rounds_json(&ctx.snapshot, &timeline, &string_list(args, "rounds")))
    }
}
