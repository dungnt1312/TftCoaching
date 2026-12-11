//! Actions on one match of the "Lịch sử đấu" page: copy its summary / id, open the player's
//! MetaTFT page and "Hỏi AI phân tích trận" (opens the chat with a prepared prompt). The actions
//! sit in the match modal's header; a small copy icon sits on the match row itself.

use super::player_match_summary_text::{SummaryNames, ask_ai_prompt, match_summary_text, metatft_profile_url, winner_lines};
use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::trait_unit_count;
use super::player_match_detail_panel::DetailState;
use crate::screens::player_screen::PlayerScreen;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, IconButtonVariant, button_icon, ui_button, ui_icon_button};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_client::now_ms;
use tft_core::player_profile::PlayerMatch;

/// How long a copy button shows "Đã sao chép".
const FEEDBACK: std::time::Duration = std::time::Duration::from_secs(2);
/// Top placements of the lobby added to the AI prompt.
const AI_WINNERS: usize = 3;

/// Which copy button was just used (`copied` = (match id, kind)).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CopyKind {
    Summary,
    MatchId,
    /// The AI prompt could not be sent (chat busy) and was copied instead.
    AskAi,
}

/// Runs `f` with display-name lookups backed by the snapshot.
fn with_names<R>(snapshot: &MetaSnapshot, f: impl FnOnce(&SummaryNames) -> R) -> R {
    let trait_count = |id: &str, tier: u8| format!("{} {}", snapshot.trait_name(id), trait_unit_count(snapshot, id, tier));
    f(&SummaryNames { unit: &|id| snapshot.unit_name(id), item: &|id| snapshot.item_name(id), trait_count: &trait_count })
}

impl PlayerScreen {
    /// (summary text, lobby winners' lines) of a match; the winners / notes are empty until the
    /// lobby is loaded.
    fn summarize_match(&self, m: &PlayerMatch) -> Option<(String, Vec<String>)> {
        let snapshot = self.snapshot.as_ref()?;
        let (_, riot_id) = self.profile_identity()?;
        let analysis = self.analyses.get(&m.match_id).cloned().flatten();
        let notes: Vec<String> = analysis.as_ref().map(|a| a.notes.iter().map(|n| n.text.clone()).collect()).unwrap_or_default();
        let region = self.match_region(m);
        Some(with_names(snapshot, |names| {
            let summary = match_summary_text(&riot_id, &region, m, now_ms(), &notes, names);
            let winners = match (self.details.get(&m.match_id), &analysis) {
                (Some(DetailState::Ready(detail)), a) => winner_lines(detail, AI_WINNERS, a.as_ref().map(|a| a.me), names),
                _ => Vec::new(),
            };
            (summary, winners)
        }))
    }

    /// Server of a match: its id prefix ("VN2_123"), else the selected region chip.
    fn match_region(&self, m: &PlayerMatch) -> String {
        m.match_id.split_once('_').map(|(p, _)| p.to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| self.region.to_string())
    }

    /// Copies text and flags `kind` of the match as "copied" for `FEEDBACK`.
    fn copy_with_feedback(&mut self, text: String, match_key: String, kind: CopyKind, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.flag_copied((match_key, kind), cx);
    }

