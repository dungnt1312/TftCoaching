//! AI chat tool `save_team_comp`: the model builds a team (champions by name, stars, items, an
//! optional row) and saves it under a name in the builder's saved list (`team-planner.json`),
//! which the "Đội hình của tôi" tab and "Xếp đội hình" show. Saving under an existing name
//! overwrites it.

use crate::llm_chat_tool_board::{item_ids, unit_id};
use crate::llm_chat_tool_registry::{ChatTool, ToolContext, string_list};
use crate::meta_snapshot::MetaSnapshot;
use crate::team_planner_board::{BOARD_COLS, BOARD_ROWS, MAX_ITEMS, MAX_STAR, TeamBoard};
use crate::team_planner_store::update_saved_teams;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

/// Builds a board from the tool's `units` argument. Each unit goes to the first free hex of its
/// `row` (1 = front … 4 = back; full row or no row → first free hex, front first). Names that match
/// nothing (units and items) are returned in the second value; extra items beyond 3 are dropped.
pub fn board_from_args(s: &MetaSnapshot, units: &Value) -> (TeamBoard, Vec<String>) {
    let mut board = TeamBoard::default();
    let mut unknown = Vec::new();
    for u in units.as_array().into_iter().flatten() {
        let name = u["name"].as_str().unwrap_or("");
        let Some(id) = unit_id(s, name) else {
            unknown.push(name.to_string());
            continue;
        };
        let row = u["row"].as_u64().map(|r| (r.clamp(1, BOARD_ROWS as u64) - 1) as usize);
        let in_row = row.and_then(|r| (r * BOARD_COLS..(r + 1) * BOARD_COLS).find(|&c| board.cells[c].is_none()));
        let cell = match in_row {
            Some(c) => {
                board.place(&id, c);
                c
            }
            None => match board.add(&id) {
                Some(c) => c,
                None => break, // board full
            },
        };
        if let Some(Some(p)) = board.cells.get_mut(cell) {
            p.star = u["star"].as_u64().unwrap_or(1).clamp(1, MAX_STAR as u64) as u8;
        }
        for item in item_ids(s, string_list(u, "items"), &mut unknown).into_iter().take(MAX_ITEMS) {
            board.add_item(cell, &item);
        }
    }
    (board, unknown)
}

pub struct SaveTeamComp;

impl ChatTool for SaveTeamComp {
    fn name(&self) -> &'static str {
        "save_team_comp"
    }
    fn description(&self) -> &'static str {
        "Tạo và lưu một đội hình vào \"Đội hình của tôi\" (trang Đội hình, mở được trên bàn Xếp đội hình). Dùng khi anh nhờ tạo / lưu / ghi lại \
một đội hình. Truyền đủ tướng (tên, sao, trang bị, hàng 1 = trước … 4 = sau: đỡ đòn hàng trước, carry hàng sau). \
Muốn lưu đội hình meta thì gọi get_comp_details trước để lấy tướng + đồ. Trùng tên sẽ ghi đè."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "name": {"type": "string", "description": "Tên đội hình, VD \"K/DA Ahri reroll\""},
            "units": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"},
                "star": {"type": "integer", "description": "1-3, mặc định 1"},
                "items": {"type": "array", "items": {"type": "string"}, "description": "Tối đa 3 trang bị"},
                "row": {"type": "integer", "description": "1-4, 1 = hàng trước"}},
                "required": ["name"]}}},
            "required": ["name", "units"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Lưu đội hình \"{}\"", args["name"].as_str().unwrap_or("").trim())
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let (board, unknown) = board_from_args(s, &args["units"]);
        if board.is_empty() {
            return Err(anyhow!("Không nhận ra tướng nào: {}", unknown.join(", ")));
        }
        let name = args["name"].as_str().unwrap_or("");
        let saved = update_saved_teams(|st| st.save_team(name, &board))?;
        let traits: Vec<String> = board.traits(s).iter().filter(|t| t.tier > 0).map(|t| format!("{} {}", s.trait_name(&t.id), t.count)).collect();
        let units: Vec<String> = board.cells.iter().flatten().map(|p| format!("{} {}★", s.unit_name(&p.unit), p.star)).collect();
        Ok(json!({"saved_as": saved[0].name, "units": units, "active_traits": traits, "not_recognized": unknown, "saved_count": saved.len()}))
    }
}
