//! Agent skills of the AI chat: reusable how-to notes the model follows for a kind of question
//! ("chọn lõi từ ảnh", "phân tích lịch sử đấu", ...). One markdown file per skill in
//! `%APPDATA%\TftCoaching\agent-skills\<name>.md` with a `name` / `description` header. The
//! model sees every name + description in its system prompt, reads a skill with `read_skill` and
//! creates / improves one with `write_skill`. A first run seeds `DEFAULT_SKILLS`.

use crate::agent_skills_default_upgrade::is_retired_default;
use crate::meta_cache_store::cache_dir;
use anyhow::{Context, Result, anyhow};
use std::path::PathBuf;

pub const MAX_SKILLS: usize = 50;
pub const MAX_SKILL_CHARS: usize = 6000;
pub const MAX_DESCRIPTION_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    /// Slug: `a-z`, `0-9`, `-` (also the file name).
    pub name: String,
    pub description: String,
    pub content: String,
}

/// (name, description, content) seeded on the first run; defaults added later are seeded once
/// into existing installs too (see `ensure_seeded`).
const DEFAULT_SKILLS: [(&str, &str, &str); 5] = [
    (
        "chon-loi",
        "Chọn 1 trong 3 lõi (augment) từ ảnh chụp màn hình hoặc tên lõi anh gửi.",
        "1. Đọc tên 3 lõi, vòng đấu, tướng/sao/đồ trên bàn và ghế, máu, vàng trong ảnh.\n\
2. Tra 3 lõi bằng lookup_game_entities (kind = augment): mô tả + bậc tham khảo MetaTFT.\n\
3. Gọi suggest_comps_for_board với bàn cờ đọc được để biết đội đang hướng tới.\n\
4. Gọi get_comp_details cho đội đó: recommended_augments là lõi pro MetaTFT khuyên dùng (bậc S-D). Chọn lõi hợp đội đó nhất, lõi nằm trong danh sách khuyên dùng / bậc cao được cộng điểm; ưu tiên lõi kinh tế/đồ khi bàn chưa rõ hướng, lõi sức mạnh khi đã chốt đội.\n\
5. Trả lời: lõi nên chọn (in đậm) + 2-3 lý do ngắn, rồi 1 câu vì sao không chọn 2 lõi kia.\n\
Được nêu bậc S-D của MetaTFT; MetaTFT không có tỉ lệ thắng / hạng TB của lõi nên không bịa số đó.",
    ),
    (
        "phan-tich-lich-su-dau",
        "Phân tích lịch sử đấu (của anh hoặc người khác): điểm mạnh, điểm yếu, việc nên làm.",
        "1. Gọi get_player_history (player = \"me\" hoặc Riot ID + server), 20 ván nếu anh không nói số.\n\
2. Nhìn tổng quan: rank, hạng TB, top 4, LP thay đổi.\n\
3. Điểm mạnh: đội chơi tốt hơn meta, lên đồ chuẩn, nâng sao tốt.\n\
4. Điểm yếu: các ván bot 4 (cấp, vòng chết, đội, đồ lệch), đồ lẻ chưa ghép, ô trống.\n\
5. Kết thúc bằng 3-5 việc cụ thể, việc quan trọng nhất trước; nói rõ khi số ván ít.",
    ),
    (
        "do-khoi-dau",
        "Chọn hướng chơi từ các mảnh đồ khởi đầu (đầu game, chưa chốt đội).",
        "1. Gọi find_comps_for_components với đúng các mảnh anh có (lặp lại mảnh trùng).\n\
2. Đưa 1 hướng chính + 1-2 hướng dự phòng, mỗi hướng: carry, món ghép được ngay, cách lên cấp.\n\
3. Khuyên có nên ghép đồ sớm (giữ máu) hay giữ mảnh chờ thêm thông tin.",
    ),
    (
        "phan-tich-tran",
        "Phân tích / trả lời câu hỏi về một trận cụ thể theo mã trận (VN2_...): đội hình, đồ, so với phòng, vì sao ra hạng đó.",
        include_str!("default_agent_skills/phan-tich-tran.md"),
    ),
    (
        "huong-dan-doi-hinh",
        "Hướng dẫn chơi một đội hình meta: vào đội, lên cấp, chủ lực + đồ, mở khoá, khắc chế, mẹo đặt vị trí.",
        include_str!("default_agent_skills/huong-dan-doi-hinh.md"),
    ),
];

/// Defaults that existed before the seeded-list marker: already offered to every install.
const ORIGINAL_DEFAULTS: [&str; 3] = ["chon-loi", "phan-tich-lich-su-dau", "do-khoi-dau"];

