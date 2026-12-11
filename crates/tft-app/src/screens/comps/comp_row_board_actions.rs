//! Comp row icons that hand the comp's final board to the team builder, like MetaTFT's row icons:
//! "Chép mã đội hình" (share code to the clipboard, pasted with "Dán mã" in Xếp đội hình; a check
//! mark for `FEEDBACK`) and "Nhập vào Xếp đội hình" (loads the board and opens the builder). Both
//! place units like the "Bố Trí Đội Hình" board when the comp's details are loaded; the import
//! loads missing details first (spinner icon meanwhile) and falls back to plain order on failure.

use crate::app_navigation::{NavTarget, navigate};
use crate::screens::comps_screen::CompsScreen;
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;
use std::rc::Rc;
use std::time::Duration;
use tft_core::comp_details::fetch_comp_details;
use tft_core::team_planner_board::{TeamBoard, encode_board};
use tft_core::team_planner_comp_board::comp_board;

/// How long the copy icon shows its check mark.
const FEEDBACK: Duration = Duration::from_secs(2);

impl CompsScreen {
    /// Builder board of comp `comp_id` (row order; positions from its details when loaded) and its title.
    fn row_team_board(&self, comp_id: &str) -> Option<(TeamBoard, String)> {
        let snapshot = self.snapshot.as_ref()?;
        let index = snapshot.comps.iter().position(|c| c.id == comp_id)?;
        let comp = &snapshot.comps[index];
        let details = self.details.get(comp_id).map(Rc::as_ref);
        Some((comp_board(comp, &self.row_layouts.get(index)?.units, details), comp.title.clone()))
    }

    fn copy_comp_code(&mut self, comp_id: String, cx: &mut Context<Self>) {
        let Some((board, _)) = self.row_team_board(&comp_id) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(encode_board(&board)));
        self.copied_comp = Some(comp_id.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FEEDBACK).await;
            this.update(cx, |screen, cx| {
                if screen.copied_comp.as_deref() == Some(comp_id.as_str()) {
                    screen.copied_comp = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Loads the comp's details first when missing (disk cache makes that instant for prefetched ones).
    fn import_comp_to_builder(&mut self, comp_id: String, cx: &mut Context<Self>) {
        if self.details.contains_key(&comp_id) {
            self.finish_import(&comp_id, cx);
            return;
        }
        if self.importing_comp.is_some() {
            return;
        }
        self.importing_comp = Some(comp_id.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let task_id = comp_id.clone();
            let result = cx.background_spawn(async move { fetch_comp_details(&task_id) }).await;
            this.update(cx, |screen, cx| {
                screen.importing_comp = None;
                match result {
                    Ok(details) => {
                        screen.details.entry(comp_id.clone()).or_insert_with(|| Rc::new(details));
                    }
                    // No position data: the board falls back to plain order.
                    Err(err) => eprintln!("{err:#}"),
                }
                screen.finish_import(&comp_id, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finish_import(&mut self, comp_id: &str, cx: &mut Context<Self>) {
        let Some((board, title)) = self.row_team_board(comp_id) else {
            cx.notify();
            return;
        };
        let notice = format!("Đã nhập đội hình {title}.");
        self.builder.update(cx, |b, cx| b.load_team_board(board, &notice, cx));
        navigate(NavTarget::OpenBuilder, cx);
    }

    /// The two icons for the comp at `_index` (row clicks are not triggered by them).
    pub(crate) fn board_action_icons(&self, _index: usize, comp_id: &str, cx: &mut Context<Self>) -> [Stateful<Div>; 2] {
        let copied = self.copied_comp.as_deref() == Some(comp_id);
        let (icon, tip) = if copied { ("check", "Đã chép mã — mở Xếp đội hình và bấm \"Dán mã\"") } else { ("copy", "Chép mã đội hình (dán vào Xếp đội hình bằng \"Dán mã\")") };
        let id = comp_id.to_string();
        let copy = ui_icon_button(SharedString::from(format!("comp-copy-{comp_id}")), icon, IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.copy_comp_code(id.clone(), cx);
            }));
        let importing = self.importing_comp.as_deref() == Some(comp_id);
        let (icon, tip) = if importing { ("refresh", "Đang tải bố trí đội hình…") } else { ("import", "Nhập vào Xếp đội hình (giữ bố trí đội hình)") };
        let id = comp_id.to_string();
        let import = ui_icon_button(SharedString::from(format!("comp-import-{comp_id}")), icon, IconButtonVariant::Ghost, ButtonSize::Sm, false, importing, cx)
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.import_comp_to_builder(id.clone(), cx);
            }));
        [copy, import]
    }
}
