//! "Thống Kê" tab pieces of the "Lịch sử đấu" page (stat tiles of the filtered window, placement
//! spread bars) and the ranks of earlier sets. Pure render functions over `PlayerProfile` /
//! `PlayerInsights`.

use super::player_rank_format::{avg_place_color, localize_rank, medal_color, rank_tier_color, signed_lp};
use super::player_profile_card::{dng_label, section_heading};
use super::player_rank_emblem_view::rank_emblem;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::avg_place;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::player_profile::{PlayerProfile, SeasonRank};
use tft_core::player_profile_insights::PlayerInsights;
use tft_core::rank_emblem_cache::EmblemSize;

const CHART_H: f32 = 170.;

/// Bordered card with a small caption title.
pub(crate) fn panel(title: impl Into<SharedString>, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(radius::LG))
        .border_1()
        .border_color(tk.border)
        .bg(tk.surface)
        .child(crate::ui::ui_layout::section_title(title, None, cx))
}

/// 853451 → "853.451" (Vietnamese thousands separator).
pub(crate) fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Small square with a placement number, coloured like MetaTFT's history strip.
pub(crate) fn placement_square(placement: u8, size: f32, cx: &App) -> Div {
    crate::ui::ui_badges::ui_mark(placement.to_string(), medal_color(placement), size, size, text_size::micro(), cx)
}

/// Stat tiles of the filtered window: avg place, top 4, wins, games, LP ±, avg level.
pub(crate) fn render_stat_tiles(ins: &PlayerInsights, cx: &App) -> Div {
    let tk = tokens(cx);
    let tile = |label: &str, value: String, color: Option<Hsla>| {
        v_flex()
            .flex_1()
            .min_w(px(110.))
            .gap(px(2.))
            .p(px(12.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
            .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).when_some(color, |d, c| d.text_color(c)).child(value))
    };
    let lp = ins.lp_change.map(|d| (format!("{} LP", signed_lp(d)), if d >= 0 { tk.success } else { tk.danger }));
    h_flex()
        .flex_wrap()
        .gap(px(10.))
        .child(tile("Hạng trung bình", avg_place(ins.avg_place), (ins.games > 0).then(|| avg_place_color(ins.avg_place))))
        .child(tile("Top 4", format!("{:.0}%", ins.top4_rate), None))
        .child(tile("Top 1", format!("{:.0}%", ins.win_rate), None))
        .child(tile("Số trận", ins.games.to_string(), None))
        .child(match lp {
            Some((text, color)) => tile("LP thay đổi", text, Some(color)),
            None => tile("LP thay đổi", "—".into(), None),
        })
        .child(tile("Cấp trung bình", if ins.avg_level > 0. { format!("{:.1}", ins.avg_level) } else { "—".into() }, None))
}

/// Bars for 1st..8th with counts above and share below, `height` px tall (no card around it).
pub(crate) fn placement_bars(placements: [u32; 8], height: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    let total: u32 = placements.iter().sum();
    let max = placements.iter().copied().max().unwrap_or(0).max(1);
    // Label (17) + share (13) + gaps sit under the bar area; the count (14 + gap) rides on top of
    // its own bar inside it, so a number reads with the bar it belongs to.
    let bar_area = (height - 48.).max(38.);
    let bar_max = bar_area - 18.;
    let columns = placements.iter().enumerate().map(|(i, &count)| {
        let place = i as u8 + 1;
        let share = if total == 0 { 0. } else { count as f64 / total as f64 * 100. };
        v_flex()
            .flex_1()
            .items_center()
            .gap(px(3.))
            .child(
                div()
                    .h(px(bar_area))
                    .w_full()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .items_center()
                    .gap(px(3.))
                    .child(div().text_size(px(text_size::micro())).text_color(if count == 0 { tk.text_tertiary } else { tk.text_secondary }).child(count.to_string()))
                    .child(div().w(px(22.)).h(px((count as f32 / max as f32 * bar_max).max(2.))).rounded_t(px(4.)).bg(medal_color(place))),
            )
            .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(format!("#{place}")))
            .child(div().text_size(px(10.)).text_color(tk.text_tertiary).child(format!("{share:.0}%")))
    });
    h_flex().h(px(height)).items_end().gap(px(4.)).children(columns)
}

