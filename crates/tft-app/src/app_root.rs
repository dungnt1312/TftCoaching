//! Root view: header over (sidebar | active page). Owns the meta snapshot: shows the disk cache at
//! once, refetches from MetaTFT when it is missing/stale, on "Làm mới" or when the rank/day filter
//! changes, then fetches missing icons in the background. Also owns the alt-tab conveniences:
//! remembered UI state (`ui_prefs`), navigation requests (`app_navigation::navigate`), keyboard
//! shortcuts (`app_shortcuts`), quick search, pin on top, Alt+Q show/hide.

use crate::app_navigation::{Page, render_sidebar};
use crate::app_root_panel_resize::PanelEdge;
use crate::app_screens::AppScreens;
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::IconStore;
use crate::stats_filter_bar::render_filter_bar;
use crate::ui::ui_layout::{PAGE_HEADER_GAP, page_header};
use crate::ui_prefs::UiPrefs;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;
use std::rc::Rc;
use tft_core::icon_cache::{IconKind, all_icons, download_missing, icon_path};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::{meta_cache_store, metatft_client};

pub struct AppRoot {
    pub(crate) page: Page,
    pub(crate) filter: StatsFilter,
    /// Games per queue / known patches (None until the first fetch finishes).
    games: Option<Rc<tft_core::metatft_games_summary::GamesSummary>>,
    pub(crate) snapshot: Option<Rc<MetaSnapshot>>,
    pub(crate) refreshing: bool,
    pub(crate) icons_downloading: bool,
    pub(crate) error: Option<String>,
    pub(crate) screens: AppScreens,
    /// Pending filter change; replacing it cancels the previous one (debounce).
    filter_debounce: Option<Task<()>>,
    /// Bumped per icon load; results of an older load are ignored.
    icon_generation: u64,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) pinned: bool,
    pub(crate) prefs: UiPrefs,
    /// Root focus so shortcuts work even when nothing else is focused.
    pub(crate) focus: FocusHandle,
    /// Wraps the AI chat panel: while it has the keyboard, an open page modal must not take it back.
    pub(crate) chat_focus: FocusHandle,
    pub(crate) quick_search: crate::app_quick_search::QuickSearch,
    /// Previous pages for Alt+Left / mouse Back.
    pub(crate) history: Vec<Page>,
    /// Rank/day filter chips expanded (collapsed to one summary chip otherwise).
    pub(crate) filter_open: bool,
    /// Pinned comps + the Alt+W mini window (`app_root_pinned`).
    pub(crate) pinned_comps: crate::app_root_pinned::PinnedSupport,
    /// "Triển khai đội hình" modal, opened for every `NavTarget::Comp` over the current page.
    pub(crate) playbook: crate::comp_playbook_modal::PlaybookHost,
    /// "Cài đặt" window (gear in the header) and whether it is shown.
    pub(crate) settings: Entity<crate::settings_view::SettingsView>,
    pub(crate) settings_open: bool,
    /// "Xếp đội hình" modal shown (`app_root_builder_modal`).
    pub(crate) builder_open: bool,
    /// Self-update check / banner / download (`app_update_ui`).
    pub(crate) update: crate::app_update_ui::AppUpdate,
    /// A match is running: launcher instead of the big window (`in_game_mode`).
    pub(crate) in_game: crate::in_game_mode::InGameMode,
}

