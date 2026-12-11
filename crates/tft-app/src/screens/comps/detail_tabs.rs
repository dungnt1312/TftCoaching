//! Tabs of the comp detail ("Triển khai" modal): MetaTFT-style tab strip and the active tab's body. Only the
//! active tab is built, and only once the comp's detail has loaded.

use super::detail_widgets::muted;
use crate::ui::ui_layout::{underline_tab, underline_tab_strip};
use super::comp_detail_view::CompDetailView;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Options,
    UnitsItems,
    TraitsStats,
    ProNotes,
    Counters,
}

impl DetailTab {
    pub(crate) const ALL: [DetailTab; 5] = [DetailTab::Options, DetailTab::UnitsItems, DetailTab::TraitsStats, DetailTab::ProNotes, DetailTab::Counters];

    /// Dev aid like `TFT_START_TAB`: `TFT_COMP_TAB=0..4` opens that detail tab first.
    pub(crate) fn initial() -> DetailTab {
        std::env::var("TFT_COMP_TAB").ok().and_then(|v| v.parse::<usize>().ok()).and_then(|i| Self::ALL.get(i).copied()).unwrap_or(DetailTab::Options)
    }

    fn label(self) -> &'static str {
        match self {
            DetailTab::Options => "Triển khai",
            DetailTab::UnitsItems => "Tướng & Trang Bị",
            DetailTab::TraitsStats => "Tộc/Hệ & Số Liệu",
            DetailTab::ProNotes => "Lõi & Ghi chú pro",
            DetailTab::Counters => "Khắc Chế",
        }
    }
}

impl CompDetailView {
    /// Underline-style tabs like MetaTFT (Alt+1..5): the active one bold with an accent underline.
    pub(crate) fn render_tab_bar(&self, cx: &mut Context<Self>) -> Div {
        underline_tab_strip(cx).children(DetailTab::ALL.into_iter().enumerate().map(|(i, tab)| {
            let hint: SharedString = format!("Alt+{}", i + 1).into();
            underline_tab(SharedString::from(format!("comp-tab-{i}")), tab.label(), self.tab == tab, cx)
                .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
        }))
    }

    /// Body of the active tab, or the loading / retry state while the detail is not there.
    pub(crate) fn render_tab_body(&self, snapshot: &MetaSnapshot, comp: &MetaComp, cx: &mut Context<Self>) -> Div {
        match (self.details.clone(), self.load_error.clone()) {
            (Some(details), _) => match self.tab {
                DetailTab::Options => self.render_options_tab(snapshot, comp, &details, cx),
                DetailTab::UnitsItems => self.render_units_tab(snapshot, comp, &details, cx),
                DetailTab::TraitsStats => self.render_traits_ranks_tab(snapshot, comp, &details, cx),
                DetailTab::ProNotes => self.render_pro_notes_tab(snapshot, &details, cx),
                DetailTab::Counters => self.render_counters_tab(snapshot, &details, cx),
            },
            (None, Some(message)) => {
                let id = comp.id.clone();
                v_flex().flex_none().gap(px(8.)).items_start().child(muted(format!("Không tải được chi tiết đội hình: {message}"), cx)).child(
                    ui_button("comp-detail-retry", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx).child(crate::ui::ui_button::button_icon("refresh", 13.)).child("Thử lại").on_click(cx.listener(
                        move |_, _, _, cx| cx.emit(super::comp_detail_view::CompDetailEvent::Retry(id.clone())),
                    )),
                )
            }
            // Loading (or about to load on the next frame): the header is already shown.
            (None, _) => v_flex().flex_none().child(muted("Đang tải chi tiết đội hình...", cx)),
        }
    }
}
