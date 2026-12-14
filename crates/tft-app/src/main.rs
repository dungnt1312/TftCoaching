//! TftCoaching — personal desktop helper for Teamfight Tactics, built on the Smart Studio
//! GPUI base (Lens tokens, UI primitives, caption buttons). Meta comps come from MetaTFT (cached),
//! the live board from the Overwolf bridge (`overwolf-bridge/`) posting GEP updates to localhost.
// Release builds are a GUI app (no console window); debug builds keep the console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_ready_gate;
mod app_assets;
mod app_header;
mod app_navigation;
mod app_quick_search;
mod app_root;
mod app_root_actions;
mod app_root_builder_modal;
mod app_root_panel_resize;
mod app_root_pinned;
mod app_root_settings;
mod app_screens;
mod app_update_ui;
mod embedded_icon_seed;
mod app_shortcuts;
mod single_instance_guard;
mod start_menu_shortcut;
mod chat_sidebar;
mod command_palette;
mod comp_playbook_modal;
mod comp_unit_cell;
mod comp_view_parts;
mod entity_hover_card;
mod explore_group;
mod format_helpers;
mod game_icons;
mod hex_board_shape;
mod global_hotkey;
mod hotkey_binding;
mod in_game_mode;
mod pinned_comps_state;
mod player_history_cache;
mod riot_planner_code_copy;
mod pinned_comps_window;
mod settings_view;
mod stats_filter_bar;
mod item_detail_view;
mod trait_detail_view;
mod unit_detail_view;
mod ui_prefs;
mod window_behavior;
mod window_drag_mover;
mod offscreen_capture_mode;
#[allow(dead_code)]
mod design_tokens;
mod gep_bridge_server;
mod gep_demo_messages;
mod screens;
mod shell;
#[allow(dead_code)]
mod ui;

use app_root::AppRoot;
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::*;

fn main() {
    // Self-update health probe: before the single-instance lock and any window.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--self-check") {
        app_update_ui::run_self_check();
    }
    single_instance_guard::ensure_single_instance();
    let bridge_rx = gep_bridge_server::start();
    gpui_kit::application().with_assets(app_assets::AppAssets).run(move |cx| {
        gpui_kit::init(cx);
        app_shortcuts::bind_keys(cx);
        let prefs = ui_prefs::UiPrefs::load();
        // Reopen where it was left (ignoring absurd sizes); otherwise centered 1180×820.
        let bounds = match prefs.window {
            Some([x, y, w, h]) if w >= 760. && h >= 520. => Bounds::new(point(px(x), px(y)), size(px(w), px(h))),
            _ => Bounds::centered(None, size(px(1180.), px(820.)), cx),
        };
        let remembered_dark = prefs.dark;
        // Screenshot runs (`TFT_CAPTURE=1`) stay hidden + unfocused until shown off-screen below.
        let capture = offscreen_capture_mode::enabled();
        let options = WindowOptions {
            show: !capture,
            focus: !capture,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.), px(520.))),
            titlebar: Some(TitlebarOptions { title: Some("TftCoaching".into()), appears_transparent: true, traffic_light_position: None }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            // Theme switching is off for now: always dark, ignoring the remembered / system theme.
            let dark = !design_tokens::THEME_SWITCH_ENABLED || remembered_dark.unwrap_or_else(|| matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark));
            // Dev aid (screenshots): `TFT_THEME=light|dark` forces a theme.
            // Debug builds only.
            let dark = match std::env::var("TFT_THEME").as_deref() {
                Ok("light") if cfg!(debug_assertions) => false,
                Ok("dark") if cfg!(debug_assertions) => true,
                _ => dark,
            };
            design_tokens::apply_app_theme(if dark { ThemeMode::Dark } else { ThemeMode::Light }, cx);
            let root = cx.new(|cx| AppRoot::new(bridge_rx, window, cx));
            // After a self-update: the previous exe (`<exe>.old`) is only deleted once this build
            // got as far as opening its window, so a build that crashes earlier can be rolled back by hand.
            if let Ok(exe) = std::env::current_exe() {
                tft_core::app_update_install::cleanup_after_update(&exe);
            }
            if capture {
                offscreen_capture_mode::show_offscreen(window);
            }
            root
        })
        .detach_and_log_err(cx);
    });
}
