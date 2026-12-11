//! "Trong trận" tab: the local player's board as the Overwolf bridge reports it, and the top 3
//! meta comps for it (what's already there, what's missing, which carry items are owned /
//! craftable). A sample board can be loaded to try it outside a match.

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::game_icons::IconKind;
use crate::comp_view_parts::{card, chip_row, hover_card, item_chip, stats_line, unit_chip};
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_badges::{Tone, ui_status};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use std::time::Instant;
use tft_core::comp_suggester::{Suggestion, suggest};
use tft_core::gep_player_state::{GepStateAccumulator, PlayerState};
use tft_core::meta_snapshot::MetaSnapshot;

const TOP_N: usize = 3;
/// No bridge message for this long → shown as "waiting".
const LIVE_TIMEOUT_SECS: u64 = 90;

pub struct LiveScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    /// Real match state from the bridge (keeps the player's name across matches).
    gep: GepStateAccumulator,
    /// Sample board while "Thử với bàn cờ mẫu" is shown; never mixed into `gep`.
    demo: Option<GepStateAccumulator>,
    state: PlayerState,
    suggestions: Vec<Suggestion>,
    last_message: Option<Instant>,
    _status_tick: Task<()>,
}

impl LiveScreen {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // Re-render periodically so "receiving data" turns into "waiting" when the bridge stops.
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(15)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            snapshot: None,
            gep: GepStateAccumulator::default(),
            demo: None,
            state: PlayerState::default(),
            suggestions: Vec::new(),
            last_message: None,
            _status_tick: tick,
        }
    }

    pub fn snapshot(&self) -> Option<&Rc<MetaSnapshot>> {
        self.snapshot.as_ref()
    }

    pub fn suggestions(&self) -> &[Suggestion] {
        &self.suggestions
    }

    pub fn player_state(&self) -> &PlayerState {
        &self.state
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.snapshot = Some(snapshot);
        self.recompute(cx);
    }

    /// One message forwarded by the Overwolf bridge.
    pub fn apply_gep(&mut self, message: &serde_json::Value, cx: &mut Context<Self>) {
        self.last_message = Some(Instant::now());
        // Real data arrived: leave the demo board behind.
        let left_demo = self.demo.take().is_some();
        if self.gep.apply(message) || left_demo {
            self.recompute(cx);
        }
        cx.notify();
    }

    fn load_demo(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let mut demo = GepStateAccumulator::default();
        for message in crate::gep_demo_messages::demo_messages(&snapshot) {
            demo.apply(&message);
        }
        self.demo = Some(demo);
        self.recompute(cx);
    }

    fn recompute(&mut self, cx: &mut Context<Self>) {
        self.state = self.demo.as_ref().unwrap_or(&self.gep).state();
        self.suggestions = self.snapshot.as_ref().map(|s| suggest(s, &self.state, TOP_N)).unwrap_or_default();
        cx.notify();
    }

    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let live = self.last_message.is_some_and(|t| t.elapsed().as_secs() < LIVE_TIMEOUT_SECS);
        let (text, tone) = if self.demo.is_some() {
            ("Đang xem bàn cờ mẫu".to_string(), Tone::Info)
        } else if live {
            let mut s = "Đang nhận dữ liệu từ Overwolf".to_string();
            if let Some(stage) = &self.state.stage {
                s.push_str(&format!(" · vòng {stage}"));
            }
            if let Some(level) = self.state.level {
                s.push_str(&format!(" · cấp {level}"));
            }
            (s, Tone::Success)
        } else {
            ("Chưa có dữ liệu trận — mở TFT với Overwolf bridge đang chạy".to_string(), Tone::Neutral)
        };
        h_flex()
            .gap(px(12.))
            .items_center()
            .child(ui_status(text, tone, cx))
            .child(
                ui_button("live-demo", ButtonVariant::Secondary, ButtonSize::Sm, false, self.snapshot.is_none(), cx)
                    .ml_auto()
                    .child(crate::ui::ui_button::button_icon("play", 13.)).child("Thử với bàn cờ mẫu")
                    .on_click(cx.listener(|this, _, _, cx| this.load_demo(cx))),
            )
    }

    fn render_board(&self, snapshot: &MetaSnapshot, cx: &App) -> impl IntoElement {
        let tk = tokens(cx);
        v_flex()
            .gap(px(6.))
            .child(crate::ui::ui_layout::section_title("Bàn cờ + hàng chờ của bạn", None, cx))
            .child(chip_row().children(self.state.units.iter().enumerate().map(|(i, u)| hover_card(format!("live-unit-{i}"), IconKind::Champion, &u.name, unit_chip(snapshot, &u.name, Some(u.star), false, cx)))))
            .when(!self.state.bench_items.is_empty(), |d| {
                d.child(crate::ui::ui_layout::section_title("Trang bị đang giữ", None, cx))
                    .child(chip_row().children(self.state.bench_items.iter().enumerate().map(|(n, i)| hover_card(format!("live-bench-{n}"), IconKind::Item, i, item_chip(snapshot, i, None, cx)))))
            })
            .when(self.state.is_empty(), |d| d.child(div().text_color(tk.text_secondary).child("Chưa có tướng nào — đang xếp theo độ mạnh meta.")))
    }

    fn render_suggestion(&self, snapshot: &MetaSnapshot, rank: usize, s: &Suggestion, cx: &App) -> impl IntoElement {
        let tk = tokens(cx);
        let comp = &snapshot.comps[s.comp_index];
        card(SharedString::from(format!("suggest-{rank}")), rank == 1, cx)
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child(format!("{rank}. {}", comp.title)))
                    .child(div().text_color(tk.accent_text).text_size(px(text_size::caption())).child(format!("khớp {}/{}", s.matched_units.len(), comp.units.len())))
                    .when_some(comp.levelling.clone(), |d, l| d.child(div().ml_auto().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(l))),
            )
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(stats_line(&comp.stats)))
            .child(
                chip_row()
                    .children(s.matched_units.iter().enumerate().map(|(i, u)| hover_card(format!("sg-hit-{i}"), IconKind::Champion, u, unit_chip(snapshot, u, None, false, cx))))
                    .children(s.missing_units.iter().enumerate().map(|(i, u)| hover_card(format!("sg-miss-{i}"), IconKind::Champion, u, unit_chip(snapshot, u, None, true, cx)))),
            )
            .children(s.carry_items.iter().take(2).enumerate().map(|(pi, plan)| {
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .flex_wrap()
                    .child(hover_card(format!("sg-plan-{pi}"), IconKind::Champion, &plan.unit, unit_chip(snapshot, &plan.unit, None, false, cx)))
                    .child(div().flex_none().text_color(tk.text_secondary).child(crate::ui::ui_button::button_icon("arrow-left", 14.)))
                    .children(plan.items.iter().enumerate().map(|(j, (item, own))| hover_card(format!("sg-plan-{pi}-item-{j}"), IconKind::Item, item, item_chip(snapshot, item, Some(*own), cx))))
            }))
    }
}

impl Render for LiveScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let body = match self.snapshot.clone() {
            None => div().text_color(tk.text_secondary).child("Đang tải dữ liệu đội hình...").into_any_element(),
            Some(snapshot) => v_flex()
                .gap(px(14.))
                .child(self.render_board(&snapshot, cx))
                .child(crate::ui::ui_layout::section_title("Gợi ý đội hình", None, cx))
                .children(self.suggestions.iter().enumerate().map(|(i, s)| self.render_suggestion(&snapshot, i + 1, s, cx)))
                .into_any_element(),
        };
        v_flex()
            .id("live-screen")
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
            .gap(px(16.))
            .child(self.render_status(cx))
            .child(body)
    }
}
