//! Left column card of the "Lịch sử đấu" page (MetaTFT layout): big rank emblem, Riot ID, rank
//! line, region chip, ladder position, the "Tổng Kết" tiles, the "Thẻ Người Chơi" pills and, on a
//! narrow page, the ranks of earlier sets.

use super::player_overview_cards::thousands;
use super::player_profile_icon_view::profile_icon;
use super::player_rank_emblem_view::rank_emblem;
use super::player_rank_format::{avg_place_color, localize_rank, rank_tier_color};
use super::player_style_view::render_style_tags;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::avg_place;
use crate::ui::ui_layout::ui_card;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::player_profile::{PlayerMatch, PlayerProfile};
use tft_core::player_style_tags::PlayerStyle;
use tft_core::rank_emblem_cache::EmblemSize;

/// Width of the whole left column (profile card + follow cards).
pub(crate) const LEFT_COLUMN_W: f32 = 260.;
const BIG_EMBLEM_PX: f32 = 150.;
/// Profile icon drawn in the middle of the big emblem (MetaTFT puts it in the crest).
const AVATAR_PX: f32 = 64.;

/// "Tổng Kết" style heading with a small right-aligned note.
pub(crate) fn section_heading(title: &str, note: Option<String>, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .justify_between()
        .items_baseline()
        .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .children(note.map(|n| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(n)))
}

/// "VN2" → "VN" (MetaTFT shows the region without the shard number).
fn short_region(region: &str) -> &str {
    region.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// "... 98 LP" → "... 98 ĐNG" (Vietnamese for league points).
pub(crate) fn dng_label(text: &str) -> String {
    text.replace(" LP", " ĐNG")
}

fn identity(profile: &PlayerProfile, cx: &App) -> Div {
    let tk = tokens(cx);
    let (name, tag) = profile.riot_id.rsplit_once('#').map(|(n, t)| (n.to_string(), format!("#{t}"))).unwrap_or((profile.riot_id.clone(), String::new()));
    let ranked = !profile.rank_text.is_empty();
    let rank = if ranked { dng_label(&localize_rank(&profile.rank_text)) } else { "Chưa xếp hạng".to_string() };
    let color = rank_tier_color(&profile.rank_text);
    let chip = |text: String| {
        div().px(px(8.)).py(px(2.)).rounded(px(radius::MD)).bg(tk.fill_secondary).text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(text)
    };
    let ladder = profile.server_rank.map(|(pos, total)| {
        let share = pos as f64 / total as f64 * 100.;
        let top = if share >= 0.01 { format!("Top {share:.1}%").replace('.', ",") } else { "Top 0,01%".to_string() };
        h_flex().gap(px(4.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Bậc Xếp Hạng").child(
            div().font_weight(FontWeight::BOLD).text_color(tk.text).child(format!("#{}", thousands(pos))),
        ).child(format!("· {top}"))
    });
    v_flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(BIG_EMBLEM_PX))
                .child(rank_emblem(&profile.rank_text, EmblemSize::Big, BIG_EMBLEM_PX, cx))
                .when(profile.profile_icon_id > 0, |d| {
                    d.child(div().absolute().top(px((BIG_EMBLEM_PX - AVATAR_PX) / 2. + 4.)).left(px((BIG_EMBLEM_PX - AVATAR_PX) / 2.)).child(profile_icon(profile.profile_icon_id, &profile.rank_text, AVATAR_PX, cx)))
                }),
        )
        .child(
            h_flex()
                .items_baseline()
                .gap(px(1.))
                .child(div().text_size(px(text_size::headline() + 2.)).font_weight(FontWeight::BOLD).child(name))
                .child(div().text_size(px(text_size::body())).text_color(tk.text_tertiary).child(tag)),
        )
        .child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .when(ranked, |d| d.child(rank_emblem(&profile.rank_text, EmblemSize::Small, 22., cx)))
                .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).text_color(color).child(rank)),
        )
        .child(
            h_flex()
                .gap(px(6.))
                .child(chip(format!("Xếp Hạng [{}]", short_region(&profile.region))))
                .child(chip(format!("Cấp {}", profile.level))),
        )
        .children(ladder)
        .when(!profile.peak_text.is_empty(), |d| {
            d.child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("Đỉnh mùa: {}", dng_label(&localize_rank(&profile.peak_text)))))
        })
}

/// "Tổng Kết": average placement, top-4 and wins of the matches of the current queue filter.
fn summary_tiles(matches: &[&PlayerMatch], cx: &App) -> Div {
    let tk = tokens(cx);
    let valid: Vec<&&PlayerMatch> = matches.iter().filter(|m| (1..=8).contains(&m.placement)).collect();
    let n = valid.len();
    let top4 = valid.iter().filter(|m| m.placement <= 4).count();
    let wins = valid.iter().filter(|m| m.placement == 1).count();
    let avg = if n == 0 { 0. } else { valid.iter().map(|m| m.placement as f64).sum::<f64>() / n as f64 };
    let pct = |count: usize| if n == 0 { "—".to_string() } else { format!("{:.0}%", count as f64 / n as f64 * 100.) };
    let tile = |value: String, color: Option<Hsla>, label: &str, games: usize| {
        v_flex()
            .flex_1()
            .items_center()
            .gap(px(1.))
            .py(px(8.))
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .child(div().text_size(px(text_size::headline() + 2.)).font_weight(FontWeight::BOLD).when_some(color, |d, c| d.text_color(c)).child(value))
            .child(div().text_size(px(text_size::micro())).font_weight(FontWeight::SEMIBOLD).child(label.to_string()))
            .child(div().text_size(px(10.)).text_color(tk.text_secondary).child(format!("{games} trận")))
    };
    h_flex()
        .gap(px(6.))
        .child(tile(if n == 0 { "—".into() } else { avg_place(avg) }, (n > 0).then(|| avg_place_color(avg)), "Hạng TB", n))
        .child(tile(pct(top4), None, "Top 4", top4))
        .child(tile(pct(wins), None, "Thắng", wins))
}

/// The whole left card. `queue_note` = "Tất Cả Chế Độ" style label of the active queue filter.
pub(crate) fn render_profile_card(profile: &PlayerProfile, matches: &[&PlayerMatch], queue_note: &str, style: &PlayerStyle, seasons: Option<Div>, cx: &App) -> Div {
    ui_card(cx)
        .w(px(LEFT_COLUMN_W))
        .flex_none()
        .gap(px(14.))
        // The card is stretched to the right column's height: spread what is left over between the
        // sections instead of leaving it as a hole at the bottom.
        .justify_between()
        .child(identity(profile, cx))
        .child(v_flex().gap(px(8.)).child(section_heading("Tổng Kết", Some(queue_note.to_string()), cx)).child(summary_tiles(matches, cx)))
        .child(
            v_flex()
                .gap(px(8.))
                .child(section_heading("Thẻ Người Chơi", Some(format!("{} trận gần nhất", style.games)), cx))
                .child(render_style_tags(style, cx)),
        )
        .children(seasons)
}
