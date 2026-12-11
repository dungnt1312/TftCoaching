//! Post-game analysis of one match for the "Người chơi" page (MetaTFT-style "phân tích trận"):
//! the player's final board against the lobby (level, board strength, items, gold left), the
//! meta comp it was and what it lacked, carry items vs the champion's most played items, who
//! played the same comp, and plain Vietnamese notes. Pure; uses only end-of-game data (Riot's
//! match JSON has no round-by-round economy or damage) and never augments.

use crate::match_detail::{LobbyPlayer, MatchDetail};
use crate::meta_snapshot::MetaSnapshot;
use crate::player_coaching_analysis::match_meta_comp;
use crate::player_history_insights::{round_label, round_stage};
use crate::player_profile::{MatchUnit, PlayerMatch};

/// Gold still banked when eliminated that counts as "should have rolled / levelled".
const WASTED_GOLD: u32 = 20;
/// Carries checked: units holding at least this many items.
const CARRY_MIN_ITEMS: usize = 2;
const MAX_CARRIES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteTone {
    Good,
    Info,
    Warn,
    Bad,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalysisNote {
    pub tone: NoteTone,
    pub text: String,
}

/// Per lobby player (same order as `MatchDetail::players`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LobbyRow {
    /// Σ cost × 3^(stars−1): a rough "gold on board" strength measure.
    pub board_value: u32,
    /// 1 = strongest board of the lobby.
    pub board_rank: u8,
    pub items: u32,
    /// Meta comp index the board matches, if any.
    pub comp: Option<usize>,
}

/// One of the player's item holders against the champion's most played items.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CarryCheck {
    pub unit: String,
    pub items: Vec<String>,
    /// Up to 3 most played items of the champion (meta).
    pub popular: Vec<String>,
    /// How many of `items` are among `popular`.
    pub shared: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MatchAnalysis {
    /// Index of the analysed player in `MatchDetail::players`.
    pub me: usize,
    pub rows: Vec<LobbyRow>,
    pub level_avg: f64,
    pub items_avg: f64,
    /// Units of the matched meta comp missing from the final board.
    pub missing_units: Vec<String>,
    pub carries: Vec<CarryCheck>,
    /// Other lobby players on the same meta comp.
    pub contested_by: Vec<usize>,
    pub notes: Vec<AnalysisNote>,
}

impl MatchAnalysis {
    pub fn my_row(&self) -> &LobbyRow {
        &self.rows[self.me]
    }
}

pub fn board_value(units: &[MatchUnit], snapshot: &MetaSnapshot) -> u32 {
    units.iter().map(|u| snapshot.unit_cost(&u.id).max(1) as u32 * 3u32.pow(u.stars.clamp(1, 3) as u32 - 1)).sum()
}

fn comp_of(units: &[MatchUnit], snapshot: &MetaSnapshot) -> Option<usize> {
    match_meta_comp(snapshot, &PlayerMatch { units: units.to_vec(), ..Default::default() })
}

/// Analyses `detail.players[me]` (`me` must be a valid index).
pub fn analyze_match(detail: &MatchDetail, me: usize, snapshot: &MetaSnapshot) -> MatchAnalysis {
    let mut rows: Vec<LobbyRow> = detail
        .players
        .iter()
        .map(|p| LobbyRow {
            board_value: board_value(&p.units, snapshot),
            board_rank: 0,
            items: p.units.iter().map(|u| u.items.len() as u32).sum(),
            comp: comp_of(&p.units, snapshot),
        })
        .collect();
    let values: Vec<u32> = rows.iter().map(|r| r.board_value).collect();
    for row in &mut rows {
        row.board_rank = 1 + values.iter().filter(|&&v| v > row.board_value).count() as u8;
    }
    let n = detail.players.len().max(1) as f64;
    let level_avg = detail.players.iter().map(|p| p.level as f64).sum::<f64>() / n;
    let items_avg = rows.iter().map(|r| r.items as f64).sum::<f64>() / n;
    let player = &detail.players[me];
    let my_comp = rows[me].comp;
    let missing_units: Vec<String> = my_comp
        .map(|c| snapshot.comps[c].units.iter().filter(|u| !player.units.iter().any(|m| &m.id == *u)).cloned().collect())
        .unwrap_or_default();
    let contested_by: Vec<usize> = match my_comp {
        Some(c) => rows.iter().enumerate().filter(|(i, r)| *i != me && r.comp == Some(c)).map(|(i, _)| i).collect(),
        None => Vec::new(),
    };
    let carries = carry_checks(player, snapshot);
    let mut analysis = MatchAnalysis { me, rows, level_avg, items_avg, missing_units, carries, contested_by, notes: Vec::new() };
    analysis.notes = notes(detail, &analysis, snapshot);
    analysis
}

