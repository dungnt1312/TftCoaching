//! Navigation: the sidebar pages, and `navigate()` — any view can jump to a page or to one
//! comp / champion / item / trait / augment (cross-links, command palette). Requests go over a
//! small channel to `AppRoot`, which switches page and focuses the entity on it.

use crate::app_assets::AppIcon;
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Comps,
    Units,
    Items,
    Augments,
    Traits,
    Recipes,
    Player,
    /// Components the player holds → best comps ("Đồ khởi đầu").
    Starter,
    /// In-patch trends + diff vs the previous patch ("Biến động").
    MetaShift,
    /// Shop odds / roll chance / XP calculators ("Công cụ").
    Tools,
    /// Stats of any unit / item / trait combination ("Khám phá").
    Explorer,
    /// Region ladder ("Bảng xếp hạng").
    Leaderboard,
    /// Boards reaching the trait-count unlock ("Mở khóa Smeech").
    SmeechUnlock,
    /// In-match suggestions — hidden until Overwolf GEP access is available.
    Live,
}

impl Page {
    /// Pages shown in the sidebar, in order (Ctrl+1..9 then Ctrl+0 follow this order), grouped like
    /// MetaTFT's menu: Comps · Stats · Players · Tools (`section_label`). Biến động and Công cụ are
    /// tabs of Khám phá (`EXPLORE_TABS`), not entries of their own.
    pub const SIDEBAR: [Page; 11] = [
        Page::Comps,
        // Thống kê
        Page::Augments,
        Page::Units,
        Page::Explorer,
        Page::Items,
        Page::Traits,
        // Người chơi
        Page::Player,
        Page::Leaderboard,
        // Công cụ
        Page::Recipes,
        Page::Starter,
        Page::SmeechUnlock,
    ];

