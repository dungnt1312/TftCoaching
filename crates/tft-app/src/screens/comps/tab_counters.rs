//! "Khắc chế": the comps that beat this one and the comps it beats (other comps of the snapshot;
//! click one to open it in the list).

use super::detail_widgets::{muted, section};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::pct;
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::comp_details::{CompDetails, Counter};
use tft_core::meta_snapshot::MetaSnapshot;

const COUNTERS_SHOWN: usize = 6;

impl CompDetailView {
    pub(crate) fn render_counters_tab(&self, snapshot: &MetaSnapshot, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        // Only match-ups against comps this snapshot knows (we need their title).
        let known = |c: &&Counter| snapshot.comps.iter().any(|x| x.id == c.against);
        let worst: Vec<&Counter> = d.counters.iter().filter(known).filter(|c| c.place_change > 0.).take(COUNTERS_SHOWN).collect();
        let best: Vec<&Counter> = d.counters.iter().rev().filter(known).filter(|c| c.place_change < 0.).take(COUNTERS_SHOWN).collect();
        let mut root = v_flex().flex_none().gap(px(16.));
        if !worst.is_empty() {
            root = root.child(self.counter_section("Đội hình khắc chế bạn (hạng TB tệ đi khi gặp)", &worst, snapshot, "worst", cx));
        }
        if !best.is_empty() {
            root = root.child(self.counter_section("Đội hình bạn khắc chế (hạng TB tốt lên khi gặp)", &best, snapshot, "best", cx));
        }
        if worst.is_empty() && best.is_empty() {
            root = root.child(muted("Chưa có dữ liệu khắc chế cho đội hình này.", cx));
        }
        root
    }

    fn counter_section(&self, title: &str, counters: &[&Counter], snapshot: &MetaSnapshot, scope: &str, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        section(title, cx).children(counters.iter().filter_map(|c| {
            let comp = snapshot.comps.iter().find(|x| x.id == c.against)?;
            let id = comp.id.clone();
            Some(
                h_flex()
                    .id(SharedString::from(format!("counter-{scope}-{}", comp.id)))
                    .flex_none()
                    .gap(px(10.))
                    .items_center()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(radius::MD))
                    .cursor_pointer()
                    .hover(|s| s.bg(tk.hover))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(super::comp_detail_view::CompDetailEvent::OpenComp(id.clone()))))
                    .child(tier_badge(comp.tier, 22., cx))
                    .child(div().flex_1().min_w_0().child(comp.title.clone()))
                    .child(div().text_size(px(text_size::caption())).text_color(if c.place_change > 0. { tk.danger } else { tk.success }).child(format!("{:+.2} hạng", c.place_change)))
                    .child(muted(format!("giống {}", pct(c.similarity)), cx)),
            )
        }))
    }
}
