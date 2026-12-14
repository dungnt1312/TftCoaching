//! Click-a-column sorting shared by the app's small tables (detail views, Explorer, player page…).
//! A view keeps one `TableSorts` for all its tables and implements `SortableTables`; headers come
//! from `sort_head` / `sort_captions`, rows from `TableSorts::sorted`.
//!
//! Every table has a default order of its own (usually a score no column shows), so a header cycles
//! best first → reversed → back to the default.

use crate::design_tokens::{text_size, tokens};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cmp::Ordering;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortCol {
    /// The row's label: a name, or its natural number (stage, level, breakpoint, day).
    Name,
    /// Smaller = better (ladder position, S before A).
    Rank,
    /// A second "smaller = better" column (ladder tier).
    Tier,
    Avg,
    Change,
    Top4,
    Win,
    Play,
    Share,
    Games,
    MetaAvg,
}

impl SortCol {
    /// Direction of the first click: the one that puts the best / first row on top.
    fn starts_ascending(self) -> bool {
        matches!(self, SortCol::Name | SortCol::Rank | SortCol::Tier | SortCol::Avg | SortCol::Change | SortCol::MetaAvg)
    }
}

/// What a row holds in a column. `Missing` ("—") stays last in both directions.
#[derive(Clone, PartialEq, Debug)]
pub enum SortValue {
    Num(f64),
    Text(String),
    Missing,
}

impl SortValue {
    /// Text compared without accents or case.
    pub fn text(text: &str) -> Self {
        SortValue::Text(tft_core::text_search::normalize(text))
    }

    fn compare(&self, other: &Self, ascending: bool) -> Ordering {
        let order = match (self, other) {
            (SortValue::Missing, SortValue::Missing) => return Ordering::Equal,
            (SortValue::Missing, _) => return Ordering::Greater,
            (_, SortValue::Missing) => return Ordering::Less,
            (SortValue::Num(a), SortValue::Num(b)) => a.total_cmp(b),
            (SortValue::Text(a), SortValue::Text(b)) => a.cmp(b),
            (SortValue::Num(_), SortValue::Text(_)) => Ordering::Less,
            (SortValue::Text(_), SortValue::Num(_)) => Ordering::Greater,
        };
        if ascending { order } else { order.reverse() }
    }
}

impl From<f64> for SortValue {
    fn from(v: f64) -> Self {
        SortValue::Num(v)
    }
}

impl From<Option<f64>> for SortValue {
    fn from(v: Option<f64>) -> Self {
        v.map_or(SortValue::Missing, SortValue::Num)
    }
}

/// Chosen column + direction per table of one view; a table that is absent uses its default order.
#[derive(Default)]
pub struct TableSorts(HashMap<&'static str, (SortCol, bool)>);

impl TableSorts {
    fn click(&mut self, table: &'static str, col: SortCol) {
        let first = col.starts_ascending();
        match self.0.get(table) {
            Some(&(c, asc)) if c == col && asc == first => self.0.insert(table, (col, !first)),
            Some(&(c, _)) if c == col => self.0.remove(table),
            _ => self.0.insert(table, (col, first)),
        };
    }

    /// `rows` in the chosen order; rows that tie keep their default order.
    pub fn sorted<'a, T>(&self, table: &'static str, rows: impl IntoIterator<Item = &'a T>, value: impl Fn(&T, SortCol) -> SortValue) -> Vec<&'a T> {
        let Some(&(col, ascending)) = self.0.get(table) else { return rows.into_iter().collect() };
        let mut keyed: Vec<(SortValue, &T)> = rows.into_iter().map(|r| (value(r, col), r)).collect();
        keyed.sort_by(|a, b| a.0.compare(&b.0, ascending));
        keyed.into_iter().map(|(_, r)| r).collect()
    }
}

impl TableSorts {
    /// `sorted` for rows built on the fly: reorders them in place.
    pub fn sort_rows<T>(&self, table: &'static str, rows: &mut [T], value: impl Fn(&T, SortCol) -> SortValue) {
        if let Some(&(col, ascending)) = self.0.get(table) {
            rows.sort_by(|a, b| value(a, col).compare(&value(b, col), ascending));
        }
    }
}

/// A view whose tables sort by column.
pub trait SortableTables: Sized + 'static {
    fn table_sorts(&self) -> &TableSorts;
    fn table_sorts_mut(&mut self) -> &mut TableSorts;
    /// Called after a click, for views that cache their row order.
    fn table_sort_changed(&mut self) {}
}

