//! In-game overlay: a small always-on-top, frameless, non-focusing window (GPUI `PopUp` =
//! WS_EX_TOPMOST | WS_EX_TOOLWINDOW) in the top-right corner that mirrors the live page's top 3
//! suggestions with champion / item icons. Shown over TFT in borderless/windowed mode (an
//! exclusive-fullscreen game draws over every window). Toggle: header button or Alt+Q.

use crate::app_root::AppRoot;
use crate::comp_view_parts::cost_color;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::live_screen::LiveScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::item_allocation::ItemOwnership;

const OVERLAY_W: f32 = 340.;
const OVERLAY_H: f32 = 470.;

// Parked with the live page until Overwolf GEP access exists (no button/hotkey opens it now).
#[allow(dead_code)]
impl AppRoot {
    pub(crate) fn overlay_open(&self) -> bool {
        self.overlay.is_some()
    }

    pub(crate) fn toggle_overlay(&mut self, cx: &mut Context<Self>) {
        if self.overlay_opening {
            return;
        }
        if let Some(handle) = self.overlay.take() {
            // Closed if it still exists; if the user already closed it, fall through and reopen.
            if handle.update(cx, |_, window, _| window.remove_window()).is_ok() {
                cx.notify();
                return;
            }
        }
        let live = self.screens.live.clone();
        let display = cx.primary_display().map(|d| d.bounds());
        let origin = display.map(|b| point(b.origin.x + b.size.width - px(OVERLAY_W + 24.), b.origin.y + px(80.))).unwrap_or(point(px(40.), px(80.)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, size(px(OVERLAY_W), px(OVERLAY_H))))),
            kind: WindowKind::PopUp,
            titlebar: None,
            focus: false,
            is_movable: true,
            ..Default::default()
        };
        self.overlay_opening = true;
        let opening = cx.open_window(options, |_, cx| cx.new(|cx| OverlayView::new(live, cx)));
        cx.spawn(async move |this, cx| {
            let result = opening.await;
            this.update(cx, |root, cx| {
                root.overlay_opening = false;
                match result {
                    Ok(handle) => root.overlay = Some(handle.into()),
                    Err(err) => eprintln!("Không mở được cửa sổ nổi: {err:#}"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

pub struct OverlayView {
    live: Entity<LiveScreen>,
    _observe: Subscription,
}

impl OverlayView {
    fn new(live: Entity<LiveScreen>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&live, |_, _, cx| cx.notify());
        Self { live, _observe: observe }
    }
}

impl Render for OverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let live = self.live.read(cx);
        let snapshot = live.snapshot().cloned();
        let suggestions = live.suggestions().to_vec();
        let stage = live.player_state().stage.clone();
        let header = h_flex()
            .h(px(30.))
            .px(px(10.))
            .items_center()
            .window_control_area(WindowControlArea::Drag)
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .child(format!("Gợi ý đội hình{}", stage.map(|s| format!(" · vòng {s}")).unwrap_or_default()))
            .child(div().ml_auto().text_color(tk.text_secondary).text_size(px(text_size::micro())).child("Alt+Q ẩn"));
        let body = v_flex().gap(px(8.)).p(px(8.)).when_some(snapshot, |d, snapshot| {
            d.children(suggestions.iter().enumerate().map(|(i, s)| {
                let comp = &snapshot.comps[s.comp_index];
                v_flex()
                    .gap(px(5.))
                    .p(px(8.))
                    .rounded(px(radius::MD))
                    .bg(tk.fill_secondary)
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(div().font_weight(FontWeight::BOLD).child(format!("{}. {}", i + 1, comp.title)))
                            .child(div().ml_auto().text_size(px(text_size::micro())).text_color(tk.accent_text).child(format!(
                                "{}/{} · top4 {:.0}%",
                                s.matched_units.len(),
                                comp.units.len(),
                                comp.stats.top4 * 100.
                            ))),
                    )
                    .child(
                        h_flex().flex_wrap().gap(px(3.)).children(comp.units.iter().map(|u| {
                            let owned = s.matched_units.contains(u);
                            game_icon(&snapshot, IconKind::Champion, u, 26., cx).when(!owned, |d| d.opacity(0.35))
                        })),
                    )
                    .children(s.carry_items.iter().take(2).map(|plan| {
                        h_flex()
                            .gap(px(3.))
                            .items_center()
                            .child(game_icon(&snapshot, IconKind::Champion, &plan.unit, 22., cx).border_color(cost_color(snapshot.unit_cost(&plan.unit))))
                            .child(div().flex_none().text_color(tk.text_secondary).child(crate::ui::ui_button::button_icon("arrow-left", 13.)))
                            .children(plan.items.iter().map(|(item, own)| {
                                game_icon(&snapshot, IconKind::Item, item, 22., cx).border_1().border_color(match own {
                                    ItemOwnership::Owned => tk.success,
                                    ItemOwnership::Craftable => tk.accent_text,
                                    ItemOwnership::Missing => transparent_black(),
                                })
                            }))
                    }))
            }))
        });
        v_flex()
            .size_full()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .text_color(tk.text)
            .text_size(px(text_size::caption()))
            .overflow_hidden()
            .child(header)
            .child(body)
    }
}