impl AppRoot {
    pub fn new(bridge_rx: Option<async_channel::Receiver<serde_json::Value>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let screens = AppScreens::new(window, cx);
        let cached = meta_cache_store::load_cached();
        let filter = cached.as_ref().map(|s| s.filter.clone()).unwrap_or_default();
        let prefs = UiPrefs::load();
        crate::design_tokens::text_size::set_font_scale(prefs.font_scale.unwrap_or(1.));
        crate::pinned_comps_window::set_overlay_scale(prefs.overlay_scale.unwrap_or(1.), cx);
        let settings = Self::create_settings(window, cx);
        // `TFT_START_TAB` (dev/screenshots) wins over the remembered page.
        let page = std::env::var("TFT_START_TAB")
            .ok()
            .or(prefs.page.clone())
            .and_then(|k| Page::from_key(&k))
            .unwrap_or(Page::Comps);
        let pinned_comps = crate::app_root_pinned::PinnedSupport::new(prefs.pinned_comps.clone(), window, cx);
        let playbook = crate::comp_playbook_modal::PlaybookHost::new(window, cx);
        let mut root = Self {
            page,
            filter: filter.clone(),
            games: None,
            snapshot: None,
            refreshing: false,
            icons_downloading: false,
            error: None,
            screens,
            filter_debounce: None,
            icon_generation: 0,
            sidebar_collapsed: prefs.sidebar_collapsed,
            pinned: prefs.pinned,
            prefs,
            focus: cx.focus_handle(),
            chat_focus: cx.focus_handle(),
            quick_search: Default::default(),
            history: Vec::new(),
            filter_open: false,
            pinned_comps,
            playbook,
            settings,
            settings_open: false,
            builder_open: std::env::var("TFT_OPEN_BUILDER").is_ok_and(|v| v == "1"), // dev aid (screenshots)
            update: Default::default(),
            in_game: Default::default(),
        };
        root.start_update_check(false, cx);
        if root.pinned {
            crate::window_behavior::set_always_on_top(window, true);
        }
        window.focus(&root.focus, cx);
        root.listen_navigation(window, cx);
        crate::in_game_mode::watch(window, cx);
        // Dev aid (screenshots): TFT_OPEN_SETTINGS=appearance|account|ai|shortcuts|data opens Cài đặt.
        if let Some(section) = crate::settings_view::SettingsSection::from_dev_env() {
            root.open_settings(section, window, cx);
        }
        cx.subscribe_in(&root.screens.chat, window, |root, _, _: &crate::chat_sidebar::CloseChat, window, cx| root.toggle_chat(window, cx)).detach();
        cx.subscribe_in(&root.screens.chat, window, |root, _, _: &crate::chat_sidebar::OpenAiSettings, window, cx| {
            root.open_settings(crate::settings_view::SettingsSection::Ai, window, cx)
        })
        .detach();
        let stale = cached.as_ref().is_none_or(|s| meta_cache_store::is_stale(s, &filter, metatft_client::now_ms()));
        if let Some(snapshot) = cached {
            root.install(snapshot, window, cx);
        }
        if stale {
            root.refresh(false, window, cx);
        }
        root.sync_comps_filter(cx);
        root.load_games_summary(window, cx);
        if let Some(rx) = bridge_rx {
            let live = root.screens.live.downgrade();
            cx.spawn_in(window, async move |_, cx| {
                while let Ok(message) = rx.recv().await {
                    if live.update(cx, |live, cx| live.apply_gep(&message, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        // Always set: tooltips name the bindings. Screenshot runs must not take the user's hotkeys.
        crate::global_hotkey::set_bindings(root.prefs.hotkeys.bindings());
        root.ensure_start_menu_shortcut(cx);
        if !crate::offscreen_capture_mode::enabled() {
            crate::global_hotkey::listen(window, cx);
        }
        // Closing the main window quits the app (otherwise the topmost pinned window would linger
        // with the bridge port and hotkey still taken).
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |root, cx| {
                // Remember where the window was (restored on next start): the pre-match place
                // during a match, never a minimized window's parked origin.
                if let Some(rect) = root.window_rect_for_prefs(window) {
                    root.prefs.window = Some(rect);
                    root.save_prefs();
                }
                root.remember_pinned_origin(cx);
                root.cancel_update_download();
            })
            .ok();
            cx.quit();
            true
        });
        // Dev aid for screenshots: `TFT_PALETTE_QUERY=vo cuc` opens quick search pre-filled.
        if let Ok(query) = std::env::var("TFT_PALETTE_QUERY") {
            root.open_quick_search(window, cx);
            if let Some(p) = root.quick_search.palette() {
                p.update(cx, |p, cx| p.set_query(&query, window, cx));
            }
        }
        root
    }

    fn install(&mut self, snapshot: MetaSnapshot, window: &mut Window, cx: &mut Context<Self>) {
        let snapshot = Rc::new(snapshot);
        cx.set_global(crate::game_icons::CurrentSnapshot(snapshot.clone()));
        self.screens.install(&snapshot, cx);
        self.push_snapshot_to_pinned(&snapshot, cx);
        self.snapshot = Some(snapshot.clone());
        // The open playbook follows the new meta; it closes when its comp left the meta.
        let gone = self.playbook.modal.update(cx, |m, cx| m.set_snapshot(snapshot.clone(), cx));
        if gone {
            self.close_playbook(true, window, cx);
        }
        self.load_icons(&snapshot, window, cx);
        // Dev aid (`TFT_OPEN_COMP`): once, with the first snapshot.
        static DEV_OPEN_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !DEV_OPEN_DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.open_playbook_from_env(window, cx);
        }
        cx.notify();
    }

    /// Marks the icons already on disk, then downloads the missing ones and refreshes.
    fn load_icons(&mut self, snapshot: &MetaSnapshot, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = all_icons(snapshot);
        let (tint_jobs, tinted_wanted) = crate::game_icons::tinted_augment_work(snapshot);
        let hex_stems: Vec<String> = wanted.iter().filter(|(k, _)| *k == IconKind::Champion).map(|(_, s)| s.clone()).collect();
        self.icons_downloading = true;
        self.icon_generation += 1;
        let generation = self.icon_generation;
        cx.spawn_in(window, async move |this, cx| {
            let scan = wanted.clone();
            let on_disk = cx
                .background_spawn(async move {
                    // Fresh install: icons shipped with the release (folder or embedded pack) seed the cache first.
                    tft_core::icon_seed_bundle::seed_from_bundle(&scan, crate::embedded_icon_seed::ICON_SEED_PACK);
                    scan.into_iter().filter(|(k, s)| icon_path(*k, s).exists()).collect::<HashSet<_>>()
                })
                .await;
            let complete = on_disk.len() == wanted.len();
            this.update_in(cx, |root, window, cx| {
                if root.icon_generation == generation {
                    IconStore::set_available(on_disk.clone(), cx);
                    window.refresh();
                }
            })
            .ok();
            if !complete {
                // Most visible first, refreshing after each group, so champions show within a
                // second or two instead of after all ~650 icons.
                for kind in [IconKind::Champion, IconKind::Item, IconKind::Trait, IconKind::Augment] {
                    let group: Vec<_> = wanted.iter().filter(|(k, s)| *k == kind && !on_disk.contains(&(*k, s.clone()))).cloned().collect();
                    if group.is_empty() {
                        continue;
                    }
                    let all = wanted.clone();
                    let fetched = cx
                        .background_spawn(async move {
                            download_missing(&group);
                            all.into_iter().filter(|(k, s)| icon_path(*k, s).exists()).collect::<HashSet<_>>()
                        })
                        .await;
                    this.update_in(cx, |root, window, cx| {
                        if root.icon_generation == generation {
                            IconStore::set_available(fetched, cx);
                            window.refresh();
                        }
                    })
                    .ok();
                }
            }
            // Augment icons coloured by rarity (built once; needs the plain icons on disk).
            // ...and champion portraits cut to the board hexagon (see `champion_hex_portrait`).
            let (tinted, hex_portraits) = cx
                .background_spawn(async move {
                    tft_core::augment_icon_tint::build_tinted(&tint_jobs);
                    let hex = tft_core::champion_hex_portrait::build_hex_portraits(&hex_stems);
                    (tinted_wanted.into_iter().filter(|(_, p)| p.exists()).collect::<std::collections::HashMap<_, _>>(), hex)
                })
                .await;
            this.update_in(cx, |root, window, cx| {
                if root.icon_generation == generation {
                    IconStore::set_tinted_augments(tinted, cx);
                    IconStore::set_hex_portraits(hex_portraits, cx);
                    window.refresh();
                }
            })
            .ok();
            this.update(cx, |root, cx| {
                if root.icon_generation != generation {
                    return;
                }
                root.icons_downloading = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Rebuilds the meta for the current filter off the UI thread (network only for expired
    /// cache entries, see `http_json_cache`); on failure keeps the current data and shows why.
    /// `force` = "Làm mới". If the filter changed meanwhile, the newest one is loaded right after.
    pub(crate) fn refresh(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        self.refreshing = true;
        self.error = None;
        cx.notify();
        let filter = self.filter.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let is_current_patch = filter.patch == tft_core::meta_stats_filter::PatchChoice::Current;
                    let snapshot = metatft_client::fetch_snapshot(filter, force)?;
                    // New patch of the same season: keep the outgoing one for "Biến động".
                    if is_current_patch {
                        tft_core::previous_patch_snapshot_store::remember_previous_patch(&snapshot);
                    }
                    if let Err(err) = meta_cache_store::save_cached(&snapshot) {
                        eprintln!("{err:#}");
                    }
                    anyhow::Ok(snapshot)
                })
                .await;
            this.update_in(cx, |root, window, cx| {
                root.refreshing = false;
                match result {
                    Ok(snapshot) => root.install(snapshot, window, cx),
                    Err(err) => {
                        root.error = Some(format!("{err:#}"));
                        // Keep the chips honest: show the filter the data actually belongs to.
                        if let Some(s) = &root.snapshot {
                            root.filter = s.filter.clone();
                        }
                        root.sync_comps_filter(cx);
                    }
                }
                if root.snapshot.as_ref().is_some_and(|s| s.filter != root.filter) {
                    root.refresh(false, window, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The comps page shows the data filter in its own row: keep it in step with the root's.
    fn sync_comps_filter(&self, cx: &mut Context<Self>) {
        let (filter, games) = (self.filter.clone(), self.games.clone());
        self.screens.comps.update(cx, |v, cx| v.set_data_filter(filter, games, cx));
    }

    /// Games per queue + patch list for the filter row (background, best effort).
    fn load_games_summary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_spawn(async { tft_core::metatft_games_summary::fetch_games_summary(false) }).await;
            match result {
                Ok(summary) => {
                    this.update(cx, |root, cx| {
                        root.games = Some(Rc::new(summary));
                        root.sync_comps_filter(cx);
                    })
                    .ok();
                }
                Err(err) => eprintln!("{err:#}"),
            }
        })
        .detach();
    }

    /// Rapid filter clicks collapse into one load 300 ms after the last click.
    pub(crate) fn set_filter(&mut self, filter: StatsFilter, window: &mut Window, cx: &mut Context<Self>) {
        if filter == self.filter {
            return;
        }
        self.filter = filter;
        self.sync_comps_filter(cx);
        cx.notify();
        self.filter_debounce = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
            this.update_in(cx, |root, window, cx| root.refresh(false, window, cx)).ok();
        }));
    }
}

/// Below this window width the sidebar shows icons only (docked next to the game).
const AUTO_COLLAPSE_BELOW: f32 = 1100.;

impl AppRoot {
    /// Shown instead of the pages when there is no data at all and the last load failed
    /// (otherwise pages would say "Đang tải…" forever).
    fn render_load_failed(&self, error: &str, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child("Không tải được dữ liệu MetaTFT"))
            .child(div().max_w(px(520.)).text_center().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(error.to_string()))
            .child(
                crate::ui::ui_button::ui_button("retry-load", crate::ui::ui_button::ButtonVariant::Primary, crate::ui::ui_button::ButtonSize::Md, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("refresh", 15.)).child("Thử lại")
                    .on_click(cx.listener(|root, _, window, cx| root.refresh(true, window, cx))),
            )
            .into_any_element()
    }
}

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let weak = cx.entity().downgrade();
        let select = {
            let weak = weak.clone();
            move |page: Page, window: &mut Window, cx: &mut App| {
                weak.update(cx, |root, cx| root.set_page(page, window, cx)).ok();
            }
        };
        let on_filter = {
            let weak = weak.clone();
            move |filter: StatsFilter, window: &mut Window, cx: &mut App| {
                weak.update(cx, |root, cx| root.set_filter(filter, window, cx)).ok();
            }
        };
        let on_toggle_filter = move |_: &mut Window, cx: &mut App| {
            weak.update(cx, |root, cx| {
                root.filter_open = !root.filter_open;
                cx.notify();
            })
            .ok();
        };
        let page = self.page;
        let filter_now = self.filter.clone();
        // Effective state only: a narrow window (or one sharing its width with the chat panel)
        // collapses the sidebar without changing the pref.
        let chat_w = self.chat_width(window);
        let chat_space = if self.prefs.chat_open { chat_w } else { 0. };
        let collapsed = self.sidebar_collapsed || f32::from(window.viewport_size().width) - chat_space < AUTO_COLLAPSE_BELOW;
        let sidebar = div()
            .relative()
            .flex_none()
            .h_full()
            .child(render_sidebar(page, collapsed, self.sidebar_width(), select, cx))
            .child(Self::panel_resize_handle(PanelEdge::Sidebar, cx));
        let quick_search = self.render_quick_search(cx);
        // The page's modal holds the keyboard unless the chat or a layer above it is in use.
        let layer_above = self.quick_search.palette().is_some() || self.settings_open || self.builder_open || self.playbook_open(cx);
        let modal_keeps_focus = !layer_above && !self.chat_focus.contains_focused(window, cx);
        let page_modal = self.screens.render_page_modal(page, modal_keeps_focus, window, cx);
        // The page column between the sidebar and the chat: modals and their scrim fill exactly this.
        let main_content = div().relative().flex_1().min_w_0().h_full();
        let content = match (&self.snapshot, &self.error) {
            (None, Some(error)) if !self.refreshing => self.render_load_failed(&error.clone(), cx),
            _ if page.in_explore_group() => crate::explore_group::render_explore_group(page, self.screens.view(page), cx),
            _ => self.screens.view(page),
        };
        let root = v_flex()
            .id("app-root")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(tk.canvas)
            .text_color(tk.text)
            .text_size(px(text_size::body()))
            // Relative, so lines grow with the font-size setting.
            .line_height(relative(1.38))
            .child(self.render_header(window, cx))
            .children(self.render_update_banner(cx))
            .child(
                h_flex().flex_1().min_h_0().child(sidebar).child(main_content.child(
                    v_flex()
                        .size_full()
                        .p(px(16.))
                        // App standard: one title row per page, with the data filter at its right.
                        // Pages with a richer header of their own (comps, explorer, ...) draw it themselves.
                        .when_some(page.root_subtitle().filter(|_| self.snapshot.is_some()), |d, subtitle| {
                            let header = page_header(page.label(), Some(subtitle.into()), cx).mb(px(PAGE_HEADER_GAP));
                            if page.uses_stats_filter() {
                                d.child(header.child(render_filter_bar(filter_now, self.refreshing, self.filter_open, on_filter, on_toggle_filter, cx)))
                            } else {
                                d.child(header)
                            }
                        })
                        .child(div().flex_1().min_h_0().child(content)),
                )
                // Lowest layer first. They fill the main content only, never the sidebar or the chat.
                .children(page_modal)
                .children(self.render_builder_modal(cx))
                .children(self.render_playbook(cx))
                .children(self.render_settings(cx))
                .children(quick_search))
                .when(self.prefs.chat_open, |d| {
                    d.child(
                        div()
                            .track_focus(&self.chat_focus)
                            .relative()
                            .flex_none()
                            .h_full()
                            .w(px(chat_w))
                            .child(self.screens.chat.clone())
                            .child(Self::panel_resize_handle(PanelEdge::Chat, cx)),
                    )
                }),
            )
            .children(crate::entity_hover_card::preview_cards_from_env(cx));
        let root = Self::on_panel_resize(root, cx);
        crate::app_shortcuts::on_root_actions(root, cx)
    }
}
