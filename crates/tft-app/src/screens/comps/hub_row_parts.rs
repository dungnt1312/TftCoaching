//! Small widgets that make "Đội hình" the hub: the "Triển khai" icon button (opens the game-plan
//! modal), the lock badge of comps that need unlocking, and the "see in Đội hình" link button the
//! Units / Items / Traits / Starting-components pages use.

use crate::app_navigation::{NavTarget, navigate};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, IconButtonVariant, button_icon, ui_button, ui_icon_button};
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// Icon "Triển khai" button (MetaTFT-style row action): opens the comp's game plan. Stops the click
/// from also selecting the list row it sits on.
pub fn deploy_icon_button(scope: &str, comp_id: &str, cx: &App) -> Stateful<Div> {
    let target = NavTarget::Comp(comp_id.to_string());
    ui_icon_button(SharedString::from(format!("{scope}-deploy-{comp_id}")), "play", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
        .tooltip(|window, cx| Tooltip::new("Triển khai — mở kế hoạch chơi (Shift+Enter)").build(window, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            navigate(target.clone(), cx);
        })
}

/// Number of units of `comp` that must be unlocked in-game before they show up in the shop.
pub fn locked_unit_count(snapshot: &MetaSnapshot, comp: &MetaComp) -> usize {
    comp.units.iter().filter(|u| snapshot.units.get(*u).is_some_and(|i| i.unlock.is_some())).count()
}

/// "🔒 N" chip (gold lock icon + count), `None` when the comp needs no unlocking.
pub fn lock_badge(snapshot: &MetaSnapshot, comp: &MetaComp, cx: &App) -> Option<Div> {
    let n = locked_unit_count(snapshot, comp);
    (n > 0).then(|| {
        let tk = tokens(cx);
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(3.))
            .px(px(6.))
            .py(px(1.))
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .text_size(px(text_size::micro()))
            .text_color(rgb(0xf0c040))
            .child(button_icon("lock", 12.))
            .child(n.to_string())
    })
}

/// Secondary button that jumps to "Đội hình" pre-filtered by `filter` ("Đội hình dùng tướng này").
pub fn comps_link_button(id: impl Into<ElementId>, label: &str, filter: CompQuickFilter, cx: &App) -> Stateful<Div> {
    ui_button(id, ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
        .flex_none()
        .child(crate::ui::ui_button::button_icon("layers", 13.)).child(label.to_string())
        .on_click(move |_, _, cx| navigate(NavTarget::CompsFiltered(filter.clone()), cx))
}
