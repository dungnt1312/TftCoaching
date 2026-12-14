//! AppRoot behaviour behind navigation, shortcuts and window conveniences: page switching (with
//! cross-link focus), sidebar collapse, always-on-top pin, Alt+Q show/hide, saving UI prefs.

use crate::app_navigation::{NavBus, NavTarget, Page};
use crate::app_root::AppRoot;
use crate::game_icons::IconKind;
use gpui_kit::*;

/// Pages remembered for Alt+Left / mouse Back.
const HISTORY_LIMIT: usize = 20;

impl AppRoot {
    /// Installs the navigation bus and applies every request on this root.
    pub(crate) fn listen_navigation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (tx, rx) = async_channel::unbounded::<NavTarget>();
        cx.set_global(NavBus(tx));
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(target) = rx.recv().await {
                if this.update_in(cx, |root, window, cx| root.go_to(target, window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Switches to the page owning `target` and focuses the entity there.
    pub(crate) fn go_to(&mut self, target: NavTarget, window: &mut Window, cx: &mut Context<Self>) {
        self.close_quick_search(window, cx);
        // Any comp link opens (or swaps) the playbook modal over the current page.
        match &target {
            NavTarget::Comp(id) => {
                self.open_playbook(id, window, cx);
                return;
            }
            // Champions, items, traits and augments open as a detail modal over the current page.
            NavTarget::Unit(id) => return self.open_entity_modal(IconKind::Champion, id, window, cx),
            NavTarget::Item(id) => return self.open_entity_modal(IconKind::Item, id, window, cx),
            NavTarget::Trait(id) => return self.open_entity_modal(IconKind::Trait, id, window, cx),
            NavTarget::Augment(id) => return self.open_entity_modal(IconKind::Augment, id, window, cx),
            NavTarget::OpenBuilder => return self.open_builder(window, cx),
            NavTarget::OpenAccountSettings => return self.open_settings(crate::settings_view::SettingsSection::Account, window, cx),
            _ => {}
        }
        if let NavTarget::SetStatsFilter(filter) = target {
            self.set_filter(filter, window, cx);
            return;
        }
        // Prepared prompt: open the chat panel (like Ctrl+L) and put it in the composer; the owner
        // edits and sends it.
        if let NavTarget::AskAi(text) = target {
            // No AI provider yet: every "Hỏi AI" button leads to Cài đặt › Trợ lý AI instead.
            if !crate::ai_ready_gate::ai_ready(cx) {
                return self.open_settings(crate::settings_view::SettingsSection::Ai, window, cx);
            }
            if !self.prefs.chat_open {
                self.prefs.chat_open = true;
                self.save_prefs();
            }
            self.screens.chat.update(cx, |chat, cx| chat.draft_prompt(&text, window, cx));
            cx.notify();
            return;
        }
        // "Xem trên trang ...": the old page navigation for the inner target.
        let target = match target {
            NavTarget::OnPage(inner) => *inner,
            other => other,
        };
        // Page first, then select: `set_page` focuses the search box, which in narrow (stacked)
        // mode would hide the detail `focus_comp` just opened.
        if let NavTarget::Player { region, riot_id } = &target {
            self.set_page(Page::Player, window, cx);
            self.screens.player.update(cx, |p, cx| p.open_player(riot_id, region, window, cx));
            return;
        }
        if let NavTarget::CompOnPage(id) = &target {
            self.set_page(Page::Comps, window, cx);
            self.screens.comps.update(cx, |v, cx| v.focus_comp(id, cx));
            return;
        }
        // Its selection is the page's modal, which `set_page` closes.
        if let NavTarget::Augment(id) = &target {
            self.set_page(Page::Augments, window, cx);
            self.screens.augments.update(cx, |v, cx| v.focus_augment(id, cx));
            return;
        }
        let s = &self.screens;
        let page = match &target {
            NavTarget::Page(page) => *page,
            NavTarget::OnPage(_) | NavTarget::Player { .. } | NavTarget::Augment(_) | NavTarget::AskAi(_) | NavTarget::SetStatsFilter(_) | NavTarget::OpenBuilder | NavTarget::OpenAccountSettings => return,
            NavTarget::Comp(id) | NavTarget::CompOnPage(id) => {
                // Handled above; kept for exhaustiveness.
                s.comps.update(cx, |v, cx| v.focus_comp(id, cx));
                Page::Comps
            }
            NavTarget::CompsFiltered(filter) => {
                s.comps.update(cx, |v, cx| v.apply_quick_filter(filter.clone(), cx));
                Page::Comps
            }
            NavTarget::Unit(id) => {
                s.units.update(cx, |v, cx| v.focus_unit(id, cx));
                Page::Units
            }
            NavTarget::Item(id) => {
                s.items.update(cx, |v, cx| v.focus_item(id, cx));
                Page::Items
            }
            NavTarget::Trait(id) => {
                s.traits.update(cx, |v, cx| v.focus_trait(id, cx));
                Page::Traits
            }
        };
        self.set_page(page, window, cx);
    }

    /// Opens a page (remembered, pushed on the back history) and puts the cursor in its search.
    pub(crate) fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving for a page (sidebar, Ctrl+N, "Xem trên trang", links to units / items ...) ends every
        // modal, also when it is the current page: the sidebar stays usable beside an open modal.
        self.close_quick_search(window, cx);
        self.close_settings(window, cx);
        self.close_playbook(false, window, cx);
        self.close_builder(false, window, cx);
        self.screens.close_page_modal(self.page, window, cx);
        if self.page != page {
            self.history.push(self.page);
            if self.history.len() > HISTORY_LIMIT {
                self.history.remove(0);
            }
            self.show_page(page);
        }
        self.screens.focus_search(page, window, cx);
        cx.notify();
    }

    /// Alt+Left / mouse Back: previous page (not pushed again). With quick search open, only closes it.
    pub(crate) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_quick_search_if_open(window, cx) {
            return;
        }
        // Inside the modal: previous card / comp first, then close.
        if self.playbook_open(cx) {
            if !self.playbook.modal.update(cx, |m, cx| m.go_back(window, cx)) {
                self.close_playbook(true, window, cx);
            }
            return;
        }
        if self.builder_open {
            self.close_builder(true, window, cx);
            return;
        }
        if self.screens.close_page_modal(self.page, window, cx) {
            return;
        }
        if let Some(page) = self.history.pop() {
            self.show_page(page);
            self.screens.focus_search(page, window, cx);
            cx.notify();
        }
    }

    fn show_page(&mut self, page: Page) {
        self.page = page;
        self.prefs.page = Some(page.key());
        self.save_prefs();
    }

    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.prefs.sidebar_collapsed = self.sidebar_collapsed;
        self.save_prefs();
        cx.notify();
    }

