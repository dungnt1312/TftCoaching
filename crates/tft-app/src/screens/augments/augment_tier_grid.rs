//! "Lõi" page body, MetaTFT style: toolbar (search, sort "Theo bậc xếp hạng" / "Theo nâng cấp",
//! rarity badges), then one row per tier / rarity — a tall coloured label block beside a dark
//! panel of tinted icons with one-line names — and the detail panel on the right.

use crate::comp_view_parts::{no_results, search_box};
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon};
use crate::screens::augments_screen::{AugmentRow, AugmentSort, AugmentsScreen, RARITIES};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::augment_icon_tint::rarity_badge_path;
use tft_core::meta_snapshot::MetaSnapshot;

const ICON_PX: f32 = 52.;
const TILE_W: f32 = 70.;
const LABEL_W: f32 = 86.;
/// Smaller tiles on a narrow page (AI panel open).
const ICON_PX_NARROW: f32 = 42.;
const TILE_W_NARROW: f32 = 60.;
/// Below this body width (≈ 9 tiles beside the label + the detail panel) the detail panel moves
/// above the rows and the tier labels become strips above each row (AI panel open, small window).
const NARROW_BELOW: f32 = 1060.;

/// "#rrggbb" (MetaTFT's tier colours); grey on bad input.
pub(crate) fn parse_hex(s: &str) -> Hsla {
    rgb(u32::from_str_radix(s.trim().trim_start_matches('#'), 16).unwrap_or(0x8a949e) & 0xffffff).into()
}

/// Label colour of a rarity row (MetaTFT's silver / gold / prismatic tones).
pub(crate) fn rarity_color(rarity: &str) -> Hsla {
    rgb(match rarity {
        "Silver" => 0x9fb4ce,
        "Gold" => 0xe7ba1e,
        _ => 0xc59cf5,
    })
    .into()
}

impl AugmentsScreen {
    /// Rarity-tinted icon (app-wide IconStore, built in pp_root), else the plain game icon.
    pub(crate) fn augment_icon(&self, s: &MetaSnapshot, id: &str, size: f32, cx: &App) -> AnyElement {
        game_icon(s, IconKind::Augment, id, size, cx).into_any_element()
    }

