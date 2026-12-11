//! Comp row icons that hand the comp's final board to the team builder, like MetaTFT's row icons:
//! "Chép mã đội hình" (share code to the clipboard, pasted with "Dán mã" in Xếp đội hình; a check
//! mark for `FEEDBACK`) and "Nhập vào Xếp đội hình" (loads the board and opens the builder).

use crate::app_navigation::{NavTarget, navigate};
use crate::screens::comps_screen::CompsScreen;
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;
use std::time::Duration;
use tft_core::team_planner_board::{TeamBoard, encode_board};
use tft_core::team_planner_comp_board::comp_board;

/// How long the copy icon shows its check mark.
const FEEDBACK: Duration = Duration::from_secs(2);

impl CompsScreen {
    /// Builder board of the comp at `index` (units in the row's order).
    fn row_team_board(&self, index: usize) -> Option<TeamBoard> {
        let snapshot = self.snapshot.as_ref()?;
        Some(comp_board(snapshot.comps.get(index)?, &self.row_layouts.get(index)?.units))
    }

    fn copy_comp_code(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(board) = self.row_team_board(index) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(encode_board(&board)));
        let Some(id) = self.snapshot.as_ref().and_then(|s| s.comps.get(index)).map(|c| c.id.clone()) else { return };
        self.copied_comp = Some(id.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FEEDBACK).await;
            this.update(cx, |screen, cx| {
                if screen.copied_comp.as_deref() == Some(id.as_str()) {
                    screen.copied_comp = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn import_comp_to_builder(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(board) = self.row_team_board(index) else { return };
        let title = self.snapshot.as_ref().and_then(|s| s.comps.get(index)).map(|c| c.title.clone()).unwrap_or_default();
        let notice = format!("Đã nhập đội hình {title} — kéo tướng để chỉnh vị trí.");
        self.builder.update(cx, |b, cx| b.load_team_board(board, &notice, cx));
        navigate(NavTarget::OpenBuilder, cx);
    }

    /// The two icons for the comp at `index` (row clicks are not triggered by them).
    pub(crate) fn board_action_icons(&self, index: usize, comp_id: &str, cx: &mut Context<Self>) -> [Stateful<Div>; 2] {
        let copied = self.copied_comp.as_deref() == Some(comp_id);
        let (icon, tip) = if copied { ("check", "Đã chép mã — mở Xếp đội hình và bấm \"Dán mã\"") } else { ("copy", "Chép mã đội hình (dán vào Xếp đội hình bằng \"Dán mã\")") };
        let copy = ui_icon_button(SharedString::from(format!("comp-copy-{comp_id}")), icon, IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.copy_comp_code(index, cx);
            }));
        let import = ui_icon_button(SharedString::from(format!("comp-import-{comp_id}")), "import", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
            .tooltip(|window, cx| Tooltip::new("Nhập vào Xếp đội hình").build(window, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.import_comp_to_builder(index, cx);
            }));
        [copy, import]
    }
}
