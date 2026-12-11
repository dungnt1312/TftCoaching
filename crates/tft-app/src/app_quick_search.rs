//! Quick search (Ctrl+K / Ctrl+F / header box): mounts the command palette over the app with a
//! scrim. The palette dismisses itself on Esc, after a choice (it already sent the navigation
//! request) or on a click outside; focus then returns to the root so shortcuts keep working.

use crate::app_root::AppRoot;
use crate::command_palette::CommandPalette;
use crate::design_tokens::tokens;
use gpui_kit::*;

#[derive(Default)]
pub struct QuickSearch {
    palette: Option<Entity<CommandPalette>>,
    _dismiss: Option<Subscription>,
}

impl QuickSearch {
    pub(crate) fn palette(&self) -> Option<Entity<CommandPalette>> {
        self.palette.clone()
    }
}

impl AppRoot {
    pub(crate) fn open_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        if self.quick_search.palette.is_some() {
            return;
        }
        let palette = cx.new(|cx| CommandPalette::new(snapshot, window, cx));
        let dismiss = cx.subscribe_in(&palette, window, |root, _, _: &DismissEvent, window, cx| root.close_quick_search(window, cx));
        self.quick_search = QuickSearch { palette: Some(palette), _dismiss: Some(dismiss) };
        cx.notify();
    }

    /// Closes the palette if open (Esc with nothing open does nothing, so it never steals focus
    /// from a page's search box).
    pub(crate) fn close_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quick_search.palette.take().is_none() {
            return;
        }
        self.quick_search = QuickSearch::default();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Closes the palette if it is open; true when it was (Back then only closes it).
    pub(crate) fn close_quick_search_if_open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = self.quick_search.palette.is_some();
        self.close_quick_search(window, cx);
        open
    }

    /// Scrim + palette card near the top, or nothing.
    pub(crate) fn render_quick_search(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = self.quick_search.palette.clone()?;
        let tk = tokens(cx);
        Some(
            div()
                .id("quick-search-scrim")
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .pt(px(72.))
                .bg(tk.scrim)
                // Blocks mouse + wheel to the app below, so scrolling the list never scrolls the page.
                .occlude()
                .on_click(cx.listener(|root, _, window, cx| root.close_quick_search(window, cx)))
                // Clicks on the card must not reach the scrim.
                .child(div().id("quick-search-card").on_click(|_, _, cx| cx.stop_propagation()).child(palette))
                .into_any_element(),
        )
    }
}
