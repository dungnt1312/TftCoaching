//! MetaTFT-style rank / time-window filter for the stats pages. Rarely changed mid-game, so it
//! sits collapsed as one summary chip ("Bạch Kim+ · 3 ngày ▾"); clicking it shows the choices.
//! Picking a value calls `on_change` (the root refetches, debounced) and collapses the bar.

use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_stats_filter::{Queue, RANK_FLOOR_PRESETS, RankSet, StatsFilter};

/// The compact bar keeps the classic windows (the comps page offers every day 1-7).
const QUICK_DAYS: [u8; 3] = [1, 3, 7];

fn chip(id: SharedString, label: String, active: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    div()
        .id(id)
        .px(px(10.))
        .h(px(24.))
        .flex()
        .items_center()
        .rounded(px(radius::MD))
        .cursor_pointer()
        .text_size(px(text_size::caption()))
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .border_1()
        .border_color(if active { tk.accent_text } else { tk.border })
        .text_color(if active { tk.accent_text } else { tk.text_secondary })
        .hover(|s| s.text_color(tk.text))
        .child(label)
}

pub fn render_filter_bar(
    current: StatsFilter,
    busy: bool,
    expanded: bool,
    on_change: impl Fn(StatsFilter, &mut Window, &mut App) + Clone + 'static,
    on_toggle: impl Fn(&mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> impl IntoElement {
    let tk = tokens(cx);
    let mode = if current.queue == Queue::Ranked { String::new() } else { format!("{} · ", current.queue.label()) };
    let summary = format!("Dữ liệu: {mode}{} · {} ngày", current.rank.label(), current.days);
    let toggle = {
        let on_toggle = on_toggle.clone();
        chip("filter-summary".into(), summary, expanded, cx).gap(px(5.)).child(crate::ui::ui_button::button_icon(if expanded { "chevron-up" } else { "chevron-down" }, 12.)).on_click(move |_, window, cx| on_toggle(window, cx))
    };
    let mut bar = h_flex().flex_wrap().flex_none().gap(px(6.)).items_center().child(toggle);
    if expanded {
        let pick = move |filter: StatsFilter, window: &mut Window, cx: &mut App| {
            if !busy {
                on_change(filter, window, cx);
            }
            on_toggle(window, cx);
        };
        let ranks = RANK_FLOOR_PRESETS.into_iter().map(RankSet::from_floor).map({
            let pick = pick.clone();
            let current = current.clone();
            move |rank| {
                let pick = pick.clone();
                let current = current.clone();
                chip(format!("rank-{}", rank.param()).into(), rank.label().into(), current.rank == rank, cx)
                    .on_click(move |_, window, cx| pick(StatsFilter { rank, ..current.clone() }, window, cx))
            }
        });
        let days = QUICK_DAYS.into_iter().map(move |days| {
            let pick = pick.clone();
            let current = current.clone();
            chip(format!("days-{days}").into(), format!("{days} ngày"), current.days == days, cx)
                .on_click(move |_, window, cx| pick(StatsFilter { days, ..current.clone() }, window, cx))
        });
        bar = bar.child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(tk.border)).children(ranks).child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(tk.border)).children(days);
    }
    bar
}
