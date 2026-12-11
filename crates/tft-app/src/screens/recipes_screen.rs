//! "Ghép đồ" page: the classic TFT item cheat sheet. Components run along the top row and left
//! column, each cell is the completed item they make. Hovering a cell or a component highlights its
//! row + column (clicking a component pins that highlight, clicking a second one shows the item
//! the two make); clicking a cell shows the item's recipe and description beside the grid
//! (below it when the window is narrow).

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{link, section_label};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::{with_card, with_card_note};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;
use std::rc::Rc;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};

const ICON_PX: f32 = 36.;
const CELL_PX: f32 = 42.;

/// Component x component → completed item, precomputed per snapshot (the grid never changes
/// between renders, only the highlight does).
struct RecipeGrid {
    components: Vec<String>,
    /// `cells[row][col]` = completed item id.
    cells: Vec<Vec<Option<String>>>,
}

impl RecipeGrid {
    fn build(snapshot: &MetaSnapshot) -> Self {
        let used: HashSet<&str> = snapshot
            .items
            .values()
            .filter(|i| i.kind == ItemKind::Completed && i.recipe.len() == 2)
            .flat_map(|i| i.recipe.iter().map(String::as_str))
            .collect();
        let components: Vec<String> = snapshot.items_of_kind(ItemKind::Component).into_iter().filter(|c| used.contains(c)).map(str::to_string).collect();
        let cells = components
            .iter()
            .map(|row| components.iter().map(|col| snapshot.item_from_components(row, col).map(str::to_string)).collect())
            .collect();
        Self { components, cells }
    }
}

pub struct RecipesScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    grid: RecipeGrid,
    /// Cell under the cursor (row, col).
    hover_cell: Option<(usize, usize)>,
    /// Component under the cursor.
    hover_component: Option<usize>,
    /// Component pinned by a click.
    pinned: Option<usize>,
    /// Completed item shown in the detail panel.
    selected: Option<String>,
}