/// Units with ≥ 2 items (most items first, then cost), compared with the champion's popular items.
fn carry_checks(player: &LobbyPlayer, snapshot: &MetaSnapshot) -> Vec<CarryCheck> {
    let mut holders: Vec<&MatchUnit> = player.units.iter().filter(|u| u.items.len() >= CARRY_MIN_ITEMS).collect();
    holders.sort_by(|a, b| b.items.len().cmp(&a.items.len()).then(snapshot.unit_cost(&b.id).cmp(&snapshot.unit_cost(&a.id))));
    holders
        .into_iter()
        .take(MAX_CARRIES)
        .map(|u| {
            let popular: Vec<String> = snapshot.units.get(&u.id).map(|info| info.best_items.iter().take(3).cloned().collect()).unwrap_or_default();
            // Each popular item counts once even when the unit holds two copies.
            let shared = popular.iter().filter(|p| u.items.contains(p)).count() as u32;
            CarryCheck { unit: u.id.clone(), items: u.items.clone(), popular, shared }
        })
        .collect()
}

fn notes(detail: &MatchDetail, a: &MatchAnalysis, snapshot: &MetaSnapshot) -> Vec<AnalysisNote> {
    let p = &detail.players[a.me];
    let row = a.my_row();
    let mut out = Vec::new();
    let mut note = |tone: NoteTone, text: String| out.push(AnalysisNote { tone, text });
    let stage = round_stage(p.last_round);
    match p.placement {
        1 => note(NoteTone::Good, "Nhất phòng.".into()),
        2..=4 => note(NoteTone::Good, format!("Top {} — trụ đến vòng {}.", p.placement, round_label(p.last_round))),
        _ if stage > 0 && stage <= 4 => note(NoteTone::Bad, format!("Bị loại sớm ở vòng {} (giai đoạn {stage}): đội hình giữa trận chưa đủ mạnh.", round_label(p.last_round))),
        _ => note(NoteTone::Bad, format!("Hạng {} — bị loại ở vòng {}.", p.placement, round_label(p.last_round))),
    }
    let level = p.level as f64;
    if level + 0.5 <= a.level_avg {
        note(NoteTone::Warn, format!("Cấp {} thấp hơn trung bình phòng ({:.1}).", p.level, a.level_avg));
    } else if level >= a.level_avg + 0.5 {
        note(NoteTone::Good, format!("Cấp {} cao hơn trung bình phòng ({:.1}).", p.level, a.level_avg));
    }
    let lobby = detail.players.len();
    if row.board_rank <= 2 {
        note(NoteTone::Good, format!("Đội hình mạnh thứ {}/{lobby} phòng (theo giá trị tướng × sao).", row.board_rank));
    } else if row.board_rank as usize >= lobby.saturating_sub(2).max(3) {
        note(NoteTone::Bad, format!("Đội hình yếu thứ {}/{lobby} phòng (theo giá trị tướng × sao).", row.board_rank));
    }
    if p.placement > 4 && row.board_rank as u8 + 2 <= p.placement {
        note(NoteTone::Info, "Đội hình không yếu so với hạng — xem lại vị trí đặt tướng hoặc đội khắc chế.".into());
    }
    if p.placement > 1 && p.gold_left >= WASTED_GOLD {
        note(NoteTone::Warn, format!("Bị loại khi còn {} vàng — nên roll / lên cấp sớm hơn.", p.gold_left));
    }
    if (row.items as f64) + 2. <= a.items_avg {
        note(NoteTone::Warn, format!("Ít đồ hơn phòng: {} món (trung bình {:.1}).", row.items, a.items_avg));
    }
    match row.comp {
        Some(c) => {
            let comp = &snapshot.comps[c];
            note(NoteTone::Info, format!("Đội hình: {} (hạng {}, TB meta {:.2}).", comp.title, comp.tier.letter(), comp.stats.avg_place));
            if !a.missing_units.is_empty() {
                let names: Vec<String> = a.missing_units.iter().map(|u| snapshot.unit_name(u)).collect();
                note(NoteTone::Warn, format!("Thiếu so với bản chuẩn: {}.", names.join(", ")));
            }
        }
        None => note(NoteTone::Info, "Đội hình ngoài meta (không khớp đội hình nào đang mạnh).".into()),
    }
    if !a.contested_by.is_empty() {
        note(NoteTone::Warn, format!("Đụng đội hình với {} người trong phòng.", a.contested_by.len()));
    }
    for c in a.carries.iter().filter(|c| c.popular.len() >= 2 && c.shared == 0) {
        let had: Vec<String> = c.items.iter().map(|i| snapshot.item_name(i)).collect();
        let popular: Vec<String> = c.popular.iter().map(|i| snapshot.item_name(i)).collect();
        note(NoteTone::Warn, format!("{} cầm {} — đồ hay dùng: {}.", snapshot.unit_name(&c.unit), had.join(", "), popular.join(", ")));
    }
    let three_stars = p.units.iter().filter(|u| u.stars >= 3).count();
    if three_stars >= 2 {
        note(NoteTone::Good, format!("Có {three_stars} tướng 3★."));
    }
    if a.me != 0 {
        if let Some(winner) = detail.players.first().filter(|w| w.placement == 1) {
            let title = a.rows[0].comp.map(|c| snapshot.comps[c].title.clone()).unwrap_or_else(|| "đội hình ngoài meta".into());
            note(NoteTone::Info, format!("Người nhất chơi {title} (cấp {}).", winner.level));
        }
    }
    out
}
