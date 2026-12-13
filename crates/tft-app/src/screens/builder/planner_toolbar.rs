//! Team builder toolbar: unit count, clear, copy / paste a share code (clipboard), copy the game's
//! Team Planner code ("Dán mã" reads both kinds), save under a name, and the saved boards list
//! (load / delete). One notice line shows the last outcome.

use crate::comp_view_parts::search_box;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::builder_screen::BuilderScreen;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::riot_team_planner_code::{board_from_code, code_for_units};
use tft_core::team_planner_board::{TeamBoard, decode_board, encode_board};

impl BuilderScreen {
    fn copy_code(&mut self, cx: &mut Context<Self>) {
        let code = encode_board(self.board());
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        self.notice = Some("Đã sao chép mã đội hình — gửi cho bạn để họ bấm \"Dán mã\".".into());
        cx.notify();
    }

    /// "Chép mã Team Planner": the game's own code (champions only) for its Team Planner.
    fn copy_planner_code(&mut self, cx: &mut Context<Self>) {
        let code = self.snapshot.as_ref().and_then(|s| code_for_units(s, &self.board().units()));
        self.notice = Some(match code {
            Some(code) => {
                cx.write_to_clipboard(ClipboardItem::new_string(code));
                "Đã chép mã Team Planner — dán trong Team Planner của game.".into()
            }
            None => "Chưa tạo được mã Team Planner: bàn cờ cần 1–10 tướng và mùa này phải có mã tướng.".into(),
        });
        cx.notify();
    }

    /// Replaces the whole board (pasted code, or a meta comp's "Nhập vào Xếp đội hình") and shows `notice`.
    pub fn load_team_board(&mut self, board: TeamBoard, notice: &str, cx: &mut Context<Self>) {
        self.state.current = board;
        self.selected = None;
        self.notice = Some(notice.to_string().into());
        self.board_changed(cx);
    }

    fn paste_code(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        // Our share code first, then the game's Team Planner code (champions only).
        let decoded = self.snapshot.as_ref().and_then(|s| decode_board(&text, s).or_else(|| board_from_code(s, &text)));
        match decoded {
            Some(board) => self.load_team_board(board, "Đã dán đội hình từ mã.", cx),
            None => {
                self.notice = Some("Clipboard không có mã đội hình hợp lệ.".into());
                cx.notify();
            }
        }
    }

    fn save_team(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.board().is_empty() {
            self.notice = Some("Bàn cờ đang trống.".into());
            cx.notify();
            return;
        }
        let name = self.save_name.read(cx).value().to_string();
        let board = self.board().clone();
        self.save_name.update(cx, |input, cx| input.set_value("", window, cx));
        self.notice = None;
        self.change_saved(move |st| st.save_team(&name, &board), cx);
        if self.notice.is_none() {
            self.notice = self.state.saved.first().map(|t| format!("Đã lưu \"{}\".", t.name));
        }
    }

    fn render_saved_list(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let s = self.snapshot.clone();
        let rows = self.state.saved.iter().enumerate().map(|(i, team)| {
            let (load_name, delete_name) = (team.name.clone(), team.name.clone());
            let icons = s.as_ref().map(|s| team.board.units().iter().take(10).map(|u| game_icon(s, IconKind::Champion, u, 22., cx)).collect::<Vec<_>>()).unwrap_or_default();
            h_flex()
                .id(("planner-saved", i))
                .gap(px(8.))
                .items_center()
                .px(px(8.))
                .py(px(5.))
                .rounded(px(radius::MD))
                .cursor_pointer()
                .hover(|d| d.bg(tk.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.open_saved(&load_name, cx)))
                .child(div().w(px(150.)).overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(text_size::caption())).child(team.name.clone()))
                .child(h_flex().flex_1().gap(px(2.)).children(icons))
                .child(ui_button(("planner-saved-delete", i), ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx).child(button_icon("trash", 14.)).on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.delete_saved(&delete_name, cx);
                    },
                )))
        });
        v_flex()
            .gap(px(2.))
            .p(px(6.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .children(rows)
            .when(self.state.saved.is_empty(), |d| d.child(div().p(px(6.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Chưa lưu đội hình nào.")))
    }

    pub(crate) fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let count = self.board().unit_count();
        let button = |id: &'static str, icon: &'static str, label: &'static str, cx: &mut Context<Self>| {
            ui_button(id, ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx).child(h_flex().gap(px(5.)).items_center().child(button_icon(icon, 14.)).child(label))
        };
        // Left: the board (count, clear) · right: share and save.
        let bar = h_flex()
            .gap(px(6.))
            .items_center()
            .flex_wrap()
            .child(
                div()
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(radius::MD))
                    .bg(tk.fill_secondary)
                    .text_size(px(text_size::caption()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{count} tướng trên bàn")),
            )
            .child(button("planner-clear", "trash", "Xóa bàn", cx).on_click(cx.listener(|this, _, _, cx| {
                this.state.current.clear();
                this.selected = None;
                this.board_changed(cx);
            })))
            .child(div().flex_1())
            .child(button("planner-copy", "copy", "Sao chép mã", cx).on_click(cx.listener(|this, _, _, cx| this.copy_code(cx))))
            .child(
                button("planner-copy-riot", "share", "Chép mã Team Planner", cx)
                    .tooltip(|window, cx| Tooltip::new(crate::riot_planner_code_copy::COPY_TIP).build(window, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_planner_code(cx))),
            )
            .child(
                button("planner-paste", "download", "Dán mã", cx)
                    .tooltip(|window, cx| Tooltip::new("Dán mã đội hình của app hoặc mã Team Planner của game").build(window, cx))
                    .on_click(cx.listener(|this, _, _, cx| this.paste_code(cx))),
            )
            .child(div().ml(px(10.)).child(search_box(&self.save_name, Some(170.), cx)))
            .child(
                ui_button("planner-save", ButtonVariant::Primary, ButtonSize::Sm, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("check", 14.)).child("Lưu")
                    .on_click(cx.listener(|this, _, window, cx| this.save_team(window, cx))),
            )
            .child(button("planner-saved", "folder", "Đội đã lưu", cx).when(self.saved_open, |d| d.bg(tk.fill_pressed)).on_click(cx.listener(|this, _, _, cx| {
                this.saved_open = !this.saved_open;
                cx.notify();
            })));
        v_flex()
            .flex_none()
            .gap(px(6.))
            .child(bar)
            .when_some(self.notice.clone(), |d, notice| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(notice)))
            .when(self.saved_open, |d| d.child(self.render_saved_list(cx)))
    }
}
