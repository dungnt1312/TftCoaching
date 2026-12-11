//! Plain-text (Vietnamese) summary of one match of the "Người chơi" page, used by "Sao chép trận"
//! and as the body of the "Hỏi AI phân tích trận" prompt. Pure: names come in through
//! `SummaryNames` closures (the snapshot in the app, fixed strings in tests).

use super::player_rank_format::{lp_in_division, localize_rank, queue_label, signed_lp};
use super::player_time_format::{format_ago, format_date_time_utc, format_duration};
use tft_core::match_detail::MatchDetail;
use tft_core::player_history_insights::round_label;
use tft_core::player_profile::{MatchUnit, PlayerMatch};

/// Display-name lookups (unit id → name, item id → name, (trait id, tier) → "Tên 4").
pub(crate) struct SummaryNames<'a> {
    pub unit: &'a dyn Fn(&str) -> String,
    pub item: &'a dyn Fn(&str) -> String,
    pub trait_count: &'a dyn Fn(&str, u8) -> String,
}

/// "Ahri ★★ [Đồ A, Đồ B]".
pub(crate) fn unit_line(u: &MatchUnit, names: &SummaryNames) -> String {
    let mut line = format!("{} {}", (names.unit)(&u.id), "★".repeat(u.stars.clamp(0, 5) as usize));
    if !u.items.is_empty() {
        line.push_str(&format!(" [{}]", u.items.iter().map(|i| (names.item)(i)).collect::<Vec<_>>().join(", ")));
    }
    line.trim().to_string()
}

/// Summary of the match; `notes` = the analysis notes when the lobby is loaded (may be empty).
pub(crate) fn match_summary_text(player: &str, region: &str, m: &PlayerMatch, now_ms: u64, notes: &[String], names: &SummaryNames) -> String {
    let mut out = vec![format!("Trận TFT của {player} ({region})")];
    out.push(format!("- Hạng: #{} · {}", m.placement, queue_label(m.queue_id)));
    out.push(format!("- Thời gian: {} ({})", format_date_time_utc(m.timestamp_ms), format_ago(m.timestamp_ms, now_ms)));
    let length = [format_duration(m.duration_s), if m.last_round > 0 { format!("vòng {}", round_label(m.last_round)) } else { String::new() }];
    let length = length.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
    if !length.is_empty() {
        out.push(format!("- Thời lượng: {length}"));
    }
    out.push(format!("- Cấp cuối: {}", m.level));
    if let Some(after) = m.rating_after {
        let delta = m.lp_delta.map(|d| format!(" ({} ĐNG)", signed_lp(d))).unwrap_or_default();
        out.push(format!("- ĐNG sau trận: {}{delta}", lp_in_division(after)));
    } else if let Some(d) = m.lp_delta {
        out.push(format!("- ĐNG thay đổi: {}", signed_lp(d)));
    }
    if !m.lobby_rating.is_empty() {
        out.push(format!("- Hạng phòng: {}", localize_rank(&m.lobby_rating)));
    }
    if !m.patch.is_empty() {
        out.push(format!("- Phiên bản: {}", m.patch));
    }
    if !m.traits.is_empty() {
        out.push(format!("- Tộc/Hệ: {}", m.traits.iter().map(|(id, tier)| (names.trait_count)(id, *tier)).collect::<Vec<_>>().join(", ")));
    }
    if !m.units.is_empty() {
        out.push("- Đội hình cuối:".to_string());
        out.extend(m.units.iter().map(|u| format!("  • {}", unit_line(u, names))));
    }
    if !notes.is_empty() {
        out.push("- Nhận xét tự động:".to_string());
        out.extend(notes.iter().map(|n| format!("  • {n}")));
    }
    if !m.match_id.is_empty() {
        out.push(format!("- Mã trận: {}", m.match_id));
    }
    out.join("\n")
}

/// "Hỏi AI phân tích trận": only the match id + who to analyse. The chat model fetches the lobby
/// and the app's analysis itself with its `get_match_detail` tool (and more if it needs).
pub(crate) fn ask_ai_prompt(match_id: &str, riot_id: &str, region: &str) -> String {
    format!(
        "Phân tích trận {match_id} của {riot_id} (server {region}) theo skill phan-tich-tran: đọc skill bằng read_skill,          lấy dữ liệu bằng get_match_detail, tự tổng hợp rồi chỉ ra 3 lỗi lớn nhất và cách cải thiện cụ thể."
    )
}

