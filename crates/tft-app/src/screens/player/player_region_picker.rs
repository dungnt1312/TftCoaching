//! Region picker left of the Riot ID box (MetaTFT's "VN ▾"): a compact trigger with the short
//! server name and a popup list of every server. Replaces the old row of 13 region toggles.

use super::super::{PlayerScreen, REGIONS};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::button_icon;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Height shared by the picker, the Riot ID box and the search button.
pub(crate) const SEARCH_ROW_H: f32 = 34.;

/// Short server name as MetaTFT shows it: the platform without its digit ("VN2" → "VN",
/// "EUW1" → "EUW").
pub(crate) fn region_short(region: &str) -> &str {
    region.trim_end_matches(|c: char| c.is_ascii_digit())
}

impl PlayerScreen {
    pub(crate) fn render_region_picker(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let open = self.history.region_menu_open;
        let trigger = h_flex()
            .id("player-region-trigger")
            .h(px(SEARCH_ROW_H))
            .px(px(10.))
            .gap(px(6.))
            .items_center()
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .border_1()
            .border_color(if open { tk.accent_text } else { tk.border })
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .text_size(px(text_size::body()))
            .font_weight(FontWeight::SEMIBOLD)
            .child(region_short(self.region).to_string())
            .child(div().text_color(tk.text_secondary).child(button_icon(if open { "chevron-up" } else { "chevron-down" }, 12.)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.history.region_menu_open = !this.history.region_menu_open;
                this.history.open = false;
                cx.notify();
            }));
        let mut holder = div().relative().flex_none().child(trigger);
        if open {
            let rows = REGIONS.iter().map(|&region| {
                let selected = region == self.region;
                h_flex()
                    .id(SharedString::from(format!("player-region-{region}")))
                    .justify_between()
                    .gap(px(12.))
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(radius::MD / 2.))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(tk.fill_secondary).text_color(tk.accent_text))
                    .hover(|s| s.bg(tk.hover))
                    .text_size(px(text_size::caption()))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(region_short(region).to_string()))
                    .child(div().text_color(tk.text_tertiary).child(region))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.region = region;
                        this.history.region_menu_open = false;
                        cx.notify();
                    }))
            });
            let popup = v_flex()
                .id("player-region-popup")
                .absolute()
                .top(px(SEARCH_ROW_H + 4.))
                .left_0()
                .min_w(px(130.))
                .p(px(4.))
                .occlude()
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.border_strong)
                .bg(tk.surface_raised)
                .shadow_lg()
                .children(rows);
            holder = holder.child(deferred(popup).with_priority(10));
        }
        holder.on_mouse_down_out(cx.listener(|this, _, _, cx| {
            if this.history.region_menu_open {
                this.history.region_menu_open = false;
                cx.notify();
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::region_short;

    #[test]
    fn short_names_drop_the_platform_digit() {
        assert_eq!(region_short("VN2"), "VN");
        assert_eq!(region_short("EUW1"), "EUW");
        assert_eq!(region_short("KR"), "KR");
    }
}