/// Direction mark after the sorted column's caption.
pub fn sort_arrow(ascending: bool) -> gpui_kit::component::Icon {
    crate::ui::ui_button::button_icon(if ascending { "chevron-up" } else { "chevron-down" }, 11.)
}

/// Clickable column caption with the direction arrow. The caller sets width and alignment; text
/// size and weight are inherited from the header row.
pub fn sort_head<V: SortableTables>(view: &V, table: &'static str, col: SortCol, label: &str, cx: &Context<V>) -> Stateful<Div> {
    let tk = tokens(cx);
    let active = view.table_sorts().0.get(table).filter(|(c, _)| *c == col).map(|(_, asc)| *asc);
    h_flex()
        .id(SharedString::from(format!("sort-{table}-{col:?}")))
        .items_center()
        .gap(px(2.))
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(if active.is_some() { tk.text } else { tk.text_secondary })
        .hover(|s| s.text_color(tk.text))
        .on_click(cx.listener(move |view, _, _, cx| {
            view.table_sorts_mut().click(table, col);
            view.table_sort_changed();
            cx.notify();
        }))
        .child(label.to_string())
        .when_some(active, |d, asc| d.child(sort_arrow(asc)))
}

/// Small caption row of a table: `name` over the flexible first column, then right-aligned columns
/// of the given widths.
pub fn sort_captions<V: SortableTables>(view: &V, table: &'static str, name: &str, cols: &[(f32, &'static str, SortCol)], cx: &Context<V>) -> Div {
    h_flex()
        .gap(px(6.))
        .text_size(px(text_size::micro()))
        .child(h_flex().flex_1().min_w_0().child(sort_head(view, table, SortCol::Name, name, cx)))
        .children(cols.iter().map(|(w, label, col)| sort_head(view, table, *col, label, cx).w(px(*w)).flex_none().justify_end()))
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that would bring in gpui's own `test` attribute.
    use super::{SortCol, SortValue, TableSorts};

    const ROWS: [(&str, f64, Option<f64>); 4] = [("Ekko", 3.8, Some(2.)), ("Ahri", 4.2, None), ("Đại", 3.1, Some(5.)), ("Zed", 3.8, Some(1.))];

    fn names(sorts: &TableSorts) -> Vec<&'static str> {
        sorts
            .sorted("t", &ROWS, |r, col| match col {
                SortCol::Name => SortValue::text(r.0),
                SortCol::Avg => r.1.into(),
                _ => r.2.into(),
            })
            .into_iter()
            .map(|r| r.0)
            .collect()
    }

    #[test]
    fn a_header_cycles_best_first_reversed_default() {
        let mut sorts = TableSorts::default();
        assert_eq!(names(&sorts), ["Ekko", "Ahri", "Đại", "Zed"]);
        sorts.click("t", SortCol::Avg);
        assert_eq!(names(&sorts), ["Đại", "Ekko", "Zed", "Ahri"], "lowest place first, ties in default order");
        sorts.click("t", SortCol::Avg);
        assert_eq!(names(&sorts), ["Ahri", "Ekko", "Zed", "Đại"]);
        sorts.click("t", SortCol::Avg);
        assert_eq!(names(&sorts), ["Ekko", "Ahri", "Đại", "Zed"]);
    }

    #[test]
    fn missing_values_stay_last_both_ways() {
        let mut sorts = TableSorts::default();
        sorts.click("t", SortCol::Games);
        assert_eq!(names(&sorts), ["Đại", "Ekko", "Zed", "Ahri"], "most first");
        sorts.click("t", SortCol::Games);
        assert_eq!(names(&sorts), ["Zed", "Ekko", "Đại", "Ahri"]);
    }

    #[test]
    fn names_ignore_accents_and_tables_are_independent() {
        let mut sorts = TableSorts::default();
        sorts.click("other", SortCol::Avg);
        assert_eq!(names(&sorts), ["Ekko", "Ahri", "Đại", "Zed"]);
        sorts.click("t", SortCol::Avg);
        sorts.click("t", SortCol::Name);
        assert_eq!(names(&sorts), ["Ahri", "Đại", "Ekko", "Zed"], "another column starts fresh");
    }
}