impl RecipesScreen {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self { snapshot: None, grid: RecipeGrid { components: Vec::new(), cells: Vec::new() }, hover_cell: None, hover_component: None, pinned: None, selected: None }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.grid = RecipeGrid::build(&snapshot);
        self.hover_cell = None;
        self.hover_component = None;
        self.pinned = None;
        if self.selected.as_ref().is_none_or(|id| !snapshot.items.contains_key(id)) {
            self.selected = None;
        }
        self.snapshot = Some(snapshot);
        cx.notify();
    }

    /// Component indices whose row + column are highlighted.
    fn highlighted(&self) -> Vec<usize> {
        let mut hl: Vec<usize> = self.hover_cell.into_iter().flat_map(|(r, c)| [r, c]).collect();
        hl.extend(self.hover_component.or(self.pinned));
        hl
    }

    fn render_component(&self, snapshot: &MetaSnapshot, idx: usize, axis: &str, hl: &[usize], cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let id = &self.grid.components[idx];
        let el = div()
            .id(SharedString::from(format!("recipe-comp-{axis}-{idx}")))
            .flex()
            .flex_none()
            .size(px(CELL_PX))
            .items_center()
            .justify_center()
            .rounded(px(radius::MD))
            .cursor_pointer()
            // Axis cells sit on a plate so they read as labels, not as ordinary grid cells.
            .bg(if hl.contains(&idx) { tk.fill_pressed } else { tk.fill_secondary })
            .when(self.pinned == Some(idx), |d| d.border_1().border_color(tk.accent_text))
            .child(game_icon(snapshot, IconKind::Item, id, ICON_PX, cx))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hover_component = Some(idx);
                } else if this.hover_component == Some(idx) {
                    this.hover_component = None;
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                match this.pinned {
                    // Second component while one is pinned: show what the pair makes.
                    Some(first) if first != idx => {
                        if let Some(item) = this.grid.cells[first][idx].clone() {
                            this.selected = Some(item);
                        }
                    }
                    Some(_) => this.pinned = None,
                    None => this.pinned = Some(idx),
                }
                cx.notify();
            }));
        with_card(el, IconKind::Item, id)
    }

    fn render_cell(&self, snapshot: &MetaSnapshot, r: usize, c: usize, hl: &[usize], cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let item = self.grid.cells[r][c].clone();
        let card_item = item.clone();
        let selected = item.is_some() && item == self.selected;
        let cell = div()
            .id(SharedString::from(format!("recipe-cell-{r}-{c}")))
            .flex()
            .flex_none()
            .size(px(CELL_PX))
            .items_center()
            .justify_center()
            .rounded(px(radius::MD))
            .when(hl.contains(&r) || hl.contains(&c), |d| d.bg(tk.fill_secondary))
            .when(selected, |d| d.border_1().border_color(tk.accent_text))
            .when_some(item.clone(), |d, id| d.cursor_pointer().child(game_icon(snapshot, IconKind::Item, &id, ICON_PX, cx)));
        let cell = cell
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hover_cell = Some((r, c));
                } else if this.hover_cell == Some((r, c)) {
                    this.hover_cell = None;
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                if let Some(id) = &item {
                    // Click shows the recipe below the grid; double click opens the item page.
                    if ev.click_count() >= 2 {
                        navigate(NavTarget::Item(id.clone()), cx);
                    }
                    this.selected = Some(id.clone());
                    cx.notify();
                }
            }));
        match card_item {
            Some(id) => with_card_note(cell, IconKind::Item, &id, "Bấm để xem công thức"),
            None => cell,
        }
    }

    fn render_grid(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> impl IntoElement {
        let hl = self.highlighted();
        let n = self.grid.components.len();
        // 4px gap between the label row / column and the cells.
        let header = h_flex().mb(px(4.)).child(div().size(px(CELL_PX)).mr(px(4.)).flex_none()).children((0..n).map(|c| self.render_component(snapshot, c, "col", &hl, cx)));
        let rows = (0..n).map(|r| {
            h_flex().child(self.render_component(snapshot, r, "row", &hl, cx).mr(px(4.))).children((0..n).map(|c| self.render_cell(snapshot, r, c, &hl, cx)))
        });
        v_flex().flex_none().child(header).children(rows)
    }

    fn render_detail(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some((id, info)) = self.selected.as_ref().and_then(|id| snapshot.items.get(id).map(|i| (id, i))) else {
            return div().text_color(tk.text_secondary).child("Bấm vào một món đồ để xem công thức và mô tả.").into_any_element();
        };
        let mut recipe = h_flex().gap(px(8.)).items_center();
        for (i, part) in info.recipe.iter().enumerate() {
            if i > 0 {
                recipe = recipe.child(div().text_color(tk.text_secondary).child("+"));
            }
            recipe = recipe.child(link(
                SharedString::from(format!("recipe-part-{i}-{part}")),
                NavTarget::Item(part.clone()),
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(game_icon(snapshot, IconKind::Item, part, ICON_PX, cx))
                    .child(div().text_size(px(text_size::caption())).child(snapshot.item_name(part))),
            ));
        }
        v_flex()
            .gap(px(8.))
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(game_icon(snapshot, IconKind::Item, id, 48., cx))
                    .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(info.name.clone()))
                    .child({
                        let target = id.clone();
                        ui_button("recipe-open-item", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                            .ml_auto()
                            .child(crate::ui::ui_button::button_icon("arrow-right", 13.)).child("Xem trong Trang bị")
                            .on_click(move |_, _, cx| navigate(NavTarget::Item(target.clone()), cx))
                    }),
            )
            .child(section_label("Công thức", cx))
            .child(recipe)
            .child(section_label("Mô tả", cx))
            .child(div().text_size(px(text_size::body())).child(info.desc.clone()))
            .into_any_element()
    }
}

impl Render for RecipesScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        if self.grid.components.is_empty() {
            return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Không có dữ liệu công thức ghép đồ.").into_any_element();
        }
        v_flex()
            .id("recipes-screen")
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
            .gap(px(8.))
            .child(div().flex_none().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Bấm một mảnh để ghim hàng/cột, bấm thêm mảnh thứ hai để xem món ghép."))
            .child(
                // Grid left, detail right; the detail drops below the grid when the page is narrow.
                h_flex()
                    .flex_none()
                    .flex_wrap()
                    .items_start()
                    .gap(px(16.))
                    .child(self.render_grid(&snapshot, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(280.))
                            .p(px(16.))
                            .rounded(px(radius::LG))
                            .border_1()
                            .border_color(tk.border)
                            .child(self.render_detail(&snapshot, cx)),
                    ),
            )
            .into_any_element()
    }
}

impl RecipesScreen {
    /// Called when the page is opened (sidebar, Ctrl+1..8, "/"). This page has no search box,
    /// so there is nothing to focus.
    pub fn focus_search(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }
}
