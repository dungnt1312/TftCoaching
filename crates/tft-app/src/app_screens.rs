//! All page views, created once and kept alive (so each keeps its search / sort / selection
//! state when switching pages). `install` pushes a new meta snapshot to every page.

use crate::app_navigation::Page;
use crate::chat_sidebar::ChatSidebar;
use crate::screens::augments_screen::AugmentsScreen;
use crate::screens::builder_screen::BuilderScreen;
use crate::screens::comps_screen::CompsScreen;
use crate::screens::items_screen::ItemsScreen;
use crate::screens::live_screen::LiveScreen;
use crate::screens::explorer_screen::ExplorerScreen;
use crate::screens::leaderboard_screen::LeaderboardScreen;
use crate::screens::meta_shift_screen::MetaShiftScreen;
use crate::screens::tools_screen::ToolsScreen;
use crate::screens::player_screen::PlayerScreen;
use crate::screens::recipes_screen::RecipesScreen;
use crate::screens::smeech_unlock_screen::SmeechUnlockScreen;
use crate::screens::starting_components_screen::StartingComponentsScreen;
use crate::screens::traits_screen::TraitsScreen;
use crate::screens::units_screen::UnitsScreen;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;

pub struct AppScreens {
    pub comps: Entity<CompsScreen>,
    pub units: Entity<UnitsScreen>,
    pub items: Entity<ItemsScreen>,
    pub augments: Entity<AugmentsScreen>,
    pub traits: Entity<TraitsScreen>,
    pub recipes: Entity<RecipesScreen>,
    pub builder: Entity<BuilderScreen>,
    pub player: Entity<PlayerScreen>,
    pub starter: Entity<StartingComponentsScreen>,
    pub meta_shift: Entity<MetaShiftScreen>,
    pub tools: Entity<ToolsScreen>,
    pub explorer: Entity<ExplorerScreen>,
    pub leaderboard: Entity<LeaderboardScreen>,
    pub smeech_unlock: Entity<SmeechUnlockScreen>,
    pub live: Entity<LiveScreen>,
    /// Right-hand AI chat panel (not a page; shown beside any page).
    pub chat: Entity<ChatSidebar>,
}

impl AppScreens {
    pub fn new<T>(window: &mut Window, cx: &mut Context<T>) -> Self {
        let builder = cx.new(|cx| BuilderScreen::new(window, cx));
        Self {
            comps: cx.new(|cx| CompsScreen::new(builder.clone(), window, cx)),
            units: cx.new(|cx| UnitsScreen::new(window, cx)),
            items: cx.new(|cx| ItemsScreen::new(window, cx)),
            augments: cx.new(|cx| AugmentsScreen::new(window, cx)),
            traits: cx.new(|cx| TraitsScreen::new(window, cx)),
            recipes: cx.new(|cx| RecipesScreen::new(window, cx)),
            smeech_unlock: cx.new(|cx| SmeechUnlockScreen::new(builder.clone(), window, cx)),
            builder,
            player: cx.new(|cx| PlayerScreen::new(window, cx)),
            starter: cx.new(|cx| StartingComponentsScreen::new(window, cx)),
            meta_shift: cx.new(|cx| MetaShiftScreen::new(window, cx)),
            tools: cx.new(|cx| ToolsScreen::new(window, cx)),
            explorer: cx.new(|cx| ExplorerScreen::new(window, cx)),
            leaderboard: cx.new(|cx| LeaderboardScreen::new(window, cx)),
            live: cx.new(LiveScreen::new),
            chat: cx.new(|cx| ChatSidebar::new(window, cx)),
        }
    }

    /// The modal the page itself has open (a match, an augment), mounted by the root like its own.
    /// `keep_focus`: take the keyboard back when it got lost to the page below.
    pub fn render_page_modal<T>(&self, page: Page, keep_focus: bool, window: &mut Window, cx: &mut Context<T>) -> Option<AnyElement> {
        match page {
            Page::Player => self.player.update(cx, |v, cx| v.render_page_modal(keep_focus, window, cx)),
            Page::Augments => self.augments.update(cx, |v, cx| v.render_page_modal(keep_focus, window, cx)),
            _ => None,
        }
    }

    /// Closes the page's own modal; true when one was open.
    pub fn close_page_modal<T>(&self, page: Page, window: &mut Window, cx: &mut Context<T>) -> bool {
        match page {
            Page::Player => self.player.update(cx, |v, cx| v.close_match(window, cx)),
            Page::Augments => self.augments.update(cx, |v, cx| v.close_detail(window, cx)),
            _ => false,
        }
    }

    pub fn install<T>(&self, snapshot: &Rc<MetaSnapshot>, cx: &mut Context<T>) {
        let s = snapshot;
        self.comps.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.units.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.items.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.augments.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.traits.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.recipes.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.builder.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.player.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.starter.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.meta_shift.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.tools.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.explorer.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.leaderboard.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        self.live.update(cx, |v, cx| v.set_snapshot(s.clone(), cx));
        // The chat runs its tools on a background thread, so it gets its own `Send` copy.
        let shared = std::sync::Arc::new(MetaSnapshot::clone(s));
        // The Smeech board search runs on a background thread too.
        self.smeech_unlock.update(cx, |v, cx| v.set_snapshot(s.clone(), shared.clone(), cx));
        self.chat.update(cx, |v, cx| v.set_snapshot(shared, cx));
    }

    /// Puts the cursor in the page's search box (no-op on pages without one).
    pub fn focus_search<T>(&self, page: Page, window: &mut Window, cx: &mut Context<T>) {
        match page {
            Page::Comps => self.comps.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Units => self.units.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Items => self.items.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Augments => self.augments.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Traits => self.traits.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Recipes => self.recipes.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Player => self.player.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Starter => self.starter.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::MetaShift => self.meta_shift.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Tools => self.tools.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Explorer => self.explorer.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Leaderboard => self.leaderboard.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::SmeechUnlock => self.smeech_unlock.update(cx, |v, cx| v.focus_search(window, cx)),
            Page::Live => {}
        }
    }

    pub fn view(&self, page: Page) -> AnyElement {
        match page {
            Page::Comps => self.comps.clone().into_any_element(),
            Page::Units => self.units.clone().into_any_element(),
            Page::Items => self.items.clone().into_any_element(),
            Page::Augments => self.augments.clone().into_any_element(),
            Page::Traits => self.traits.clone().into_any_element(),
            Page::Recipes => self.recipes.clone().into_any_element(),
            Page::Player => self.player.clone().into_any_element(),
            Page::Starter => self.starter.clone().into_any_element(),
            Page::MetaShift => self.meta_shift.clone().into_any_element(),
            Page::Tools => self.tools.clone().into_any_element(),
            Page::Explorer => self.explorer.clone().into_any_element(),
            Page::Leaderboard => self.leaderboard.clone().into_any_element(),
            Page::SmeechUnlock => self.smeech_unlock.clone().into_any_element(),
            Page::Live => self.live.clone().into_any_element(),
        }
    }
}
