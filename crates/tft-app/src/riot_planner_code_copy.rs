//! "Chép mã Team Planner": the icon button that puts the game's own Team Planner code
//! (`tft_core::riot_team_planner_code`) on the clipboard, shared by the comp rows, the comp detail
//! window and the pinned strip. The player pastes it in the in-game Team Planner, which then
//! marks those champions in the shop. Clipboard only: nothing talks to the game. The button that
//! copied last shows a check mark for `FEEDBACK`; without a code it is disabled and says why.

use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;
use std::time::Duration;

/// How long the button shows its check mark.
const FEEDBACK: Duration = Duration::from_secs(2);

pub(crate) const COPY_TIP: &str = "Chép mã Team Planner — Dán trong Team Planner của game";
const COPIED_TIP: &str = "Đã chép mã Team Planner — Dán trong Team Planner của game";
const NO_CODE_TIP: &str = "Chưa tạo được mã Team Planner: đội hình cần 1–10 tướng và mùa này phải có mã tướng";

/// Key of the button that copied last (empty = none); `token` tells a newer copy from an older
/// one whose timer is still running.
#[derive(Default)]
struct LastCopied {
    key: String,
    token: u64,
}

impl Global for LastCopied {}

/// Icon button copying `code` (`None` = no code for this team: disabled). `key` names the button
/// among all windows ("row-<comp id>", "pinned", ...).
pub(crate) fn planner_code_icon_button(key: &str, code: Option<String>, size: ButtonSize, cx: &App) -> Stateful<Div> {
    let copied = cx.try_global::<LastCopied>().is_some_and(|last| last.key == key);
    let (icon, tip) = match (&code, copied) {
        (None, _) => ("share", NO_CODE_TIP),
        (Some(_), true) => ("check", COPIED_TIP),
        (Some(_), false) => ("share", COPY_TIP),
    };
    let key = key.to_string();
    ui_icon_button(SharedString::from(format!("planner-code-{key}")), icon, IconButtonVariant::Ghost, size, false, code.is_none(), cx)
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        // Not a press on what is behind the button (a comp row, the draggable strip).
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            if let Some(code) = &code {
                copy_with_feedback(code, &key, cx);
            }
        })
}

fn copy_with_feedback(code: &str, key: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
    let last = cx.default_global::<LastCopied>();
    last.token += 1;
    last.key = key.to_string();
    let token = last.token;
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(FEEDBACK).await;
        cx.update(|cx| {
            let last = cx.default_global::<LastCopied>();
            if last.token == token {
                last.key.clear();
                cx.refresh_windows();
            }
        });
    })
    .detach();
}
