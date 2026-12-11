//! Drawing of the "Lọc đội hình" search input (search icon + input) and its suggestion dropdown:
//! sections Đội hình / Tướng / Tộc/Hệ / Trang bị / Lõi with icons, the number of comps each
//! entity matches, a keyboard / hover highlight. State and actions: `search_suggestion.rs`.

use super::search_suggestion::SuggestionRow;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_search_suggest::{EntityKind, Section};
use tft_core::meta_snapshot::MetaSnapshot;

/// Narrowest / widest the search bar gets; it grows with the page in between.
pub(crate) const SEARCH_W: f32 = 340.;
const SEARCH_MAX_W: f32 = 640.;
const POPUP_MAX_H: f32 = 440.;
const ROW_H: f32 = 30.;

fn entity_icon(kind: EntityKind) -> IconKind {
    match kind {
        EntityKind::Unit => IconKind::Champion,
        EntityKind::Trait => IconKind::Trait,
        EntityKind::Item | EntityKind::Component => IconKind::Item,
        EntityKind::Augment => IconKind::Augment,
    }
}

impl CompsScreen {
    /// The input box with a leading search icon and, when there are suggestions, the dropdown
    /// under it, as wide as the box (it leads the first toolbar row, like MetaTFT's search bar).
    pub(crate) fn render_search_with_dropdown(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let input = h_flex()
            .w_full()
            .h(px(32.))
            .items_center()
            .pl(px(10.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .bg(tk.fill_secondary)
            .child(div().flex_none().text_color(tk.text_secondary).child(crate::ui::ui_button::button_icon("search", 14.)))
            .child(div().flex_1().min_w_0().child(Input::new(&self.search).appearance(false).h(px(30.)).px(px(8.))));
        let mut holder = div().relative().flex_1().min_w(px(SEARCH_W)).max_w(px(SEARCH_MAX_W)).child(input);
        if self.search_dd.visible() {
            holder = holder.child(deferred(self.render_search_popup(snapshot, cx)).with_priority(10));
        }
        holder.on_mouse_down_out(cx.listener(|this, _, _, cx| {
            this.close_search_dropdown(cx);
        }))
    }

    fn render_search_popup(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let mut list = v_flex()
            .id("comps-search-popup")
            .absolute()
            .top(px(36.))
            .left_0()
            .w_full()
            .max_h(px(POPUP_MAX_H))
            .overflow_y_scroll()
            .track_scroll(&self.search_dd.scroll)
            .p(px(4.))
            .gap(px(1.))
            .occlude()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .shadow_lg();
        let mut last: Option<Section> = None;
        for (i, row) in self.search_dd.rows.iter().enumerate() {
            let section = row.section();
            if last != Some(section) {
                last = Some(section);
                list = list.child(div().px(px(8.)).pt(px(6.)).pb(px(2.)).text_size(px(text_size::micro())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_tertiary).child(section.label()));
            }
            list = list.child(self.render_search_row(snapshot, i, row, cx));
        }
        list
    }

    fn render_search_row(&self, snapshot: &MetaSnapshot, index: usize, row: &SuggestionRow, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let (icon, name, note) = match row {
            SuggestionRow::Comp { carry, title, avg_place, .. } => {
                let icon = carry.as_deref().map(|u| game_icon(snapshot, IconKind::Champion, u, 22., cx));
                (icon, title.clone(), format!("Hạng TB {avg_place:.2}"))
            }
            SuggestionRow::Entity(e) => (Some(game_icon(snapshot, entity_icon(e.kind), &e.id, 22., cx)), e.name.clone(), format!("{} đội hình", e.comps)),
        };
        let highlighted = self.search_dd.highlight == index;
        h_flex()
            .id(SharedString::from(format!("comps-search-row-{index}")))
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(ROW_H))
            .px(px(8.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .text_size(px(text_size::caption()))
            .text_color(tk.text)
            .when(highlighted, |d| d.bg(tk.hover))
            .children(icon)
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
            .child(div().flex_none().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(note))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.set_search_highlight(index, cx);
                }
            }))
            // Mouse-down, not click: the box's mouse-down-out closes the popup on the same press,
            // so a click (down + up) could land after the row is gone.
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.apply_search_row(index, window, cx)
            }))
    }
}
