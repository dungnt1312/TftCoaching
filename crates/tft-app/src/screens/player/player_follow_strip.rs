//! "Theo dõi" / "Đang theo dõi" toggle next to the Player page's search button. The followed
//! players themselves are listed in the search history dropdown.

use super::super::{LookupState, PlayerScreen};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl PlayerScreen {
    /// The toggle for the profile on screen (`None` without a profile). A refused follow (list
    /// full) shows its reason as the button's tooltip.
    pub(crate) fn render_follow_toggle(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let LookupState::Result(profile, ..) = &self.state else { return None };
        let followed = self.follow.is_followed(&profile.region, &profile.riot_id);
        let variant = if followed { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        let notice: Option<SharedString> = self.follow.notice.clone().map(Into::into);
        Some(
            ui_button("player-follow", variant, ButtonSize::Md, false, false, cx)
                .child(crate::ui::ui_button::button_icon("star", 15.)).child(if followed { "Đang theo dõi" } else { "Theo dõi" })
                .when_some(notice, |b, n| b.tooltip(move |window, cx| Tooltip::new(n.clone()).build(window, cx)))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_follow_current(cx))),
        )
    }
}