    /// Ctrl+L / header button: show or hide the AI chat panel (remembered); opening focuses its input.
    pub(crate) fn toggle_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.chat_open = !self.prefs.chat_open;
        self.save_prefs();
        if self.prefs.chat_open {
            self.screens.chat.update(cx, |chat, cx| chat.focus_input(window, cx));
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pinned = !self.pinned;
        crate::window_behavior::set_always_on_top(window, self.pinned);
        self.prefs.pinned = self.pinned;
        self.save_prefs();
        cx.notify();
    }

    /// Theme switch from the header, remembered.
    pub(crate) fn set_dark(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::theme::ThemeMode;
        crate::design_tokens::apply_app_theme(if dark { ThemeMode::Dark } else { ThemeMode::Light }, cx);
        self.prefs.dark = Some(dark);
        self.save_prefs();
        window.refresh();
    }

    /// Alt+Q (global): bring the app to the front, or minimize it back to the game.
    pub(crate) fn toggle_main_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // During a match Alt+Q shows / hides the app over the game, like the launcher logo.
        if self.in_game.active() {
            return self.toggle_in_game_app(window, cx);
        }
        let showing = !window.is_window_active();
        crate::window_behavior::toggle_main_window(window);
        if showing {
            // Coming back from the game: land straight in quick search (Esc shows the page).
            window.focus(&self.focus, cx);
            self.open_quick_search(window, cx);
        }
    }

    pub(crate) fn save_prefs(&self) {
        self.prefs.save();
    }
}
