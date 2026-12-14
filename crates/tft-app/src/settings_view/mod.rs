//! "Cài đặt": the app's one settings window, opened from the gear in the top bar (and from the AI
//! panel). Left, the sections; right, the active one:
//! - Giao diện: theme (tối / sáng) and font size (`design_tokens::text_size::SCALES`), applied live.
//! - Tài khoản của anh: own Riot ID + server (whose history "Lịch sử của anh" shows, who "anh" is
//!   for the AI assistant).
//! - Trợ lý AI: OpenAI-compatible Base URL, model, API key (moved here from the chat panel).
//! - Phím tắt: the two rebindable global hotkeys (`hotkey_section`), then every other shortcut
//!   for reference.
//! - Dữ liệu: where the app keeps its files, the Start menu shortcut (`start_menu_row`), updates.
//! The owner (`AppRoot`) draws the scrim and applies what the events ask for.

mod hotkey_section;
mod sections;
mod start_menu_row;

use crate::comp_view_parts::new_search_input;
use crate::hotkey_binding::{HotkeyAction, HotkeyPrefs};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, button_icon, ui_icon_button};
use gpui_kit::component::input::InputState;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::llm_provider_settings::{LlmSettings, load_llm_settings, save_llm_settings};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsSection {
    Appearance,
    Account,
    Ai,
    Shortcuts,
    Data,
}

impl SettingsSection {
    const ALL: [SettingsSection; 5] = [SettingsSection::Appearance, SettingsSection::Account, SettingsSection::Ai, SettingsSection::Shortcuts, SettingsSection::Data];

    /// Dev aid: `TFT_OPEN_SETTINGS=<section>`.
    pub fn from_dev_env() -> Option<SettingsSection> {
        Some(match std::env::var("TFT_OPEN_SETTINGS").ok()?.as_str() {
            "appearance" => SettingsSection::Appearance,
            "account" => SettingsSection::Account,
            "ai" => SettingsSection::Ai,
            "shortcuts" => SettingsSection::Shortcuts,
            "data" => SettingsSection::Data,
            _ => return None,
        })
    }

    fn label(self) -> &'static str {
        match self {
            SettingsSection::Appearance => "Giao diện",
            SettingsSection::Account => "Tài khoản của anh",
            SettingsSection::Ai => "Trợ lý AI",
            SettingsSection::Shortcuts => "Phím tắt",
            SettingsSection::Data => "Dữ liệu",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            SettingsSection::Appearance => "sun",
            SettingsSection::Account => "user",
            SettingsSection::Ai => "sparkles",
            SettingsSection::Shortcuts => "key",
            SettingsSection::Data => "folder",
        }
    }
}

/// What `AppRoot` must apply.
pub enum SettingsEvent {
    Close,
    SetDark(bool),
    SetFontScale(f32),
    /// Saved account / AI settings (the chat panel reloads them).
    Saved(LlmSettings),
    /// Dữ liệu > "Tự kiểm tra bản cập nhật".
    SetAutoUpdate(bool),
    /// Dữ liệu > "Kiểm tra ngay" (the result comes back through `set_update_note`).
    CheckUpdateNow,
    /// Dữ liệu > "Có lối tắt trong Start Menu" (the result comes back through `set_start_menu_state`).
    SetStartMenu(bool),
    /// Phím tắt: a global hotkey changed (already applied; the owner remembers it).
    SetHotkeys(HotkeyPrefs),
}

impl EventEmitter<SettingsEvent> for SettingsView {}

pub struct SettingsView {
    section: SettingsSection,
    focus: FocusHandle,
    /// Mirrors of the live values, refreshed by `open`.
    dark: bool,
    font_scale: f32,
    riot_input: Entity<InputState>,
    region: String,
    base_url_input: Entity<InputState>,
    model_input: Entity<InputState>,
    key_input: Entity<InputState>,
    /// Result of the last save: (text, ok).
    note: Option<(SharedString, bool)>,
    /// "Tự kiểm tra bản cập nhật" (mirror of `UpdateState::auto_check`).
    auto_update: bool,
    /// Result of the last "Kiểm tra ngay": (text, ok).
    update_note: Option<(SharedString, bool)>,
    /// The Start menu shortcut exists, and why the last change failed (`start_menu_row`).
    start_menu: bool,
    start_menu_error: Option<SharedString>,
    /// Global hotkeys (`hotkey_section`): mirror of the prefs, refreshed by `open`.
    hotkeys: HotkeyPrefs,
    /// Per action: Windows refused the combination (another program owns it).
    hotkey_failed: [bool; 2],
    /// "Đổi" pressed: the action waiting for its new combination + the keystroke interceptor.
    hotkey_capture: Option<(HotkeyAction, Subscription)>,
    /// Why the last change of that action was refused.
    hotkey_note: Option<(HotkeyAction, SharedString)>,
}

