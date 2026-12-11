//! The team builder's board, like MetaTFT's: 4 rows × 7 hexes, each holding a champion with its
//! star level and up to 3 items. Pure model + rules (placement, swap, stars, items, the traits it
//! activates — emblems included) and a short share code. Rendering lives in the app.

use crate::meta_snapshot::{ItemKind, MetaSnapshot};
use crate::team_builder::{ActiveTrait, active_traits_with_extra};
use crate::text_search::normalize;
use serde::{Deserialize, Serialize};

pub const BOARD_ROWS: usize = 4;
pub const BOARD_COLS: usize = 7;
pub const BOARD_CELLS: usize = BOARD_ROWS * BOARD_COLS;
pub const MAX_ITEMS: usize = 3;
pub const MAX_STAR: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedUnit {
    /// Champion id (snapshot key).
    pub unit: String,
    /// 1..=3.
    pub star: u8,
    /// Item ids, at most `MAX_ITEMS`.
    pub items: Vec<String>,
}

/// Cell `row * BOARD_COLS + col`; row 0 is the front row (top of the screen, facing enemies).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamBoard {
    pub cells: Vec<Option<PlacedUnit>>,
}

impl Default for TeamBoard {
    fn default() -> Self {
        Self { cells: vec![None; BOARD_CELLS] }
    }
}

impl TeamBoard {
    /// Rows from a saved file may be short/long: always `BOARD_CELLS` cells.
    pub fn normalized(mut self) -> Self {
        self.cells.resize(BOARD_CELLS, None);
        self
    }

    pub fn unit_count(&self) -> usize {
        self.cells.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.unit_count() == 0
    }

    /// Champion ids on the board, in cell order.
    pub fn units(&self) -> Vec<String> {
        self.cells.iter().flatten().map(|p| p.unit.clone()).collect()
    }

    /// Puts `unit` on the first empty hex, front row first, left to right (like MetaTFT's click to
    /// add). `None` when the board is full.
    pub fn add(&mut self, unit: &str) -> Option<usize> {
        let cell = self.cells.iter().position(Option::is_none)?;
        self.place(unit, cell);
        Some(cell)
    }

    /// Puts `unit` on `cell` (1★, no items), replacing whatever stood there.
    pub fn place(&mut self, unit: &str, cell: usize) {
        if let Some(slot) = self.cells.get_mut(cell) {
            *slot = Some(PlacedUnit { unit: unit.to_string(), star: 1, items: Vec::new() });
        }
    }

    /// Moves the unit on `from` to `to`; a unit already on `to` takes `from` (swap).
    pub fn move_unit(&mut self, from: usize, to: usize) {
        if from < BOARD_CELLS && to < BOARD_CELLS && from != to {
            self.cells.swap(from, to);
        }
    }

    pub fn remove(&mut self, cell: usize) -> Option<PlacedUnit> {
        self.cells.get_mut(cell)?.take()
    }

    pub fn clear(&mut self) {
        self.cells = vec![None; BOARD_CELLS];
    }

    /// 1★ → 2★ → 3★ → 1★.
    pub fn cycle_star(&mut self, cell: usize) {
        if let Some(Some(p)) = self.cells.get_mut(cell) {
            p.star = if p.star >= MAX_STAR { 1 } else { p.star + 1 };
        }
    }

    /// Adds an item to the unit on `cell`; false when there is no unit or it already holds 3.
    pub fn add_item(&mut self, cell: usize, item: &str) -> bool {
        match self.cells.get_mut(cell) {
            Some(Some(p)) if p.items.len() < MAX_ITEMS => {
                p.items.push(item.to_string());
                true
            }
            _ => false,
        }
    }

    pub fn remove_item(&mut self, cell: usize, index: usize) {
        if let Some(Some(p)) = self.cells.get_mut(cell) {
            if index < p.items.len() {
                p.items.remove(index);
            }
        }
    }

    /// Traits of the board; each emblem adds its trait to its holder (once per holder, and not
    /// when the holder already has that trait).
    pub fn traits(&self, s: &MetaSnapshot) -> Vec<ActiveTrait> {
        let mut extra: Vec<(String, String)> = Vec::new();
        for p in self.cells.iter().flatten() {
            let own = s.units.get(&p.unit).map(|u| u.traits.clone()).unwrap_or_default();
            for item in &p.items {
                if let Some(t) = emblem_trait(s, item).filter(|t| !own.contains(t)) {
                    if !extra.iter().any(|(u, e)| u == &p.unit && e == &t) {
                        extra.push((p.unit.clone(), t));
                    }
                }
            }
        }
        active_traits_with_extra(s, &self.units(), &extra)
    }
}

/// Trait granted by an emblem item: `DA_Heartsteel19_Emblem` → `DA_Heartsteel19`, else by name
/// ("Ấn Heartsteel" → trait "Heartsteel"). `None` for other items.
pub fn emblem_trait(s: &MetaSnapshot, item: &str) -> Option<String> {
    let info = s.items.get(item)?;
    if info.kind != ItemKind::Emblem {
        return None;
    }
    if let Some(id) = item.strip_suffix("_Emblem").filter(|id| s.traits.contains_key(*id)) {
        return Some(id.to_string());
    }
    let name = normalize(&info.name);
    s.traits.iter().filter(|(_, t)| !t.name.is_empty() && name.ends_with(&normalize(&t.name))).max_by_key(|(_, t)| t.name.len()).map(|(id, _)| id.clone())
}

/// Share code: `cell:unit:star:item,item;…` (ids only, no spaces) — copy / paste between users.
pub fn encode_board(board: &TeamBoard) -> String {
    board
        .cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.as_ref().map(|p| format!("{i}:{}:{}:{}", p.unit, p.star, p.items.join(","))))
        .collect::<Vec<_>>()
        .join(";")
}

/// Reads a share code; unknown units / items (another set) are skipped.
pub fn decode_board(code: &str, s: &MetaSnapshot) -> Option<TeamBoard> {
    let mut board = TeamBoard::default();
    for part in code.trim().split(';').filter(|p| !p.trim().is_empty()) {
        let mut f = part.trim().splitn(4, ':');
        let cell: usize = f.next()?.parse().ok()?;
        let unit = f.next()?;
        let star: u8 = f.next().unwrap_or("1").parse().unwrap_or(1).clamp(1, MAX_STAR);
        let items: Vec<String> = f.next().unwrap_or("").split(',').filter(|i| s.items.contains_key(*i)).take(MAX_ITEMS).map(str::to_string).collect();
        if cell < BOARD_CELLS && s.units.contains_key(unit) {
            board.cells[cell] = Some(PlacedUnit { unit: unit.to_string(), star, items });
        }
    }
    (!board.is_empty()).then_some(board)
}