    /// Sidebar group heading shown above this page (the first page of each group).
    pub fn section_label(self) -> Option<&'static str> {
        match self {
            Page::Augments => Some("Thống kê"),
            Page::Player => Some("Người chơi"),
            Page::Recipes => Some("Công cụ"),
            _ => None,
        }
    }

    /// Tabs of the "Khám phá" page, in order (`explore_group.rs`).
    pub const EXPLORE_TABS: [Page; 3] = [Page::Explorer, Page::MetaShift, Page::Tools];

    /// The sidebar entry that shows this page (Khám phá for its tabs).
    pub fn sidebar_entry(self) -> Page {
        match self {
            Page::MetaShift | Page::Tools => Page::Explorer,
            other => other,
        }
    }

    pub fn in_explore_group(self) -> bool {
        Page::EXPLORE_TABS.contains(&self)
    }

    /// Tab label inside Khám phá.
    pub fn explore_tab_label(self) -> &'static str {
        match self {
            Page::MetaShift => "Biến động meta",
            Page::Tools => "Công cụ",
            _ => "Thống kê tổ hợp",
        }
    }

    /// One-line subtitle of Khám phá for this tab.
    pub fn explore_tab_hint(self) -> &'static str {
        match self {
            Page::MetaShift => "Đội hình đang lên và đang xuống trong patch",
            Page::Tools => "Xác suất roll, kinh nghiệm lên cấp và tỉ lệ shop",
            _ => "Thống kê cho mọi tổ hợp tướng, trang bị, tộc/hệ, cấp",
        }
    }

    /// Icon of the page (sidebar, palette, Khám phá tabs).
    pub fn icon_name(self) -> &'static str {
        self.icon()
    }

    /// "Ctrl+1".."Ctrl+9", "Ctrl+0" for the 10th sidebar entry, none after that.
    pub fn shortcut_label(sidebar_index: usize) -> Option<String> {
        match sidebar_index {
            0..=8 => Some(format!("Ctrl+{}", sidebar_index + 1)),
            9 => Some("Ctrl+0".into()),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Page::Comps => "Đội hình",
            Page::Units => "Tướng",
            Page::Items => "Trang bị",
            Page::Augments => "Lõi",
            Page::Traits => "Tộc / Hệ",
            Page::Recipes => "Ghép đồ",
            Page::Player => "Lịch sử đấu",
            Page::Starter => "Đồ khởi đầu",
            Page::MetaShift => "Biến động",
            Page::Tools => "Công cụ",
            Page::Explorer => "Khám phá",
            Page::Leaderboard => "Bảng xếp hạng",
            Page::SmeechUnlock => "Mở khóa Smeech",
            Page::Live => "Trong trận",
        }
    }

    /// Embedded TFT game art (`assets/icons/tft/*.png`, from CommunityDragon / MetaTFT) drawn in the
    /// sidebar instead of the line icon. `None` for pages that are not sidebar entries.
    pub fn tft_art(self) -> Option<&'static str> {
        Some(match self {
            Page::Comps => "icons/tft/comps.png",
            Page::Augments => "icons/tft/augments.png",
            Page::Units => "icons/tft/units.png",
            Page::Explorer => "icons/tft/explorer.png",
            Page::Items => "icons/tft/items.png",
            Page::Traits => "icons/tft/traits.png",
            Page::Player => "icons/tft/player.png",
            Page::Leaderboard => "icons/tft/leaderboard.png",
            Page::Recipes => "icons/tft/recipes.png",
            Page::Starter => "icons/tft/starter.png",
            Page::SmeechUnlock => "icons/tft/smeech.png",
            Page::MetaShift | Page::Tools | Page::Live => return None,
        })
    }

    fn icon(self) -> &'static str {
        match self {
            Page::Comps => "layers",
            Page::Units => "users",
            Page::Items => "assortment",
            Page::Augments => "sparkles",
            Page::Traits => "chart",
            Page::Recipes => "columns",
            Page::Player => "clock",
            Page::Starter => "gift",
            Page::MetaShift => "activity",
            Page::Tools => "calculator",
            Page::Explorer => "search",
            Page::Leaderboard => "list",
            Page::SmeechUnlock => "lock",
            Page::Live => "activity",
        }
    }

    /// Pages whose numbers depend on the rank / days filter.
    /// One-line subtitle of the page's standard title row, drawn by the root (`ui_layout::page_header`).
    /// `None` = the page draws its own header (stat box, dynamic counts, ...).
    pub fn root_subtitle(self) -> Option<&'static str> {
        Some(match self {
            Page::Comps | Page::Explorer | Page::MetaShift | Page::Tools | Page::Leaderboard | Page::SmeechUnlock => return None,
            Page::Units => "Thống kê từng tướng theo bộ lọc dữ liệu · bấm một tướng để xem chi tiết",
            Page::Items => "Thống kê trang bị theo bộ lọc dữ liệu · bấm một món để xem chi tiết",
            Page::Augments => "Bậc lõi theo MetaTFT · chỉ để tra cứu ngoài trận",
            Page::Traits => "Thống kê theo từng mốc tộc / hệ",
            Page::Recipes => "Bảng ghép đồ từ các mảnh",
            Page::Player => "Tra Riot ID để xem các trận gần đây, biến động ĐNG và thống kê",
            Page::Starter => "Chọn mảnh đồ đang có để xem đội hình hợp nhất",
            Page::Live => "Gợi ý đội hình theo bàn cờ hiện tại",
        })
    }

    pub fn uses_stats_filter(self) -> bool {
        matches!(self, Page::Comps | Page::Units | Page::Items | Page::Traits)
    }

    /// Stable name for prefs / env (`comps`, `units`, ...).
    pub fn key(self) -> String {
        format!("{self:?}").to_lowercase()
    }

    pub fn from_key(key: &str) -> Option<Page> {
        let key = key.trim().to_lowercase();
        // Khám phá tabs are pages too (remembered page, TFT_START_TAB).
        [Page::SIDEBAR.as_slice(), &[Page::MetaShift, Page::Tools, Page::Live]].concat().into_iter().find(|p| p.key() == key)
    }
}

