//! "Bộ lọc đã lưu" panel under the filter search box: save the current conditions under a name, load or
//! delete a saved set, and the last filter sets that loaded ("Gần đây"). Kept on disk by
//! `explorer_bookmarks_store`.

use super::super::ExplorerScreen;
use super::explorer_condition_labels::query_summary;
use crate::comp_view_parts::search_box;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, IconButtonVariant, button_icon, ui_button, ui_icon_button};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_query::ExplorerQuery;

impl ExplorerScreen {
    pub(crate) fn toggle_bookmarks(&mut self, cx: &mut Context<Self>) {
        self.bookmarks_open = !self.bookmarks_open;
        self.bookmark_notice = None;
        self.filter_search.open = false;
        cx.notify();
    }

    /// Saves the current conditions under the typed name (blank = the conditions themselves).
    pub(crate) fn save_bookmark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.bookmark_name.read(cx).value().trim().to_string();
        let name = match (&self.snapshot, typed.is_empty()) {
            (Some(snapshot), true) => query_summary(snapshot, &self.query),
            _ => typed,
        };
        match self.bookmarks.add(&name, &self.query).and_then(|()| self.bookmarks.save()) {
            Ok(()) => {
                self.bookmark_name.update(cx, |input, cx| input.set_value("", window, cx));
                self.bookmark_notice = self.bookmarks.bookmarks.first().map(|b| format!("Đã lưu \"{}\".", b.name).into());
            }
            Err(err) => self.bookmark_notice = Some(format!("{err:#}").into()),
        }
        cx.notify();
    }

    fn delete_bookmark(&mut self, name: &str, cx: &mut Context<Self>) {
        self.bookmarks.remove(name);
        self.bookmark_notice = Some(match self.bookmarks.save() {
            Ok(()) => format!("Đã xoá \"{name}\".").into(),
            Err(err) => format!("{err:#}").into(),
        });
        cx.notify();
    }

    /// One clickable line: what it is, its conditions, and an optional delete button.
    fn filter_set_row(&self, id: String, name: Option<String>, query: &ExplorerQuery, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let summary = query_summary(snapshot, query);
        let tip: SharedString = summary.clone().into();
        let query = query.clone();
        h_flex()
            .id(SharedString::from(format!("{id}-row")))
            .gap(px(8.))
            .items_center()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .text_size(px(text_size::caption()))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.load_query(query.clone(), cx)))
            .children(name.clone().map(|n| div().flex_none().w(px(170.)).truncate().font_weight(FontWeight::MEDIUM).child(n)))
            .child(div().flex_1().min_w_0().truncate().text_color(tk.text_secondary).child(summary))
            .when_some(name, |d, name| {
                d.child(ui_icon_button(SharedString::from(format!("{id}-delete")), "trash", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.delete_bookmark(&name, cx);
                    },
                )))
            })
    }

    pub(crate) fn render_bookmarks_panel(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Option<Div> {
        if !self.bookmarks_open {
            return None;
        }
        let tk = tokens(cx);
        let muted = |text: SharedString| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(text);
        let heading = |text: &'static str| div().px(px(8.)).text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(text);
        let saved: Vec<_> = self
            .bookmarks
            .bookmarks
            .iter()
            .enumerate()
            .map(|(i, b)| self.filter_set_row(format!("ex-bookmark-{i}"), Some(b.name.clone()), &b.query, snapshot, cx))
            .collect();
        let recent: Vec<_> = self.bookmarks.recent.iter().enumerate().map(|(i, q)| self.filter_set_row(format!("ex-recent-{i}"), None, q, snapshot, cx)).collect();
        let (no_saved, no_recent) = (saved.is_empty(), recent.is_empty());
        let save = ui_button("ex-bookmark-save", ButtonVariant::Primary, ButtonSize::Sm, false, self.query.is_empty(), cx)
            .child(button_icon("check", 13.))
            .child("Lưu bộ lọc hiện tại")
            .when(!self.query.is_empty(), |b| b.on_click(cx.listener(|this, _, window, cx| this.save_bookmark(window, cx))));
        Some(
            v_flex()
                .flex_none()
                // Its list scrolls inside the scrolling page: keep the wheel to the panel.
                .occlude()
                .gap(px(8.))
                .p(px(10.))
                .rounded(px(radius::LG))
                .border_1()
                .border_color(tk.border)
                .bg(tk.surface_subtle)
                .child(h_flex().items_center().flex_wrap().gap(px(8.)).child(search_box(&self.bookmark_name, Some(220.), cx)).child(save).children(self.bookmark_notice.clone().map(muted)))
                .child(
                    v_flex()
                        .id("ex-bookmark-list")
                        .max_h(px(280.))
                        .overflow_y_scrollbar()
                        .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                        .gap(px(2.))
                        .child(heading("Đã lưu"))
                        .children(saved)
                        .when(no_saved, |d| d.child(muted("Chưa lưu bộ lọc nào.".into()).px(px(8.))))
                        .child(heading("Gần đây").mt(px(8.)))
                        .children(recent)
                        .when(no_recent, |d| d.child(muted("Chưa có bộ lọc gần đây.".into()).px(px(8.)))),
                ),
        )
    }
}