/// Boards of the top `n` placements of a loaded lobby (skipping the analysed player `me`), one
/// line each, for the AI prompt: "#1 Tên (Vàng II): Tộc A 4 | Ahri ★★ [Đồ], ...".
pub(crate) fn winner_lines(detail: &MatchDetail, n: usize, me: Option<usize>, names: &SummaryNames) -> Vec<String> {
    detail
        .players
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != me)
        .take(n)
        .map(|(_, p)| {
            let traits = p.traits.iter().map(|t| (names.trait_count)(&t.id, t.tier_current)).collect::<Vec<_>>().join(", ");
            let units = p.units.iter().map(|u| unit_line(u, names)).collect::<Vec<_>>().join(", ");
            let who = if p.riot_id.is_empty() { "(ẩn danh)" } else { p.riot_id.as_str() };
            format!("#{} {who}: {traits} | {units}", p.placement)
        })
        .collect()
}

/// MetaTFT profile page of a player: `https://www.metatft.com/player/<region>/<name>-<tag>`.
/// `None` when the Riot ID has no `#tag`.
pub(crate) fn metatft_profile_url(region: &str, riot_id: &str) -> Option<String> {
    let (name, tag) = riot_id.rsplit_once('#')?;
    let (name, tag) = (name.trim(), tag.trim());
    if name.is_empty() || tag.is_empty() || region.trim().is_empty() {
        return None;
    }
    Some(format!("https://www.metatft.com/player/{}/{}-{}", region.trim().to_lowercase(), url_encode(name), url_encode(tag)))
}

/// Percent-encodes everything but RFC 3986 unreserved characters (UTF-8 bytes).
fn url_encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> SummaryNames<'static> {
        SummaryNames { unit: &|id| id.to_uppercase(), item: &|id| format!("Đồ {id}"), trait_count: &|id, tier| format!("{id} {}", tier * 2) }
    }

    fn sample() -> PlayerMatch {
        PlayerMatch {
            placement: 3,
            timestamp_ms: 1_796_891_651_000,
            queue_id: 1100,
            patch: "16.5".into(),
            duration_s: 2043,
            level: 9,
            lobby_rating: "GOLD II 10 LP".into(),
            units: vec![MatchUnit { id: "ahri".into(), stars: 2, items: vec!["a".into(), "b".into()] }, MatchUnit { id: "zed".into(), stars: 1, items: vec![] }],
            traits: vec![("mage".into(), 2)],
            last_round: 61,
            match_id: "VN2_123".into(),
            lp_delta: Some(-13),
            rating_after: Some(1471),
            ..Default::default()
        }
    }

    #[test]
    fn summary_has_all_sections() {
        let text = match_summary_text("A#1", "VN2", &sample(), 1_796_891_651_000 + 7_200_000, &["Thiếu đồ".to_string()], &names());
        for expected in ["Trận TFT của A#1 (VN2)", "Hạng: #3 · Xếp hạng", "10/12/2026 08:34 UTC (2 giờ trước)", "34:03", "Cấp cuối: 9", "71 (−13 ĐNG)", "Hạng phòng: Vàng II", "mage 4", "AHRI ★★ [Đồ a, Đồ b]", "• ZED ★", "Thiếu đồ", "Mã trận: VN2_123"] {
            assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
        }
    }

    #[test]
    fn summary_skips_unknown_parts() {
        let m = PlayerMatch { placement: 1, level: 8, ..Default::default() };
        let text = match_summary_text("B#2", "KR", &m, 0, &[], &names());
        assert!(!text.contains("Thời lượng") && !text.contains("Mã trận") && !text.contains("Nhận xét"));
    }

    #[test]
    fn prompt_names_match_player_and_tool() {
        let p = ask_ai_prompt("VN2_1", "A#B", "VN2");
        assert!(p.contains("VN2_1") && p.contains("A#B") && p.contains("get_match_detail") && p.contains("phan-tich-tran"));
    }

    #[test]
    fn winners_skip_me_and_cap() {
        let player = |placement: u8, id: &str| tft_core::match_detail::LobbyPlayer { placement, riot_id: id.into(), units: vec![MatchUnit { id: "ahri".into(), stars: 3, items: vec![] }], ..Default::default() };
        let detail = MatchDetail { players: vec![player(1, "W1#1"), player(2, "Me#1"), player(3, "W3#1"), player(4, "W4#1")], ..Default::default() };
        let lines = winner_lines(&detail, 2, Some(1), &names());
        assert_eq!(lines, vec!["#1 W1#1:  | AHRI ★★★".to_string(), "#3 W3#1:  | AHRI ★★★".to_string()]);
    }

    #[test]
    fn profile_url_is_encoded() {
        assert_eq!(metatft_profile_url("VN2", "Tên Hay#VN2").unwrap(), "https://www.metatft.com/player/vn2/T%C3%AAn%20Hay-VN2");
        assert_eq!(metatft_profile_url("KR", "no-tag"), None);
    }
}
