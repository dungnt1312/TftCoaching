//! "Công cụ" page: shop odds table, "chance to roll champion X" and "gold to level up" calculators.
//! All maths lives in `tft_core::{shop_odds_calculator, level_xp_calculator}`; render parts in `tools/`.

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::comp_view_parts::new_search_input;
use crate::design_tokens::tokens;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::level_xp_calculator::XP_TO_NEXT;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::text_search::{SearchKey, normalize};

#[path = "tools/mod.rs"]
mod tools;

use tools::fields::{FIELD_COUNT, Field};

/// One pickable champion with its search key precomputed.
pub(crate) struct PoolEntry {
    pub id: String,
    pub name: String,
    pub cost: u8,
    pub key: SearchKey,
}

pub struct ToolsScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    /// Champions of the set (cost-sorted), 1..=10 cost.
    pub(crate) pool: Vec<PoolEntry>,
    /// Distinct champions per cost 1..=5 (7-cost units are not in the normal shop).
    pub(crate) champs_per_cost: [u32; 5],
    pub(crate) search: Entity<InputState>,
    pub(crate) query: String,
    pub(crate) target: Option<String>,
    /// Stepper values indexed by `Field::index`.
    pub(crate) values: [u32; FIELD_COUNT],
    _subscription: Subscription,
}

impl ToolsScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm tướng (không cần dấu)...", window, cx);
        let subscription = cx.subscribe_in(&search, window, |this, search, event: &InputEvent, _window, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = normalize(&search.read(cx).value());
                cx.notify();
            }
        });
        let mut screen =
            Self { snapshot: None, pool: Vec::new(), champs_per_cost: [0; 5], search, query: String::new(), target: None, values: Field::defaults(), _subscription: subscription };
        screen.apply_dev_preset();
        screen
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.pool = snapshot
            .champion_pool()
            .into_iter()
            .map(|(id, u)| PoolEntry { id: id.to_string(), name: u.name.clone(), cost: u.cost, key: SearchKey::new([u.name.as_str()]) })
            .collect();
        self.champs_per_cost = std::array::from_fn(|i| self.pool.iter().filter(|e| usize::from(e.cost) == i + 1).count() as u32);
        // A new season may drop the picked champion.
        if self.target.as_ref().is_some_and(|t| !self.pool.iter().any(|e| &e.id == t)) {
            self.target = None;
        }
        if let Some(name) = std::env::var("TFT_TOOLS_PRESET").ok().and_then(|p| preset_value(&p, "champ")) {
            let q = normalize(&name);
            self.target = self.pool.iter().find(|e| normalize(&e.name) == q).map(|e| e.id.clone());
        }
        self.snapshot = Some(snapshot);
        cx.notify();
    }

    /// Search box lives in the roll card; nothing to focus globally.
    pub fn focus_search(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }

    /// Cost 1..=5 of the picked champion (None when nothing is picked or it is not a normal shop unit).
    pub(crate) fn target_cost(&self) -> Option<usize> {
        let id = self.target.as_ref()?;
        self.pool.iter().find(|e| &e.id == id).map(|e| usize::from(e.cost)).filter(|c| (1..=5).contains(c))
    }

    pub(crate) fn select(&mut self, id: String, cx: &mut Context<Self>) {
        self.target = Some(id);
        cx.notify();
    }

    /// Steps a field by `delta`, clamped to its range (XP bar also clamped to the level's need).
    pub(crate) fn bump(&mut self, field: Field, delta: i32, cx: &mut Context<Self>) {
        let spec = field.spec();
        let next = (i64::from(self.values[field.index()]) + i64::from(delta)).clamp(i64::from(spec.min), i64::from(spec.max));
        self.values[field.index()] = next as u32;
        self.clamp_xp();
        cx.notify();
    }

    fn clamp_xp(&mut self) {
        let level = self.values[Field::XpLevel.index()].clamp(1, 9) as usize;
        let cap = XP_TO_NEXT[level - 1] - 1;
        self.values[Field::XpCurrent.index()] = self.values[Field::XpCurrent.index()].min(cap);
    }

    /// Dev aid for off-screen screenshots: `TFT_TOOLS_PRESET="champ=Kayle;level=9;gold=50;mine=2;others=3;taken=10;xplevel=6;xp=10;rounds=2"`.
    fn apply_dev_preset(&mut self) {
        let Ok(preset) = std::env::var("TFT_TOOLS_PRESET") else { return };
        for (key, field) in [
            ("level", Field::Level),
            ("gold", Field::Gold),
            ("mine", Field::Mine),
            ("others", Field::Others),
            ("taken", Field::OtherTaken),
            ("xplevel", Field::XpLevel),
            ("xp", Field::XpCurrent),
            ("rounds", Field::Rounds),
        ] {
            if let Some(v) = preset_value(&preset, key).and_then(|v| v.parse::<u32>().ok()) {
                let spec = field.spec();
                self.values[field.index()] = v.clamp(spec.min, spec.max);
            }
        }
        self.clamp_xp();
    }
}

/// `key=value` lookup in a `;`-separated preset string.
fn preset_value(preset: &str, key: &str) -> Option<String> {
    preset.split(';').filter_map(|kv| kv.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string())
}

impl Render for ToolsScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        let odds = tools::odds_table::odds_card(self, cx);
        let roll = tools::roll_panel::roll_card(self, &snapshot, cx);
        let xp = tools::xp_panel::xp_card(self, cx);
        v_flex()
            .id("tools-screen")
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
            .gap(px(14.))
            .child(roll)
            .child(xp)
            .child(odds)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::preset_value;

    #[test]
    fn preset_parsing() {
        assert_eq!(preset_value("champ=Kayle;level=9", "level").as_deref(), Some("9"));
        assert_eq!(preset_value("champ=Kayle", "gold"), None);
    }
}