/// "Phân bố hạng" card of the stats tab.
pub(crate) fn render_placement_chart(title: impl Into<SharedString>, placements: [u32; 8], cx: &App) -> Div {
    panel(title, cx).flex_1().min_w(px(300.)).child(placement_bars(placements, CHART_H, cx))
}

/// Seasons listed before "Xem thêm" in the profile card (MetaTFT shows three).
pub(crate) const SEASONS_SHOWN: usize = 3;

/// How `render_season_ranks` lays its entries out.
#[derive(Clone, Copy)]
pub(crate) struct SeasonLayout {
    /// Entries listed before "Xem thêm".
    pub shown: usize,
    /// `Some(width)` = tiles of that width side by side (wrapping); `None` = stacked rows.
    pub tile_w: Option<f32>,
}

/// "Lịch Sử ĐNG" (MetaTFT's "LP History"): the current set (highlighted, current rank + games) then
/// earlier sets — set chip, small emblem, rank over games; the peak is the tooltip. Only
/// `layout.shown` entries until `show_all`; `on_toggle` flips it.
pub(crate) fn render_season_ranks(
    profile: &PlayerProfile,
    current_set: &str,
    show_all: bool,
    layout: SeasonLayout,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Option<Div> {
    let tk = tokens(cx);
    let current = (!profile.rank_text.is_empty()).then(|| SeasonRank { set_label: current_set.to_string(), rating_text: profile.rank_text.clone(), peak_text: profile.peak_text.clone(), games: profile.ranked_games });
    let all: Vec<(bool, &SeasonRank)> = current.iter().map(|s| (true, s)).chain(profile.past_seasons.iter().map(|s| (false, s))).collect();
    if all.is_empty() {
        return None;
    }
    let hidden = all.len().saturating_sub(layout.shown);
    let rows = all.iter().take(if show_all { all.len() } else { layout.shown }).map(|&(is_current, s)| {
        let peak: Option<SharedString> = (!s.peak_text.is_empty()).then(|| format!("Đỉnh mùa {}: {}", s.set_label, dng_label(&localize_rank(&s.peak_text))).into());
        h_flex()
            .id(SharedString::from(format!("past-season-{}-{is_current}", s.set_label)))
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .py(px(4.))
            .rounded(px(radius::MD))
            .when_some(layout.tile_w, |d, w| d.flex_none().w(px(w)).when(!is_current, |d| d.border_1().border_color(tk.border)))
            .when(is_current, |d| d.bg(tk.fill_secondary).border_1().border_color(rank_tier_color(&s.rating_text).opacity(0.6)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(52.))
                    .justify_center()
                    .py(px(1.))
                    .rounded(px(radius::MD))
                    .bg(if is_current { tk.surface } else { tk.fill_secondary })
                    .text_size(px(text_size::micro()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Mùa {}", s.set_label)),
            )
            .child(rank_emblem(&s.rating_text, EmblemSize::Small, 20., cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(rank_tier_color(&s.rating_text)).child(dng_label(&localize_rank(&s.rating_text))))
                    .child(div().truncate().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("{} trận", s.games))),
            )
            .when_some(peak, |d, text| d.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)))
    });
    let toggle = (hidden > 0).then(|| {
        h_flex()
            .id("past-season-toggle")
            .justify_center()
            .gap(px(4.))
            .py(px(2.))
            .cursor_pointer()
            .text_size(px(text_size::caption()))
            .text_color(tk.text_secondary)
            .hover(|s| s.text_color(tk.text))
            .child(if show_all { "Thu gọn".to_string() } else { format!("Xem thêm {hidden} mùa") })
            .child(crate::ui::ui_button::button_icon(if show_all { "chevron-up" } else { "chevron-down" }, 12.))
            .on_click(on_toggle)
    });
    let list = if layout.tile_w.is_some() { h_flex().flex_wrap().gap(px(8.)) } else { v_flex().gap(px(4.)) };
    Some(v_flex().gap(px(8.)).child(section_heading("Lịch Sử ĐNG", Some("Xếp hạng".to_string()), cx)).child(list.children(rows)).children(toggle))
}
#[cfg(test)]
mod tests {
    #[test]
    fn thousands_separator() {
        assert_eq!(super::thousands(853_451), "853.451");
        assert_eq!(super::thousands(1), "1");
        assert_eq!(super::thousands(1000), "1.000");
    }
}
