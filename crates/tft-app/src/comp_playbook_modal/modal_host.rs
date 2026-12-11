//! `AppRoot` side of the playbook modal: opening / closing it, the scrim (below the header, so the
//! window buttons stay usable), focus hand-over and the `TFT_OPEN_COMP` dev aid.

use super::{CompPlaybookModal, PlaybookEvent};
use crate::app_root::AppRoot;
use crate::design_tokens::{HEADER_H, tokens};
use gpui_kit::*;

/// The modal entity plus the subscription to its Close / OpenOnPage events.
pub struct PlaybookHost {
    pub(crate) modal: Entity<CompPlaybookModal>,
    _events: Subscription,
}

impl PlaybookHost {
    pub fn new(window: &mut Window, cx: &mut Context<AppRoot>) -> Self {
        let modal = cx.new(CompPlaybookModal::new);
        let events = cx.subscribe_in(&modal, window, |root, _, event: &PlaybookEvent, window, cx| match event {
            PlaybookEvent::Close => root.close_playbook(true, window, cx),
            PlaybookEvent::OpenOnPage(target) => root.go_to(target.clone(), window, cx),
        });
        Self { modal, _events: events }
    }
}

impl AppRoot {
    pub(crate) fn playbook_open(&self, cx: &App) -> bool {
        self.playbook.modal.read(cx).is_open()
    }

    /// Opens (or switches to) a comp's playbook over the current page. Unknown ids do nothing.
    pub(crate) fn open_playbook(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let opened = self.playbook.modal.update(cx, |m, cx| m.open(id, window, cx));
        if opened {
            cx.notify();
        }
    }

    /// Opens a champion / item / trait / augment detail over the current page (or inside the
    /// open modal, which "← Quay lại" returns to).
    pub(crate) fn open_entity_modal(&mut self, kind: crate::game_icons::IconKind, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_quick_search(window, cx);
        if self.playbook.modal.update(cx, |m, cx| m.open_entity(kind, id, window, cx)) {
            cx.notify();
        }
    }

    /// Closes the modal. `restore_focus` (Esc / ✕ / scrim) puts the keyboard back where it was;
    /// page switches pass false and focus their own search box afterwards.
    pub(crate) fn close_playbook(&mut self, restore_focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.playbook_open(cx) {
            return;
        }
        let previous = self.playbook.modal.update(cx, |m, cx| m.close(cx));
        if restore_focus {
            match previous {
                Some(handle) => window.focus(&handle, cx),
                None => window.focus(&self.focus, cx),
            }
        }
        cx.notify();
    }

    /// Scrim + centred panel, or nothing.
    pub(crate) fn render_playbook(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.playbook_open(cx) {
            return None;
        }
        let tk = tokens(cx);
        Some(
            div()
                .id("playbook-scrim")
                .absolute()
                .top(px(HEADER_H))
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(tk.scrim)
                .occlude()
                .on_click(cx.listener(|root, _, window, cx| root.close_playbook(true, window, cx)))
                .child(self.playbook.modal.clone())
                .into_any_element(),
        )
    }

    /// Dev aid for screenshots: `TFT_OPEN_COMP=<comp id | "first">` opens that playbook at start.
    pub(crate) fn open_playbook_from_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // `TFT_OPEN_ENTITY=champion:DA_Jinx19` (item: / trait: / augment:) opens a detail card.
        if let Some((kind, id)) = std::env::var("TFT_OPEN_ENTITY").ok().and_then(|v| v.split_once(':').map(|(k, i)| (k.to_string(), i.to_string()))) {
            use crate::game_icons::IconKind;
            let kind = match kind.as_str() {
                "item" => IconKind::Item,
                "trait" => IconKind::Trait,
                "augment" => IconKind::Augment,
                _ => IconKind::Champion,
            };
            self.open_entity_modal(kind, &id, window, cx);
            return;
        }
        let Ok(want) = std::env::var("TFT_OPEN_COMP") else { return };
        let Some(snapshot) = self.snapshot.clone() else { return };
        let id = if want == "first" { snapshot.comps.first().map(|c| c.id.clone()) } else { Some(want) };
        if let Some(id) = id {
            self.open_playbook(&id, window, cx);
        }
    }
}
