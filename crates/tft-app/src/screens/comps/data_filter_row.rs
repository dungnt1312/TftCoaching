//! MetaTFT-style data filters inside the comps filter row: compact dropdown chips Chế độ (queue),
//! Patch, Số ngày (1-7) and Rank (MetaTFT's checkbox list: any set of ranks, the menu stays open;
//! hidden for Double Up, which has no ranks). Every choice shows its game count (from the `games`
//! summary). They edit the SAME global `StatsFilter` as the shell chip of the other pages: a pick
//! sends `NavTarget::SetStatsFilter` to the root, which refetches (debounced, 300 ms) and pushes the
//! filter back through `CompsScreen::set_data_filter`.

use super::filter_chip_widgets::chip_with_icon;
use super::page_header::thousands;
use crate::app_navigation::{NavTarget, navigate};
use crate::design_tokens::{radius, text_size, tokens};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_stats_filter::{PatchChoice, Queue, Rank, StatsFilter};
use tft_core::metatft_games_summary::{GamesQuery, GamesSummary};
use tft_core::rank_emblem_cache::{EmblemSize, download_emblems, emblem_file};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DataMenu {
    Queue,
    Patch,
    Days,
    Rank,
}

impl DataMenu {
    /// Dev hook value of `TFT_COMPS_MENU`.
    pub fn from_key(key: &str) -> Option<DataMenu> {
        match key.trim().to_lowercase().as_str() {
            "queue" => Some(DataMenu::Queue),
            "patch" => Some(DataMenu::Patch),
            "days" => Some(DataMenu::Days),
            "rank" => Some(DataMenu::Rank),
            _ => None,
        }
    }
}

/// One menu entry: label, game count, optional rank emblem, whether it is the current value, the
/// filter it selects. `multi` = a checkbox row (Rank): toggling keeps the menu open.
struct MenuItem {
    label: String,
    count: Option<u64>,
    emblem: Option<&'static str>,
    selected: bool,
    multi: bool,
    next: StatsFilter,
}

impl MenuItem {
    fn single(label: String, count: Option<u64>, selected: bool, next: StatsFilter) -> MenuItem {
        MenuItem { label, count, emblem: None, selected, multi: false, next }
    }
}

fn emblem(tier: &'static str, size: f32) -> Option<Div> {
    emblem_file(tier, EmblemSize::Small).map(|path| div().flex_none().size(px(size)).child(img(path).size_full().object_fit(ObjectFit::Contain)))
}

impl CompsScreen {
    /// The root pushed a new filter (or the games summary arrived).
    pub fn set_data_filter(&mut self, filter: StatsFilter, games: Option<Rc<GamesSummary>>, cx: &mut Context<Self>) {
        self.data_filter = filter;
        self.games = games;
        cx.notify();
    }