    fn flag_copied(&mut self, flag: (String, CopyKind), cx: &mut Context<Self>) {
        self.copied = Some(flag.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FEEDBACK).await;
            this.update(cx, |screen, cx| {
                if screen.copied.as_ref() == Some(&flag) {
                    screen.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The chat refused the prompt: show "Đã chép câu hỏi" on the open match's AI button.
    pub(crate) fn note_ai_prompt_copied(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.expanded.clone() {
            self.flag_copied((key, CopyKind::AskAi), cx);
        }
    }

    pub(crate) fn copy_match_summary(&mut self, m: &PlayerMatch, cx: &mut Context<Self>) {
        if let Some((summary, _)) = self.summarize_match(m) {
            self.copy_with_feedback(summary, row_key(m), CopyKind::Summary, cx);
        }
    }

    fn open_match_on_metatft(&self, m: &PlayerMatch, cx: &mut Context<Self>) {
        let Some((_, riot_id)) = self.profile_identity() else { return };
        match metatft_profile_url(&self.match_region(m), &riot_id) {
            Some(url) => cx.open_url(&url),
            None => eprintln!("không tạo được link MetaTFT cho {riot_id}"),
        }
    }

    fn ask_ai_about_match(&self, m: &PlayerMatch, cx: &mut Context<Self>) {
        let Some((_, riot_id)) = self.profile_identity() else { return };
        if m.match_id.is_empty() {
            return;
        }
        navigate(NavTarget::AskAi(ask_ai_prompt(&m.match_id, &riot_id, &self.match_region(m))), cx);
    }

    /// Small copy icon at the end of a match row (swaps to a check mark after copying).
    pub(crate) fn render_row_copy_icon(&self, m: &PlayerMatch, cx: &mut Context<Self>) -> Stateful<Div> {
        let done = self.is_copied(m, CopyKind::Summary);
        let owned = m.clone();
        ui_icon_button(format!("pm-row-copy-{}", row_key(m)), if done { "check" } else { "copy" }, IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, _, cx| this.copy_match_summary(&owned, cx)))
            .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new("Sao chép trận").build(window, cx))
    }

    fn is_copied(&self, m: &PlayerMatch, kind: CopyKind) -> bool {
        self.copied.as_ref().is_some_and(|(key, k)| *key == row_key(m) && *k == kind)
    }

    /// Actions in the match modal's header: icon buttons (copy summary, copy match id, open on
    /// MetaTFT; a check mark for 2 s after copying) + the primary "Hỏi AI phân tích trận".
    pub(crate) fn render_match_header_actions(&self, m: &PlayerMatch, cx: &mut Context<Self>) -> Div {
        let key = row_key(m);
        let icon = |id: &str, icon: &'static str, hint: &'static str, cx: &mut Context<Self>| {
            ui_icon_button(SharedString::from(format!("pm-act-{id}-{key}")), icon, IconButtonVariant::Ghost, ButtonSize::Md, false, false, cx)
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(hint).build(window, cx))
        };
        let (a, b, c, d) = (m.clone(), m.clone(), m.clone(), m.clone());
        let summary_done = self.is_copied(m, CopyKind::Summary);
        let id_done = self.is_copied(m, CopyKind::MatchId);
        let summary = icon("copy", if summary_done { "check" } else { "copy" }, if summary_done { "Đã sao chép" } else { "Sao chép tóm tắt trận" }, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.copy_match_summary(&a, cx)));
        let id_btn = icon("copy-id", if id_done { "check" } else { "file-text" }, if id_done { "Đã sao chép" } else { "Sao chép mã trận" }, cx).on_click(cx.listener(move |this, _, _, cx| {
            if !b.match_id.is_empty() {
                this.copy_with_feedback(b.match_id.clone(), row_key(&b), CopyKind::MatchId, cx);
            }
        }));
        let web = icon("web", "external-link", "Mở trên MetaTFT", cx).on_click(cx.listener(move |this, _, _, cx| this.open_match_on_metatft(&c, cx)));
        let ask_label = if self.is_copied(m, CopyKind::AskAi) { "Đã chép câu hỏi — dán vào khung chat" } else { "Hỏi AI phân tích trận" };
        let ask = ui_button(SharedString::from(format!("pm-act-ask-ai-{key}")), ButtonVariant::Primary, ButtonSize::Md, false, false, cx)
            .child(button_icon("sparkles", 15.))
            .child(ask_label)
            .on_click(cx.listener(move |this, _, _, cx| this.ask_ai_about_match(&d, cx)));
        let ask = crate::ai_ready_gate::gate_ask_button(ask, cx);
        h_flex().flex_none().items_center().gap(px(2.)).child(summary).child(id_btn).child(web).child(div().w(px(6.))).child(ask)
    }
}

/// Same key as the match row's element id (match id, else timestamp).
fn row_key(m: &PlayerMatch) -> String {
    if m.match_id.is_empty() { format!("t{}", m.timestamp_ms) } else { m.match_id.clone() }
}
