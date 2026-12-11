//! UI state remembered between runs (`%APPDATA%\TftCoaching\ui-prefs.json`): last page, theme,
//! sidebar collapsed, always-on-top pin and the window's position/size — so alt-tabbing back
//! after a restart lands exactly where the owner left off.

use serde::{Deserialize, Serialize};
use tft_core::meta_cache_store::cache_dir;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    /// `Page::key()` of the last page.
    pub page: Option<String>,
    /// `None` = follow the system theme.
    pub dark: Option<bool>,
    pub sidebar_collapsed: bool,
    pub pinned: bool,
    /// Window origin + size in logical pixels: [x, y, width, height].
    pub window: Option<[f32; 4]>,
    /// Comp ids shown in the Alt+W mini window, oldest first.
    pub pinned_comps: Vec<String>,
    /// Mini window origin in logical pixels: [x, y].
    pub pinned_window_origin: Option<[f32; 2]>,
    /// AI chat panel shown on the right (Ctrl+L).
    pub chat_open: bool,
    /// Dragged widths in logical pixels (`None` = default).
    pub sidebar_width: Option<f32>,
    pub chat_width: Option<f32>,
    /// Cài đặt > Cỡ chữ (`text_size::SCALES`); `None` = 1.0.
    pub font_scale: Option<f32>,
    /// In-game launcher origin in logical pixels: [x, y] (`in_game_mode`).
    pub launcher_origin: Option<[f32; 2]>,
    /// The app shown over the game: [left, top, right, bottom] in physical screen pixels.
    pub in_game_app_rect: Option<[i32; 4]>,
}

fn prefs_file() -> std::path::PathBuf {
    cache_dir().join("ui-prefs.json")
}

impl UiPrefs {
    pub fn load() -> UiPrefs {
        std::fs::read(prefs_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Best effort; a failed write only loses the remembered layout.
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(cache_dir());
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(prefs_file(), bytes);
        }
    }
}