/// Marker listing every default already offered once (a default the user deleted stays deleted).
fn seeded_marker() -> PathBuf {
    skills_dir().join(".seeded")
}

fn skills_dir() -> PathBuf {
    cache_dir().join("agent-skills")
}

/// Normalized slug for a skill name ("Chọn Lõi" → "chon-loi"); `None` when nothing usable is left.
pub fn skill_slug(name: &str) -> Option<String> {
    let folded = crate::text_search::normalize(name);
    let slug: String = folded.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let slug: String = slug.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(60).collect();
    (!slug.is_empty()).then_some(slug)
}

fn to_file_text(skill: &Skill) -> String {
    format!("---\nname: {}\ndescription: {}\n---\n{}\n", skill.name, skill.description.replace('\n', " "), skill.content.trim())
}

fn parse_file_text(name: &str, text: &str) -> Skill {
    let text = text.replace("\r\n", "\n");
    let (header, body) = text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n")).unwrap_or(("", text.as_str()));
    let description = header.lines().find_map(|l| l.strip_prefix("description:")).unwrap_or("").trim().to_string();
    Skill { name: name.to_string(), description, content: body.trim().to_string() }
}

/// Writes every default not offered yet (all of them on the first run; later only new ones),
/// then records them in the marker so a default the user deleted stays deleted. A default the app
/// rewrote since replaces its old text if nobody edited it.
fn ensure_seeded() {
    let dir = skills_dir();
    let fresh = !dir.exists();
    if fresh && std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut offered: Vec<String> = match std::fs::read_to_string(seeded_marker()) {
        Ok(text) => text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        // Installs from before the marker got the original defaults on their first run.
        Err(_) if !fresh => ORIGINAL_DEFAULTS.iter().map(|s| s.to_string()).collect(),
        Err(_) => Vec::new(),
    };
    let mut changed = false;
    for (name, description, content) in DEFAULT_SKILLS {
        let path = dir.join(format!("{name}.md"));
        let known = offered.iter().any(|o| o == name);
        let outdated = std::fs::read_to_string(&path).is_ok_and(|text| is_retired_default(name, &parse_file_text(name, &text).content));
        if outdated || (!known && !path.exists()) {
            let skill = Skill { name: name.into(), description: description.into(), content: content.trim().into() };
            let _ = std::fs::write(path, to_file_text(&skill));
        }
        if known {
            continue;
        }
        offered.push(name.to_string());
        changed = true;
    }
    if changed {
        let _ = std::fs::write(seeded_marker(), offered.join("\n"));
    }
}

/// Every skill, by name.
pub fn list_skills() -> Vec<Skill> {
    ensure_seeded();
    let Ok(dir) = std::fs::read_dir(skills_dir()) else { return Vec::new() };
    let mut out: Vec<Skill> = dir
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_stem()?.to_str()?.to_string();
            if path.extension()? != "md" {
                return None;
            }
            Some(parse_file_text(&name, &std::fs::read_to_string(&path).ok()?))
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn read_skill(name: &str) -> Option<Skill> {
    let slug = skill_slug(name)?;
    ensure_seeded();
    let text = std::fs::read_to_string(skills_dir().join(format!("{slug}.md"))).ok()?;
    Some(parse_file_text(&slug, &text))
}

/// Creates or replaces a skill; returns the stored slug.
pub fn write_skill(name: &str, description: &str, content: &str) -> Result<String> {
    let slug = skill_slug(name).ok_or_else(|| anyhow!("Tên skill không hợp lệ"))?;
    let description = description.trim();
    let content = content.trim();
    anyhow::ensure!(!description.is_empty() && description.chars().count() <= MAX_DESCRIPTION_CHARS, "Mô tả skill phải có, tối đa {MAX_DESCRIPTION_CHARS} ký tự");
    anyhow::ensure!(!content.is_empty() && content.chars().count() <= MAX_SKILL_CHARS, "Nội dung skill phải có, tối đa {MAX_SKILL_CHARS} ký tự");
    let exists = read_skill(&slug).is_some();
    anyhow::ensure!(exists || list_skills().len() < MAX_SKILLS, "Đã đủ {MAX_SKILLS} skill: sửa hoặc xóa bớt skill cũ");
    let skill = Skill { name: slug.clone(), description: description.into(), content: content.into() };
    std::fs::write(skills_dir().join(format!("{slug}.md")), to_file_text(&skill)).context("không ghi được skill")?;
    Ok(slug)
}

pub fn delete_skill(name: &str) {
    if let Some(slug) = skill_slug(name) {
        let _ = std::fs::remove_file(skills_dir().join(format!("{slug}.md")));
    }
}