    /// Rank emblems for the Rank chip: fetched once in the background (cached on disk).
    pub(crate) fn download_rank_emblems(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let added = cx.background_spawn(async { Rank::ALL.into_iter().filter_map(Rank::emblem).map(download_emblems).sum::<usize>() }).await;
            if added > 0 {
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }

    fn pick_data_filter(&mut self, next: StatsFilter, keep_open: bool, cx: &mut Context<Self>) {
        if !keep_open {
            self.data_menu = None;
        }
        if next != self.data_filter {
            self.data_filter = next.clone();
            navigate(NavTarget::SetStatsFilter(next), cx);
        }
        cx.notify();
    }

    /// Name of the newest patch ("19.1c"): the games list when known, else the snapshot's.
    fn current_patch_name(&self) -> String {
        self.games.as_ref().and_then(|g| g.patches.first().cloned()).or_else(|| self.snapshot.as_ref().map(|s| s.patch.clone())).unwrap_or_default()
    }

    /// Patch name the counts use: the chosen one, or the newest for "Hiện tại".
    fn counted_patch(&self) -> String {
        match &self.data_filter.patch {
            PatchChoice::Current => self.current_patch_name(),
            PatchChoice::Specific(p) => p.clone(),
        }
    }

    /// Games for one menu choice, like MetaTFT's menus: patches over the last 7 days, days for the
    /// chosen patch, ranks for the chosen patch + days (None until the summary has loaded).
    fn games_for(&self, q: GamesQuery) -> Option<u64> {
        self.games.as_ref().filter(|g| !g.rows.is_empty()).map(|g| g.count(GamesQuery { queue: Some(self.data_filter.queue.id()), ..q }))
    }

    fn menu_items(&self, menu: DataMenu) -> Vec<MenuItem> {
        let f = &self.data_filter;
        let patch = self.counted_patch();
        match menu {
            DataMenu::Queue => Queue::ALL
                .into_iter()
                .map(|q| MenuItem::single(q.label().to_string(), self.games.as_ref().and_then(|g| g.games(q)), f.queue == q, StatsFilter { queue: q, ..f.clone() }))
                .collect(),
            DataMenu::Patch => {
                let current = self.current_patch_name();
                let count = |p: &str| self.games_for(GamesQuery { patch: Some(p), ..Default::default() });
                let mut items = vec![MenuItem::single(
                    format!("Hiện tại {current}").trim().to_string(),
                    count(&current),
                    f.patch == PatchChoice::Current,
                    StatsFilter { patch: PatchChoice::Current, ..f.clone() },
                )];
                // The newest known patch IS "Hiện tại"; the rest are earlier ones.
                for name in self.games.iter().flat_map(|g| g.patches.iter().skip(1)) {
                    let choice = PatchChoice::Specific(name.clone());
                    items.push(MenuItem::single(name.clone(), count(name), f.patch == choice, StatsFilter { patch: choice, ..f.clone() }));
                }
                items
            }
            DataMenu::Days => StatsFilter::DAY_CHOICES
                .into_iter()
                .map(|d| {
                    let label = if d == 1 { "1 ngày gần nhất".to_string() } else { format!("{d} ngày gần nhất") };
                    MenuItem::single(label, self.games_for(GamesQuery { patch: Some(&patch), days: Some(d), ..Default::default() }), f.days == d, StatsFilter { days: d, ..f.clone() })
                })
                .collect(),
            DataMenu::Rank => Rank::ALL
                .into_iter()
                .map(|r| {
                    let one = tft_core::meta_stats_filter::RankSet::from_floor(Rank::Challenger).toggled(r).toggled(Rank::Challenger);
                    let one = if r == Rank::Challenger { tft_core::meta_stats_filter::RankSet::from_floor(Rank::Challenger) } else { one };
                    MenuItem {
                        label: r.label().to_string(),
                        count: self.games_for(GamesQuery { patch: Some(&patch), days: Some(f.days), ranks: Some(one), ..Default::default() }),
                        emblem: r.emblem(),
                        selected: f.rank.contains(r),
                        multi: true,
                        next: StatsFilter { rank: f.rank.toggled(r), ..f.clone() },
                    }
                })
                .collect(),
        }
    }

    fn trigger_label(&self, menu: DataMenu) -> String {
        let f = &self.data_filter;
        match menu {
            DataMenu::Queue => f.queue.label().to_string(),
            DataMenu::Patch => match &f.patch {
                PatchChoice::Current => self.current_patch_name(),
                PatchChoice::Specific(p) => p.clone(),
            },
            DataMenu::Days => format!("{} ngày gần nhất", f.days),
            DataMenu::Rank => f.rank.label(),
        }
    }

    /// One chip + its dropdown list (absolute, painted above the page via `deferred`).
    fn render_data_dropdown(&self, menu: DataMenu, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let open = self.data_menu == Some(menu);
        let key = format!("{menu:?}").to_lowercase();
        let label = self.trigger_label(menu);
        // Rank chip: the floor's emblem ("Bạch Kim+"), else the lowest picked rank's.
        let rank = self.data_filter.rank;
        let lead = (menu == DataMenu::Rank).then(|| rank.floor().or_else(|| rank.ranks().find(|r| *r != Rank::Unknown)).and_then(Rank::emblem).and_then(|t| emblem(t, 16.))).flatten();
        let trigger = chip_with_icon(SharedString::from(format!("data-menu-{key}")), lead, label, open, cx).child(crate::ui::ui_button::button_icon(if open { "chevron-up" } else { "chevron-down" }, 12.)).on_click(cx.listener(move |this, _, _, cx| {
            this.data_menu = if this.data_menu == Some(menu) { None } else { Some(menu) };
            cx.notify();
        }));
        let mut holder = div().relative().flex_none().child(trigger);
        if open {
            let rows = self.menu_items(menu).into_iter().enumerate().map(|(i, item)| {
                let (next, multi) = (item.next.clone(), item.multi);
                h_flex()
                    .id(SharedString::from(format!("data-item-{key}-{i}")))
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(radius::MD))
                    .cursor_pointer()
                    .text_size(px(text_size::caption()))
                    .whitespace_nowrap()
                    .text_color(if item.selected { tk.accent_text } else { tk.text })
                    .hover(|s| s.bg(tk.hover))
                    .when_some(item.emblem.and_then(|t| emblem(t, 18.)), |d, e| d.child(e))
                    .child(div().flex_1().child(item.label))
                    .when_some(item.count, |d, n| d.child(div().flex_none().text_color(tk.text_secondary).child(thousands(n as f64))))
                    .child(if multi {
                        // Checkbox (MetaTFT's rank list).
                        div()
                            .size(px(14.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(3.))
                            .border_1()
                            .border_color(if item.selected { tk.fb_blue } else { tk.border_strong })
                            .when(item.selected, |d| d.bg(tk.fb_blue).text_color(tk.white).child(crate::ui::ui_button::button_icon("check", 11.)))
                    } else {
                        div().w(px(14.)).flex_none().text_color(tk.accent_text).when(item.selected, |d| d.child(crate::ui::ui_button::button_icon("check", 13.)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_data_filter(next.clone(), multi, cx)))
            });
            let popup = v_flex()
                .id(SharedString::from(format!("data-popup-{key}")))
                .absolute()
                .top(px(28.))
                .left_0()
                .min_w(px(210.))
                .p(px(4.))
                .gap(px(1.))
                .occlude()
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.border_strong)
                .bg(tk.surface_raised)
                .shadow_lg()
                .children(rows);
            holder = holder.child(deferred(popup).with_priority(10));
        }
        holder.on_mouse_down_out(cx.listener(move |this, _, _, cx| {
            if this.data_menu == Some(menu) {
                this.data_menu = None;
                cx.notify();
            }
        }))
    }

    /// Chế độ · Patch · Số ngày · Rank.
    pub(crate) fn render_data_filters(&self, cx: &mut Context<Self>) -> Div {
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .child(self.render_data_dropdown(DataMenu::Queue, cx))
            .child(self.render_data_dropdown(DataMenu::Patch, cx))
            .child(self.render_data_dropdown(DataMenu::Days, cx))
            // Double Up games have no rank (MetaTFT drops the rank filter there too).
            .when(self.data_filter.queue == Queue::Ranked, |d| d.child(self.render_data_dropdown(DataMenu::Rank, cx)))
    }
}