    fn tile(&self, s: &MetaSnapshot, id: &str, narrow: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let selected = self.selected.as_deref() == Some(id);
        let key = id.to_string();
        let tile = v_flex()
            .id(SharedString::from(format!("aug-{id}")))
            .w(px(if narrow { TILE_W_NARROW } else { TILE_W }))
            .items_center()
            .gap(px(3.))
            .py(px(4.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .when(selected, |d| d.bg(tk.fill_pressed))
            .hover(|d| d.bg(tk.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = Some(key.clone());
                cx.notify();
            }))
            .child(self.augment_icon(s, id, if narrow { ICON_PX_NARROW } else { ICON_PX }, cx))
            .child(div().w_full().px(px(2.)).overflow_hidden().text_ellipsis().whitespace_nowrap().text_center().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(s.augment_name(id)));
        with_card(tile, IconKind::Augment, id)
    }

    fn row(&self, s: &MetaSnapshot, row: &AugmentRow, narrow: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let tiles = h_flex().flex_1().min_w_0().flex_wrap().gap(px(2.)).p(px(6.)).rounded(px(radius::LG)).border_1().border_color(tk.border).bg(tk.surface).children(row.ids.iter().map(|id| self.tile(s, id, narrow, cx)));
        if narrow {
            // Narrow page (AI panel open): rows wrap to many lines, so a side label would become a
            // tall coloured bar — the label becomes a thin strip above the row instead.
            return v_flex()
                .flex_none()
                .gap(px(3.))
                .child(
                    h_flex()
                        .h(px(24.))
                        .px(px(10.))
                        .gap(px(8.))
                        .items_center()
                        .rounded(px(radius::MD))
                        .bg(row.color)
                        .text_color(rgb(0x1a1a1a))
                        .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child(row.label.clone()))
                        .child(div().text_size(px(text_size::micro())).opacity(0.75).child(format!("{} lõi", row.ids.len()))),
                )
                .child(tiles);
        }
        let font = if row.label.chars().count() > 2 { text_size::headline() } else { 28. };
        h_flex()
            .flex_none()
            .items_stretch()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(LABEL_W))
                    .items_center()
                    .justify_center()
                    .text_center()
                    .rounded(px(radius::LG))
                    .bg(row.color)
                    .text_color(rgb(0x1a1a1a))
                    .text_size(px(font))
                    .font_weight(FontWeight::BOLD)
                    .child(row.label.clone()),
            )
            .child(tiles)
    }
    fn sort_button(&self, label: &'static str, value: AugmentSort, cx: &mut Context<Self>) -> Stateful<Div> {
        crate::ui::ui_layout::toggle_button(SharedString::from(format!("aug-sort-{label}")), label, self.sort == value, false, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sort = value;
                this.refresh();
                cx.notify();
            }))
    }

    /// MetaTFT's rarity badge (click = only that rarity, click again = all).
    fn rarity_button(&self, level: u8, rarity: &'static str, label: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let active = self.rarity == Some(rarity);
        let badge = rarity_badge_path(level);
        div()
            .id(SharedString::from(format!("aug-rarity-{rarity}")))
            .size(px(38.))
            .p(px(1.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .border_2()
            .border_color(if active { rarity_color(rarity) } else { gpui_kit::transparent_black() })
            .when(self.rarity.is_some() && !active, |d| d.opacity(0.45))
            .hover(|d| d.bg(tk.hover))
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(format!("Chỉ lõi {label}")).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.rarity = if this.rarity == Some(rarity) { None } else { Some(rarity) };
                this.refresh();
                cx.notify();
            }))
            .child(if badge.exists() { img(badge).size_full().into_any_element() } else { div().size_full().rounded_full().bg(rarity_color(rarity)).into_any_element() })
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let sort = h_flex()
            .gap(px(6.))
            .child(self.sort_button("Theo bậc xếp hạng", AugmentSort::ByTier, cx))
            .child(self.sort_button("Theo nâng cấp", AugmentSort::ByRarity, cx));
        let rarities = RARITIES.iter().enumerate().map(|(i, (r, l))| self.rarity_button(i as u8 + 1, r, l, cx)).collect::<Vec<_>>();
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap_x(px(10.))
            .gap_y(px(6.))
            .items_center()
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Sắp xếp:"))
            .child(sort)
            .child(h_flex().gap(px(4.)).children(rarities))
            .child(div().flex_1())
            .child(search_box(&self.search, Some(260.), cx))
    }
}

impl Render for AugmentsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        if std::mem::take(&mut self.clear_search) {
            self.search.update(cx, |input, cx| input.set_value("", window, cx));
        }
        let Some(s) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        let width = self.page_width.get();
        let narrow = width > 0. && width < NARROW_BELOW;
        let measured = self.page_width.clone();
        let rows: Vec<Div> = self.rows.iter().map(|r| self.row(&s, r, narrow, cx)).collect();
        let empty = rows.is_empty();
        let raw_query = self.search.read(cx).value();
        let modal = self.render_detail_modal(&s, cx);
        // Keyboard into the modal: Esc then closes it even if the tile click dropped focus.
        if modal.is_some() && !self.modal_focus.contains_focused(window, cx) {
            window.focus(&self.modal_focus, cx);
        }
        h_flex()
            .relative()
            .size_full()
            .min_h_0()
            .items_start()
            .gap(px(14.))
            // Esc closes the open augment (focus sits in the modal while it is shown).
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" && this.selected.is_some() {
                    this.close_detail(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(10.))
                    .child(self.toolbar(cx))
                    .child(
                        // Scrollbar on the non-scrolling parent so the thumb stays put while the rows scroll.
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(
                                v_flex()
                                    .id("augments-rows")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.list_scroll)
                                    .gap(px(8.))
                                    .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                                    .children(rows)
                                    .when(empty, |d| d.child(no_results("lõi", &raw_query, cx))),
                            )
                            .vertical_scrollbar(&self.list_scroll),
                    ),
            )
            // Measures the page body; repaints when its width changes.
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let w = f32::from(bounds.size.width);
                        if (measured.get() - w).abs() > 1. {
                            measured.set(w);
                            window.refresh();
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(modal)
            .into_any_element()
    }
}
