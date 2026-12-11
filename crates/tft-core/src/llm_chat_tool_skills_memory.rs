//! AI chat tools that let the agent improve itself: `read_skill` / `write_skill` (how-to notes in
//! `agent_skills_store`) and `save_memory` / `forget_memory` (long-term facts in
//! `agent_memory_store`). Both lists are summarized in the system prompt every turn.

use crate::agent_memory_store::{forget_memory, save_memory};
use crate::agent_skills_store::{read_skill, write_skill};
use crate::llm_chat_tool_registry::{ChatTool, ToolContext};
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

fn text<'a>(args: &'a Value, key: &str) -> &'a str {
    args[key].as_str().unwrap_or("").trim()
}

pub struct ReadSkill;

impl ChatTool for ReadSkill {
    fn name(&self) -> &'static str {
        "read_skill"
    }
    fn description(&self) -> &'static str {
        "Đọc toàn bộ hướng dẫn của một skill (danh sách skill có trong system prompt). Đọc trước khi làm loại việc skill đó mô tả."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Đọc skill {}", text(args, "name"))
    }
    fn run(&self, _ctx: &ToolContext, args: &Value) -> Result<Value> {
        let skill = read_skill(text(args, "name")).ok_or_else(|| anyhow!("Không có skill \"{}\"", text(args, "name")))?;
        Ok(json!({"name": skill.name, "description": skill.description, "content": skill.content}))
    }
}

pub struct WriteSkill;

impl ChatTool for WriteSkill {
    fn name(&self) -> &'static str {
        "write_skill"
    }
    fn description(&self) -> &'static str {
        "Tạo mới hoặc cập nhật (ghi đè) một skill: các bước làm một loại việc. Dùng khi anh dặn cách làm, khi anh sửa cách trả lời, \
hoặc khi rút ra cách làm tốt hơn. Khi cập nhật, đọc skill cũ trước rồi ghi lại bản đầy đủ."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "name": {"type": "string", "description": "Tên ngắn dạng slug, VD 'chon-loi'"},
            "description": {"type": "string", "description": "Một câu: khi nào dùng skill này (tối đa 200 ký tự)"},
            "content": {"type": "string", "description": "Các bước / quy tắc, markdown ngắn gọn (tối đa 6000 ký tự)"}},
            "required": ["name", "description", "content"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Cập nhật skill {}", text(args, "name"))
    }
    fn run(&self, _ctx: &ToolContext, args: &Value) -> Result<Value> {
        let slug = write_skill(text(args, "name"), text(args, "description"), text(args, "content"))?;
        Ok(json!({"saved": slug}))
    }
}

pub struct SaveMemory;

impl ChatTool for SaveMemory {
    fn name(&self) -> &'static str {
        "save_memory"
    }
    fn description(&self) -> &'static str {
        "Ghi nhớ lâu dài một điều ngắn gọn về anh để dùng ở các cuộc trò chuyện sau: mục tiêu rank, đội/lối chơi ưa thích, điều anh dặn, \
thông tin bạn bè hay xem (Riot ID + server). Không lưu điều chỉ đúng trong ván hiện tại."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"text": {"type": "string", "description": "Một câu, tối đa 300 ký tự"}}, "required": ["text"]})
    }
    fn label(&self, _args: &Value) -> String {
        "Ghi nhớ".into()
    }
    fn run(&self, _ctx: &ToolContext, args: &Value) -> Result<Value> {
        let entry = save_memory(text(args, "text"))?;
        Ok(json!({"saved_id": entry.id}))
    }
}

pub struct ForgetMemory;

impl ChatTool for ForgetMemory {
    fn name(&self) -> &'static str {
        "forget_memory"
    }
    fn description(&self) -> &'static str {
        "Xóa một ghi nhớ đã sai hoặc lỗi thời (id có trong system prompt). Khi sửa: xóa cái cũ rồi save_memory cái mới."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"id": {"type": "integer"}}, "required": ["id"]})
    }
    fn label(&self, _args: &Value) -> String {
        "Xóa ghi nhớ cũ".into()
    }
    fn run(&self, _ctx: &ToolContext, args: &Value) -> Result<Value> {
        let id = args["id"].as_u64().ok_or_else(|| anyhow!("Thiếu id"))?;
        Ok(json!({"removed": forget_memory(id)?}))
    }
}
