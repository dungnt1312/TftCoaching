//! Open match of the "Lịch sử đấu" list (body of `player_match_modal`): loads the whole lobby on first open (background,
//! cached on disk), then shows "Phân tích" (notes, me vs lobby numbers, comp + missing units,
//! carries' items vs popular items) or "Người chơi (8)" (`player_match_lobby_view`). The round tabs
//! of recorded matches come from `player_match_timeline_state`.

use crate::app_navigation::NavTarget;
use crate::comp_view_parts::link;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use crate::screens::player_screen::PlayerScreen;
use crate::ui::ui_button::button_icon;
use crate::ui::ui_layout::{section_title, ui_card};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::match_analysis::{MatchAnalysis, NoteTone, analyze_match};
use tft_core::match_detail::{MatchDetail, fetch_match_detail};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_history_insights::round_label;
use tft_core::player_profile::PlayerMatch;

/// A match's lobby download. Only the lobby is cached per match id: the analysis depends on who
/// is looked up and on the meta snapshot, so it lives in `PlayerScreen::analyses`.
pub(crate) enum DetailState {
    Loading,
    Error(String),
    Ready(Rc<MatchDetail>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetailTab {
    Analysis,
    Lobby,
    /// "Tổng kết", "Dòng thời gian", "Chi tiết vòng": only for recorded matches.
    Recap,
    Timeline,
    Round,
}

impl DetailTab {
    pub(crate) fn needs_recording(self) -> bool {
        matches!(self, DetailTab::Recap | DetailTab::Timeline | DetailTab::Round)
    }
}

impl PlayerScreen {
    /// Opens / closes a match; the first open of a match starts its lobby download.
    pub(crate) fn toggle_match(&mut self, m: &PlayerMatch, cx: &mut Context<Self>) {
        if m.match_id.is_empty() || m.detail_url.is_empty() {
            return;
        }
        if self.expanded.as_deref() == Some(m.match_id.as_str()) {
            self.expanded = None;
            cx.notify();
            return;
        }
        self.expanded = Some(m.match_id.clone());
        if !matches!(self.details.get(&m.match_id), Some(DetailState::Ready(..)) | Some(DetailState::Loading)) {
            self.load_detail(m.match_id.clone(), m.detail_url.clone(), cx);
        }
        self.open_timeline(m, cx);
        self.ensure_analysis(&m.match_id);
        cx.notify();
    }

    /// Analyses the looked-up player in a loaded lobby (once per player + snapshot: the map is
    /// cleared on every new search / snapshot). `None` = the player is not in that lobby.
    pub(crate) fn ensure_analysis(&mut self, match_id: &str) {
        if self.analyses.contains_key(match_id) {
            return;
        }
        let (Some(DetailState::Ready(detail)), Some((puuid, riot_id)), Some(snapshot)) =
            (self.details.get(match_id), self.profile_identity(), self.snapshot.as_ref())
        else {
            return;
        };
        let analysis = detail.player_index(&puuid, &riot_id).map(|me| {
            let mut analysis = analyze_match(detail, me, snapshot);
            analysis.notes.extend(self.round_notes(match_id));
            Rc::new(analysis)
        });
        self.analyses.insert(match_id.to_string(), analysis);
    }

    fn load_detail(&mut self, match_id: String, url: String, cx: &mut Context<Self>) {
        self.details.insert(match_id.clone(), DetailState::Loading);
        let task = cx.background_spawn(async move { fetch_match_detail(&url, false) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |screen, cx| {
                let state = match result {
                    Ok(detail) => DetailState::Ready(Rc::new(detail)),
                    Err(err) => DetailState::Error(format!("{err:#}")),
                };
                screen.details.insert(match_id.clone(), state);
                screen.ensure_analysis(&match_id);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Body of the match modal under its tab strip: the active tab, or the loading / error state.
    pub(crate) fn render_match_detail(&self, snapshot: &MetaSnapshot, m: &PlayerMatch, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let match_id = m.match_id.as_str();
        let tab = self.shown_detail_tab(m);
        if tab.needs_recording() {
            return div().p(px(crate::ui::ui_modal::MODAL_PAD_X)).child(self.render_round_tab(snapshot, m, tab, cx)).into_any_element();
        }
        let body = match self.details.get(match_id) {
            None | Some(DetailState::Loading) => div().text_color(tk.text_secondary).child("Đang tải phòng đấu...").into_any_element(),
            Some(DetailState::Error(message)) => div().text_color(tk.danger).child(format!("Không tải được phòng đấu: {message}")).into_any_element(),
            Some(DetailState::Ready(detail)) => {
                let analysis = self.analyses.get(match_id).cloned().flatten();
                match (tab, &analysis) {
                    (DetailTab::Analysis, Some(a)) => render_analysis(snapshot, detail, a, cx).into_any_element(),
                    (DetailTab::Analysis, None) => div().text_color(tk.text_secondary).child("Không tìm thấy người chơi này trong dữ liệu trận.").into_any_element(),
                    _ => self.render_lobby(snapshot, m, detail, analysis.as_deref(), cx).into_any_element(),
                }
            }
        };
        div().p(px(crate::ui::ui_modal::MODAL_PAD_X)).child(body).into_any_element()
    }
}

/// Icon + colour of a note's marker.
fn note_style(tone: NoteTone, cx: &App) -> (&'static str, Hsla) {
    let tk = tokens(cx);
    match tone {
        NoteTone::Good => ("check", tk.success),
        NoteTone::Info => ("info", tk.accent_text),
        NoteTone::Warn => ("alert-circle", tk.warning),
        NoteTone::Bad => ("x", tk.danger),
    }
}

/// One number of the "me vs lobby" row: label, value, muted comparison.
pub(crate) fn stat_tile(label: &str, value: String, sub: String, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_1()
        .min_w(px(120.))
        .gap(px(2.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(radius::MD))
        .bg(tk.fill_secondary)
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
        .child(div().text_size(px(text_size::headline() + 4.)).font_weight(FontWeight::BOLD).child(value))
        .child(div().h(px(14.)).text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(sub))
}

/// "Phân tích" tab: numbers row, then "Nhận xét" (left) next to "Đội hình meta" + "Trang bị tướng
/// chủ lực" (right); the columns stack when narrow.
fn render_analysis(snapshot: &MetaSnapshot, detail: &MatchDetail, a: &MatchAnalysis, cx: &App) -> Div {
    let tk = tokens(cx);
    let p = &detail.players[a.me];
    let row = a.my_row();
    let lobby = detail.players.len();
    let numbers = h_flex()
        .flex_wrap()
        .gap(px(8.))
        .child(stat_tile("Cấp cuối trận", p.level.to_string(), format!("TB phòng {:.1}", a.level_avg), cx))
        .child(stat_tile("Sức mạnh đội hình", format!("#{}/{lobby}", row.board_rank), format!("Giá trị {}", row.board_value), cx))
        .child(stat_tile("Số đồ", row.items.to_string(), format!("TB phòng {:.1}", a.items_avg), cx))
        .child(stat_tile("Vòng cuối", round_label(p.last_round), format!("Phút {}", p.time_eliminated_s / 60), cx))
        .child(stat_tile("Vàng còn lại", p.gold_left.to_string(), if p.players_eliminated > 0 { format!("Hạ {} người", p.players_eliminated) } else { String::new() }, cx));
    let notes = ui_card(cx).flex_1().min_w(px(340.)).child(section_title("Nhận xét", Some(format!("{} ghi chú", a.notes.len()).into()), cx)).child(
        v_flex().gap(px(8.)).children(a.notes.iter().map(|n| {
            let (icon, color) = note_style(n.tone, cx);
            h_flex()
                .items_start()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .mt(px(1.))
                        .size(px(18.))
                        .items_center()
                        .justify_center()
                        .rounded(px(9.))
                        .bg(tk.fill_secondary)
                        .text_color(color)
                        .child(button_icon(icon, 11.)),
                )
                .child(div().flex_1().min_w_0().text_size(px(text_size::caption())).line_height(px(text_size::caption() + 7.)).child(n.text.clone()))
        })),
    );
    let comp = row.comp.and_then(|c| snapshot.comps.get(c)).map(|mc| {
        let missing = if a.missing_units.is_empty() {
            div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Đủ tướng so với bản chuẩn.").into_any_element()
        } else {
            h_flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Còn thiếu"))
                .children(a.missing_units.iter().enumerate().map(|(i, u)| game_icon_card(snapshot, IconKind::Champion, u, 30., &format!("pm-miss-{i}"), cx)))
                .into_any_element()
        };
        ui_card(cx)
            .child(section_title("Đội hình meta", None, cx))
            .child(link("pm-comp-link", NavTarget::Comp(mc.id.clone()), div().font_weight(FontWeight::SEMIBOLD).child(mc.title.clone())))
            .child(missing)
    });
    let carries = (!a.carries.is_empty()).then(|| {
        const UNIT_W: f32 = 36.;
        const ITEMS_W: f32 = 3. * 24. + 4.;
        let head = |text: &str, w: Option<f32>| {
            div().when_some(w, |d, w| d.w(px(w)).flex_none()).text_size(px(text_size::micro())).text_color(tk.text_secondary).child(text.to_string())
        };
        let header = h_flex().gap(px(10.)).child(head("Tướng", Some(UNIT_W))).child(head("Đã lên", Some(ITEMS_W))).child(div().w(px(13.))).child(head("Hay dùng", Some(ITEMS_W))).child(head("Trùng", None));
        ui_card(cx).child(section_title("Trang bị tướng chủ lực", None, cx)).child(header).children(a.carries.iter().enumerate().map(|(ci, c)| {
            let icons = |items: &[String], tag: &str| {
                h_flex().w(px(ITEMS_W)).flex_none().gap(px(2.)).children(items.iter().enumerate().map(|(i, item)| game_icon_card(snapshot, IconKind::Item, item, 24., &format!("pm-{tag}-{ci}-{i}"), cx)))
            };
            let tone = if c.shared >= 2 { tk.success } else if c.shared == 1 { tk.warning } else { tk.danger };
            h_flex()
                .items_center()
                .gap(px(10.))
                .child(div().w(px(UNIT_W)).flex_none().child(game_icon_card(snapshot, IconKind::Champion, &c.unit, 32., &format!("pm-carry-{ci}"), cx)))
                .child(icons(&c.items, "had"))
                .child(div().flex_none().text_color(tk.text_tertiary).child(button_icon("arrow-right", 13.)))
                .child(icons(&c.popular, "pop"))
                // No popular-item data for this champion → nothing to compare.
                .when(!c.popular.is_empty(), |d| {
                    d.child(
                        div()
                            .flex_none()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(radius::MD))
                            .bg(tk.fill_secondary)
                            .text_color(tone)
                            .text_size(px(text_size::micro()))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{}/{}", c.shared, c.popular.len())),
                    )
                })
        }))
    });
    let side = v_flex().flex_1().min_w(px(320.)).gap(px(12.)).children(comp).children(carries);
    v_flex().gap(px(12.)).child(numbers).child(h_flex().flex_wrap().items_start().gap(px(12.)).child(notes).child(side))
}
