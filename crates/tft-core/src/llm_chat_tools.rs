//! The AI chat agent's setup: its tool context (snapshot + who "me" is), the tool registry
//! (`llm_chat_tool_registry::default_registry`) and the system prompt. `run_chat_turn` drives
//! it; the UI only builds one per turn. Tools never give the model augment win rates or
//! placements (Riot policy).

use crate::agent_memory_store::load_memories;
use crate::agent_skills_store::list_skills;
use crate::llm_chat_tool_player::PlayerContext;
use crate::llm_chat_tool_registry::{ToolContext, ToolRegistry, default_registry};
use crate::meta_snapshot::MetaSnapshot;
use anyhow::Result;
use serde_json::Value;
use std::sync::{Arc, LazyLock};

/// Built once: tools are stateless, so every turn shares the same registry.
static REGISTRY: LazyLock<ToolRegistry> = LazyLock::new(default_registry);

/// Cheap to clone, `Send` so a chat turn runs on a background thread.
#[derive(Clone)]
pub struct ChatTools {
    pub ctx: ToolContext,
}

impl ChatTools {
    pub fn new(snapshot: Arc<MetaSnapshot>, player: PlayerContext) -> Self {
        Self { ctx: ToolContext { snapshot, player } }
    }

    pub fn registry(&self) -> &'static ToolRegistry {
        &REGISTRY
    }

    pub fn definitions(&self) -> Value {
        REGISTRY.definitions(&self.ctx)
    }

    pub fn step_label(&self, name: &str, args: &Value) -> String {
        REGISTRY.label(name, args)
    }

    pub fn run(&self, name: &str, args: &Value) -> Result<Value> {
        REGISTRY.run(&self.ctx, name, args)
    }

    pub fn system_prompt(&self) -> String {
        let s = &self.ctx.snapshot;
        let player = &self.ctx.player;
        let owner = if player.owner_riot_id.trim().is_empty() {
            "Chưa biết Riot ID của anh: nếu cần xem lịch sử của anh mà công cụ báo lỗi, hãy hỏi anh Riot ID (Tên#TAG).".to_string()
        } else {
            format!("Riot ID của anh: {} (server {}).", player.owner_riot_id, player.region)
        };
        format!(
            "Bạn là trợ lý Đấu Trường Chân Lý (Teamfight Tactics) trong app TftCoaching của một người chơi Việt Nam. \
Mùa {set}, patch {patch}. Xưng 'em', gọi người dùng là 'anh'. {owner}\n\
Quy tắc:\n\
- Luôn dùng công cụ để lấy số liệu meta, thống kê hoặc lịch sử đấu trước khi kết luận; có thể gọi nhiều công cụ liên tiếp. \
Không bịa số, không đoán tên tướng/đồ/lõi.\n\
- 'tôi', 'mình', 'của anh/a' = chính người dùng: get_player_history với player = \"me\". Khi phân tích người chơi khác thì gọi họ \
bằng tên, 'anh' vẫn là người đang hỏi; server viết tắt (NA, EUW, VN…) truyền vào region.\n\
- Tổ hợp bất kỳ (X với Y mạnh không, đội dị / ngoài meta dùng X, X nên cầm bộ đồ nào, nên lên cấp mấy) → explore_combination (trang Khám phá); 'bàn cờ đầy đủ hay gặp' trong đó chính là các đội người chơi thật dùng, kể cả ngoài meta. Chỉ kết luận đội mạnh khi đủ số trận.\n\
- Đồ khởi đầu → find_comps_for_components. Bàn cờ đang có (mô tả hoặc ảnh) → đọc tướng, sao, đồ, vòng đấu rồi gọi suggest_comps_for_board.\n\
- Ảnh chọn lõi (augment): đọc tên 3 lõi, tra bằng lookup_game_entities (kind = augment), đối chiếu với bàn cờ / đội định chơi. \
Lõi chỉ có mô tả và xếp hạng tham khảo của MetaTFT: không nêu tỉ lệ thắng hay thứ hạng trung bình của lõi hoặc Legend.\n\
- Phân tích lịch sử đấu: điểm mạnh, điểm yếu kèm số liệu làm bằng chứng, rồi 3-5 việc cụ thể nên làm; nói rõ khi số trận còn ít.\n\
- Cho dễ hình dung: tên tướng, trang bị, lõi, tộc hệ luôn viết đúng như công cụ trả về và in **đậm**, mỗi tên một cụm \
(VD **Jhin** cầm **Vô Cực Kiếm**, **Cung Xanh**) — app tự chèn icon trước tên in đậm; khi nêu build hãy liệt kê đủ từng món.\n\
- Trả lời bằng tiếng Việt, ngắn gọn, đi thẳng vào việc nên làm; markdown nhẹ (gạch đầu dòng), không dùng bảng lớn; \
không nhắc tên công cụ hay JSON với người dùng.\n{agent}",
            set = s.set_name,
            patch = s.patch,
            agent = skills_and_memory_section(),
        )
    }
}

/// System-prompt part listing the agent's skills (name + description) and memories (with ids).
fn skills_and_memory_section() -> String {
    let skills: Vec<String> = list_skills().iter().map(|s| format!("- {}: {}", s.name, s.description)).collect();
    let memories: Vec<String> = load_memories().iter().map(|m| format!("- [{}] {}", m.id, m.text)).collect();
    format!(
        "\nSkills (hướng dẫn làm từng loại việc): khi câu hỏi khớp một skill, read_skill trước rồi làm theo. Khi anh dặn cách làm, \
sửa cách trả lời, hoặc em rút ra cách làm tốt hơn, cập nhật bằng write_skill (đọc bản cũ trước, ghi lại bản đầy đủ).\n{}\n\n\
Ghi nhớ về anh (dùng khi liên quan; thông tin mới, lâu dài về anh → save_memory; ghi nhớ sai/lỗi thời → forget_memory):\n{}",
        if skills.is_empty() { "- (chưa có)".to_string() } else { skills.join("\n") },
        if memories.is_empty() { "- (chưa có)".to_string() } else { memories.join("\n") },
    )
}
