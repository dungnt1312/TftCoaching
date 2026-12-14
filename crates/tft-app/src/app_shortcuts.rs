//! Keyboard shortcuts (work anywhere in the main window, also while typing in a search box):
//! Ctrl+K / Ctrl+F quick search, Ctrl+1..9 / Ctrl+0 pages (focus the page's search), Alt+1..5 comp detail
//! tabs, Alt+← / mouse Back = previous page, Ctrl+B sidebar, Ctrl+L AI chat, Ctrl+P pin on top, Ctrl+R refresh,
//! Esc closes the quick search, then the comp playbook modal.

use crate::app_navigation::Page;
use crate::app_root::AppRoot;
use gpui_kit::*;

actions!(
    tft_app,
    [
        OpenQuickSearch,
        ToggleSidebar,
        ToggleChat,
        TogglePin,
        RefreshData,
        CloseOverlays,
        GoBack,
        GoPage1,
        GoPage2,
        GoPage3,
        GoPage4,
        GoPage5,
        GoPage6,
        GoPage7,
        GoPage8,
        GoPage9,
        GoPage10,
        DetailTab1,
        DetailTab2,
        DetailTab3,
        DetailTab4,
        DetailTab5
    ]
);

/// Key context of the root element; bindings below only apply inside it.
pub const ROOT_CONTEXT: &str = "TftRoot";

pub fn bind_keys(cx: &mut App) {
    let ctx = Some(ROOT_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("ctrl-k", OpenQuickSearch, ctx),
        KeyBinding::new("ctrl-f", OpenQuickSearch, ctx),
        KeyBinding::new("ctrl-b", ToggleSidebar, ctx),
        KeyBinding::new("ctrl-l", ToggleChat, ctx),
        KeyBinding::new("ctrl-p", TogglePin, ctx),
        KeyBinding::new("ctrl-r", RefreshData, ctx),
        KeyBinding::new("escape", CloseOverlays, ctx),
        KeyBinding::new("alt-left", GoBack, ctx),
        KeyBinding::new("ctrl-1", GoPage1, ctx),
        KeyBinding::new("ctrl-2", GoPage2, ctx),
        KeyBinding::new("ctrl-3", GoPage3, ctx),
        KeyBinding::new("ctrl-4", GoPage4, ctx),
        KeyBinding::new("ctrl-5", GoPage5, ctx),
        KeyBinding::new("ctrl-6", GoPage6, ctx),
        KeyBinding::new("ctrl-7", GoPage7, ctx),
        KeyBinding::new("ctrl-8", GoPage8, ctx),
        KeyBinding::new("ctrl-9", GoPage9, ctx),
        KeyBinding::new("ctrl-0", GoPage10, ctx),
        KeyBinding::new("alt-1", DetailTab1, ctx),
        KeyBinding::new("alt-2", DetailTab2, ctx),
        KeyBinding::new("alt-3", DetailTab3, ctx),
        KeyBinding::new("alt-4", DetailTab4, ctx),
        KeyBinding::new("alt-5", DetailTab5, ctx),
    ]);
}

/// Wires every shortcut action (and the mouse Back button) onto the root element.
pub fn on_root_actions(root: Stateful<Div>, cx: &mut Context<AppRoot>) -> Stateful<Div> {
    let page = |i: usize| Page::SIDEBAR[i];
    let tab = |r: &mut AppRoot, i: usize, window: &mut Window, cx: &mut Context<AppRoot>| {
        // The open "Triển khai" window; on the comps page it first opens the selected row's.
        if !r.playbook_open(cx) && r.page == Page::Comps {
            if let Some(id) = r.screens.comps.read(cx).listed_selection() {
                r.go_to(crate::app_navigation::NavTarget::Comp(id), window, cx);
            }
        }
        if r.playbook_open(cx) {
            r.playbook.modal.update(cx, |m, cx| m.select_detail_tab(i, cx));
        }
    };
    root.key_context(ROOT_CONTEXT)
        .on_action(cx.listener(|r, _: &OpenQuickSearch, window, cx| r.open_quick_search(window, cx)))
        .on_action(cx.listener(|r, _: &ToggleSidebar, _, cx| r.toggle_sidebar(cx)))
        .on_action(cx.listener(|r, _: &ToggleChat, window, cx| r.toggle_chat(window, cx)))
        .on_action(cx.listener(|r, _: &TogglePin, window, cx| r.toggle_pin(window, cx)))
        .on_action(cx.listener(|r, _: &RefreshData, window, cx| r.refresh(true, window, cx)))
        // Esc: the topmost layer first (quick search › playbook modal › builder modal › open match / augment › the comps page's own
        // dropdowns), wherever the keyboard focus is.
        .on_action(cx.listener(|r, _: &CloseOverlays, window, cx| {
            if r.close_quick_search_if_open(window, cx) {
                return;
            }
            if r.settings_open {
                r.close_settings(window, cx);
            } else if r.playbook_open(cx) {
                r.close_playbook(true, window, cx);
            } else if r.builder_open {
                r.close_builder(true, window, cx);
            } else if r.screens.close_page_modal(r.page, window, cx) {
                // The open match / augment was the topmost layer.
            } else if r.page == crate::app_navigation::Page::Comps {
                r.screens.comps.update(cx, |c, cx| {
                    c.close_topmost_layer(cx);
                });
            }
        }))
        .on_action(cx.listener(|r, _: &GoBack, window, cx| r.go_back(window, cx)))
        .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), cx.listener(|r, _, window, cx| r.go_back(window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage1, window, cx| r.set_page(page(0), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage2, window, cx| r.set_page(page(1), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage3, window, cx| r.set_page(page(2), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage4, window, cx| r.set_page(page(3), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage5, window, cx| r.set_page(page(4), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage6, window, cx| r.set_page(page(5), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage7, window, cx| r.set_page(page(6), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage8, window, cx| r.set_page(page(7), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage9, window, cx| r.set_page(page(8), window, cx)))
        .on_action(cx.listener(move |r, _: &GoPage10, window, cx| r.set_page(page(9), window, cx)))
        .on_action(cx.listener(move |r, _: &DetailTab1, window, cx| tab(r, 0, window, cx)))
        .on_action(cx.listener(move |r, _: &DetailTab2, window, cx| tab(r, 1, window, cx)))
        .on_action(cx.listener(move |r, _: &DetailTab3, window, cx| tab(r, 2, window, cx)))
        .on_action(cx.listener(move |r, _: &DetailTab4, window, cx| tab(r, 3, window, cx)))
        .on_action(cx.listener(move |r, _: &DetailTab5, window, cx| tab(r, 4, window, cx)))
}