impl SettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let key_input = cx.new(|cx| InputState::new(window, cx).placeholder("API key (để trống nếu chạy LLM local)").masked(true));
        Self {
            section: SettingsSection::Appearance,
            focus: cx.focus_handle(),
            dark: true,
            font_scale: 1.,
            riot_input: new_search_input("Tên#TAG", window, cx),
            region: String::new(),
            base_url_input: new_search_input("https://api.openai.com/v1", window, cx),
            model_input: new_search_input("gpt-4.1 / claude-sonnet-5-5 / deepseek-chat ...", window, cx),
            key_input,
            note: None,
            auto_update: true,
            update_note: None,
            start_menu: false,
            start_menu_error: None,
            hotkeys: HotkeyPrefs::default(),
            hotkey_failed: [false; 2],
            hotkey_capture: None,
            hotkey_note: None,
        }
    }

    /// Shows `section` with the current values (settings file re-read, so edits made elsewhere show).
    pub fn open(&mut self, section: SettingsSection, dark: bool, font_scale: f32, hotkeys: HotkeyPrefs, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_hotkey_capture(cx);
        self.hotkeys = hotkeys;
        let s = load_llm_settings();
        self.riot_input.update(cx, |i, cx| i.set_value(s.owner_riot_id.clone(), window, cx));
        self.base_url_input.update(cx, |i, cx| i.set_value(s.base_url.clone(), window, cx));
        self.model_input.update(cx, |i, cx| i.set_value(s.model.clone(), window, cx));
        self.key_input.update(cx, |i, cx| i.set_value(s.api_key.clone(), window, cx));
        self.region = if s.owner_region.is_empty() { tft_core::owner_player::owner_player().map(|(r, _)| r).unwrap_or_default() } else { s.owner_region };
        self.section = section;
        self.dark = dark;
        self.font_scale = font_scale;
        self.note = None;
        self.auto_update = tft_core::app_update_check::UpdateState::load().auto_check;
        self.update_note = None;
        self.start_menu = crate::start_menu_shortcut::exists();
        self.start_menu_error = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Shows the outcome of "Kiểm tra ngay" (`None` while checking).
    pub fn set_update_note(&mut self, note: Option<(SharedString, bool)>, cx: &mut Context<Self>) {
        self.update_note = note;
        cx.notify();
    }

    /// Writes the account + AI fields (one settings file holds both).
    fn save(&mut self, cx: &mut Context<Self>) {
        let read = |input: &Entity<InputState>, cx: &App| input.read(cx).value().trim().to_string();
        let settings = LlmSettings {
            base_url: read(&self.base_url_input, cx),
            model: read(&self.model_input, cx),
            api_key: read(&self.key_input, cx),
            owner_riot_id: read(&self.riot_input, cx),
            owner_region: self.region.clone(),
        };
        self.note = Some(match save_llm_settings(&settings) {
            Ok(()) => {
                cx.emit(SettingsEvent::Saved(settings));
                ("Đã lưu.".into(), true)
            }
            Err(err) => (format!("Không lưu được: {err:#}").into(), false),
        });
        cx.notify();
    }

    fn nav(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex().flex_none().w(px(190.)).h_full().gap(px(2.)).p(px(10.)).border_r_1().border_color(tk.border).children(SettingsSection::ALL.into_iter().map(|s| {
            let active = s == self.section;
            h_flex()
                .id(SharedString::from(format!("settings-nav-{s:?}")))
                .h(px(32.))
                .px(px(10.))
                .gap(px(8.))
                .items_center()
                .rounded(px(radius::MD))
                .cursor_pointer()
                .when(active, |d| d.bg(tk.fill_secondary).text_color(tk.text).font_weight(FontWeight::SEMIBOLD))
                .when(!active, |d| d.text_color(tk.text_secondary).hover(|h| h.bg(tk.hover).text_color(tk.text)))
                .child(button_icon(s.icon(), 15.))
                .child(s.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.section = s;
                    this.note = None;
                    this.cancel_hotkey_capture(cx);
                }))
        }))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let header = h_flex()
            .flex_none()
            .h(px(48.))
            .px(px(16.))
            .items_center()
            .border_b_1()
            .border_color(tk.border)
            .child(div().flex_1().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child("Cài đặt"))
            .child(ui_icon_button("settings-close", "close", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close))));
        let body = match self.section {
            SettingsSection::Appearance => self.appearance(cx),
            SettingsSection::Account => self.account(cx),
            SettingsSection::Ai => self.ai(cx),
            SettingsSection::Shortcuts => self.shortcuts(cx),
            SettingsSection::Data => self.data(cx),
        };
        v_flex()
            .id("settings-panel")
            .track_focus(&self.focus)
            .w(px(780.))
            .max_w(relative(0.94))
            .h(px(560.))
            .max_h(relative(0.9))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .text_color(tk.text)
            .shadow_lg()
            // Presses inside never count as a scrim click.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.nav(cx))
                    .child(v_flex().id("settings-body").flex_1().min_w_0().h_full().overflow_y_scroll().p(px(20.)).gap(px(18.)).child(body)),
            )
    }
}