/// Where a click / palette choice wants to go.
#[derive(Clone, Debug, PartialEq)]
pub enum NavTarget {
    Page(Page),
    /// Opens the comp's "Triển khai" game plan (modal over the current page).
    Comp(String),
    /// Selects the comp in the "Đội hình" page list (no modal).
    CompOnPage(String),
    /// "Người chơi" page looking up this Riot ID on this server (leaderboard rows, lobby names).
    Player { region: String, riot_id: String },
    /// Opens the AI chat panel with this prepared prompt in its input, not sent ("Hỏi AI phân tích trận").
    AskAi(String),
    /// Opens the team builder ("Xếp đội hình") as a modal over the current page.
    OpenBuilder,
    /// Opens Cài đặt on "Tài khoản" (the owner's Riot ID), e.g. from the player search hint.
    OpenAccountSettings,
    /// Changes the global stats filter (queue / patch / days / rank) from the comps filter row.
    SetStatsFilter(tft_core::meta_stats_filter::StatsFilter),
    /// Unit / item / trait / augment shown on its own page instead of the detail modal
    /// ("Xem trên trang ..." in the modal).
    OnPage(Box<NavTarget>),
    /// "Đội hình" page with this quick filter applied ("Đội hình dùng tướng này").
    CompsFiltered(tft_core::comp_quick_filter::CompQuickFilter),
    Unit(String),
    Item(String),
    Trait(String),
    Augment(String),
}

/// Sender half of the navigation channel (GPUI global installed by `AppRoot`).
pub struct NavBus(pub async_channel::Sender<NavTarget>);

impl Global for NavBus {}

/// Requests navigation from anywhere (no-op before `AppRoot` installed the bus).
pub fn navigate(target: NavTarget, cx: &App) {
    if let Some(bus) = cx.try_global::<NavBus>() {
        let _ = bus.0.try_send(target);
    }
}

/// Collapsed sidebar width (icons with tooltips).
pub const SIDEBAR_COLLAPSED_PX: f32 = 56.;

/// Sidebar: full (`width` px, drag-resizable by the root; icon + label + shortcut) or collapsed
/// (56px, icons with tooltips).
pub fn render_sidebar(active: Page, collapsed: bool, width: f32, on_select: impl Fn(Page, &mut Window, &mut App) + Clone + 'static, cx: &App) -> impl IntoElement {
    let tk = tokens(cx);
    v_flex()
        .w(px(if collapsed { SIDEBAR_COLLAPSED_PX } else { width }))
        .flex_none()
        .h_full()
        .gap(px(2.))
        .p(px(8.))
        .border_r_1()
        .border_color(tk.border)
        .bg(tk.surface)
        .children(Page::SIDEBAR.into_iter().enumerate().map(move |(i, page)| {
            let selected = page == active.sidebar_entry();
            let on_select = on_select.clone();
            let shortcut = Page::shortcut_label(i);
            let tip: SharedString = match &shortcut {
                Some(keys) => format!("{} ({keys})", page.label()),
                None => page.label().to_string(),
            }
            .into();
            let heading = page.section_label().map(|label| {
                // Collapsed: a thin divider instead of the label.
                if collapsed {
                    div().mx(px(8.)).my(px(6.)).h(px(1.)).bg(tk.border)
                } else {
                    div()
                        .pt(px(10.))
                        .pb(px(2.))
                        .px(px(10.))
                        .text_size(px(text_size::micro()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tk.text_tertiary)
                        .child(label.to_uppercase())
                }
            });
            let item = div()
                .id(page.label())
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(34.))
                .px(px(if collapsed { 0. } else { 10. }))
                .when(collapsed, |d| d.justify_center())
                .rounded(px(radius::MD))
                .cursor_pointer()
                .text_size(px(text_size::body()))
                .text_color(if selected { tk.text } else { tk.text_secondary })
                .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .bg(if selected { tk.selected } else { transparent_black() })
                .hover(|s| s.bg(tk.hover).text_color(tk.text))
                .child(match page.tft_art() {
                    // Game art: full colour when selected / hovered, slightly dimmed otherwise.
                    Some(art) => div()
                        .flex_none()
                        .size(px(22.))
                        .rounded(px(4.))
                        .overflow_hidden()
                        .opacity(if selected { 1. } else { 0.82 })
                        .child(img(art).size_full().object_fit(ObjectFit::Contain))
                        .into_any_element(),
                    None => Icon::from(AppIcon(page.icon())).size(px(18.)).into_any_element(),
                })
                .when(!collapsed, |d| {
                    d.child(div().flex_1().child(page.label()))
                        .children(shortcut.map(|keys| div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(keys)))
                })
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                .on_click(move |_, window, cx| on_select(page, window, cx));
            v_flex().gap(px(2.)).children(heading).child(item)
        }))
}
