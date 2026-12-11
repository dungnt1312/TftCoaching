//! Rule-based coaching: turns a `CoachingReport` into short Vietnamese tips, warnings first,
//! each with the numbers behind it. Thresholds are relative (placement, share of games), never
//! tied to a set, so they keep working across seasons.

use crate::meta_snapshot::MetaSnapshot;
use crate::player_coaching_analysis::CoachingReport;
use serde::Serialize;

/// Below this many games every tip carries a small-sample caveat.
pub const MIN_RELIABLE_GAMES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum TipTone {
    /// Something costing placements.
    Warning,
    /// Worth trying.
    Suggestion,
    /// Working well, keep doing it.
    Strength,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoachingTip {
    pub tone: TipTone,
    pub title: String,
    /// One or two sentences with the evidence.
    pub detail: String,
}

fn tip(tone: TipTone, title: impl Into<String>, detail: impl Into<String>) -> CoachingTip {
    CoachingTip { tone, title: title.into(), detail: detail.into() }
}

/// All tips for the report, warnings first then suggestions then strengths.
pub fn coaching_tips(report: &CoachingReport, snapshot: &MetaSnapshot) -> Vec<CoachingTip> {
    let games = report.summary.games;
    if games == 0 {
        return vec![tip(TipTone::Suggestion, "Chưa có trận nào", "Chơi vài trận rồi bấm làm mới để nhận phân tích.")];
    }
    let mut tips = Vec::new();
    overall_tips(report, &mut tips);
    comp_tips(report, snapshot, &mut tips);
    level_tips(report, &mut tips);
    board_and_item_tips(report, snapshot, &mut tips);
    if games < MIN_RELIABLE_GAMES {
        tips.push(tip(TipTone::Suggestion, "Mẫu còn nhỏ", format!("Mới có {games} trận: xem các nhận xét như gợi ý, chơi thêm để số liệu chắc hơn.")));
    }
    tips.sort_by_key(|t| t.tone);
    tips
}

fn overall_tips(r: &CoachingReport, tips: &mut Vec<CoachingTip>) {
    let s = &r.summary;
    if s.top4_rate >= 60. {
        tips.push(tip(TipTone::Strength, "Phong độ tốt", format!("Top 4 {:.0}% ({} trận), hạng TB {:.2}.", s.top4_rate, s.games, s.avg_place)));
    } else if s.top4_rate < 45. {
        tips.push(tip(TipTone::Warning, "Đang rơi top 4 nhiều", format!("Top 4 chỉ {:.0}% ({} trận), hạng TB {:.2}: ưu tiên chơi chắc, ít force.", s.top4_rate, s.games, s.avg_place)));
    }
    if let (Some(first), Some(last)) = (&r.lp_first, &r.lp_last) {
        let delta = last.rating_numeric - first.rating_numeric;
        if last.games > first.games && delta != 0 {
            let (tone, word) = if delta > 0 { (TipTone::Strength, "tăng") } else { (TipTone::Warning, "giảm") };
            tips.push(tip(tone, format!("LP {word} {}", delta.abs()), format!("Sau {} trận rank gần nhất.", last.games - first.games)));
        }
    }
}

fn comp_tips(r: &CoachingReport, snapshot: &MetaSnapshot, tips: &mut Vec<CoachingTip>) {
    // Comps already flagged as underperforming (not repeated by the "worst game" tip).
    let mut flagged: Vec<&str> = Vec::new();
    for c in r.comps.iter().filter(|c| c.games >= 2) {
        let Some(meta) = c.meta_avg_place else { continue };
        if c.avg_place <= 3.5 {
            tips.push(tip(TipTone::Strength, format!("Đội tủ: {}", c.title), format!("{} trận, hạng TB {:.1} (meta {:.2}). Cứ chơi khi được đồ/tướng phù hợp.", c.games, c.avg_place, meta)));
        } else if c.avg_place - meta >= 1.0 {
            flagged.extend(c.comp_id.as_deref());
            tips.push(tip(
                TipTone::Warning,
                format!("{} đang kém hơn meta", c.title),
                format!("{} trận, hạng TB {:.1} so với {:.2} của meta: xem lại tab Vị trí / Tướng & trang bị của đội này.", c.games, c.avg_place, meta),
            ));
        }
    }
    // The worst result worth a second look (single games included, so it shows early).
    let worst = r
        .comps
        .iter()
        .filter(|c| c.comp_id.as_deref().is_some_and(|id| !flagged.contains(&id)) && c.avg_place >= 6.5)
        .max_by(|a, b| a.avg_place.total_cmp(&b.avg_place).then_with(|| b.comp_id.cmp(&a.comp_id)));
    if let Some(worst) = worst {
        tips.push(tip(
            TipTone::Suggestion,
            format!("Xem lại ván {}", worst.title),
            format!(
                "{} trận, hạng TB {:.1} (meta {:.2}): mở đội này ở trang Đội hình để so vị trí, đồ và thời điểm lên cấp.",
                worst.games,
                worst.avg_place,
                worst.meta_avg_place.unwrap_or_default()
            ),
        ));
    }
    let off = r.comps.iter().find(|c| c.comp_id.is_none());
    if let Some(off) = off.filter(|o| o.games as f64 >= r.summary.games as f64 * 0.4 && o.avg_place > 4.5) {
        let best: Vec<&str> = snapshot.comps.iter().filter(|c| !c.situational).take(3).map(|c| c.title.as_str()).collect();
        let try_these = if best.is_empty() { String::new() } else { format!(" Thử các đội mạnh nhất hiện tại: {}.", best.join(", ")) };
        tips.push(tip(
            TipTone::Suggestion,
            "Hay chơi đội ngoài meta",
            format!("{} / {} trận không khớp đội meta nào, hạng TB {:.1}.{try_these}", off.games, r.summary.games, off.avg_place),
        ));
    }
}

fn level_tips(r: &CoachingReport, tips: &mut Vec<CoachingTip>) {
    let l = &r.level;
    if l.bot4_at_7_or_lower >= 2 {
        tips.push(tip(
            TipTone::Warning,
            "Bị loại khi còn cấp thấp",
            format!("{} trận bot 4 kết thúc ở cấp ≤ 7 (bot 4 TB cấp {:.1}, top 4 TB cấp {:.1}). Thử lên cấp 8 sớm hơn khi máu còn ổn.", l.bot4_at_7_or_lower, l.avg_bot4, l.avg_top4),
        ));
    }
}

fn board_and_item_tips(r: &CoachingReport, snapshot: &MetaSnapshot, tips: &mut Vec<CoachingTip>) {
    // Two games at least: one short board can be a 2-slot unit or a lost slot item, not a habit.
    if r.board.games_with_empty_slots >= 2 {
        tips.push(tip(TipTone::Warning, "Bàn cờ thiếu tướng", format!("{} trận kết thúc với số tướng ít hơn cấp: luôn lấp đủ ô, kể cả tướng dự bị.", r.board.games_with_empty_slots)));
    }
    if r.items.games_with_loose_components >= 2 {
        tips.push(tip(
            TipTone::Warning,
            "Còn mảnh đồ chưa ghép",
            format!("{} trận kết thúc với mảnh đồ lẻ trên bàn: ghép thành đồ hoàn chỉnh (kể cả đồ phụ) trước khi bị loại.", r.items.games_with_loose_components),
        ));
    }
    let items = &r.items;
    if items.carry_builds >= 3 {
        let share = items.carry_builds_meta as f64 / items.carry_builds as f64;
        if share < 0.5 {
            let example = items.off_meta_examples.first().map(|(unit, own, best)| {
                let names = |ids: &[String]| ids.iter().map(|i| snapshot.item_name(i)).collect::<Vec<_>>().join(", ");
                format!(" Ví dụ {}: anh lên {} — phổ biến: {}.", snapshot.unit_name(unit), names(own), names(best))
            });
            tips.push(tip(
                TipTone::Suggestion,
                "Đồ carry lệch build phổ biến",
                format!("Chỉ {}/{} carry 3 món khớp build phổ biến.{}", items.carry_builds_meta, items.carry_builds, example.unwrap_or_default()),
            ));
        } else {
            tips.push(tip(TipTone::Strength, "Lên đồ chuẩn", format!("{}/{} carry 3 món khớp build phổ biến.", items.carry_builds_meta, items.carry_builds)));
        }
    }
}
