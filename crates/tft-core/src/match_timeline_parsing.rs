//! Downloads and normalizes a MetaTFT app recording into `MatchTimeline`. Blocking — call off the
//! UI thread.

use crate::http_json_cache::get_cached_json;
use crate::match_timeline::{MatchTimeline, PlacedUnit, RoundOutcome, ShopSlot, Standing, TimelineRound, UnitDamage};
use crate::match_timeline_raw_models::{RawAppMatch, RawMatchupUnit, RawOutcome, RawPiece, RawShop, RawStage, RawUnitDamage};
use crate::metatft_client::http_client;
use crate::player_profile::MatchUnit;
use anyhow::{Context, Result, anyhow};
use std::collections::BTreeMap;

/// A recording never changes; season cleanup still prunes it after 14 days unused.
const TIMELINE_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const COLS: u8 = 7;
/// Most copies of one bench item kept (a corrupt count must not fill the screen or memory).
const MAX_ITEM_COPIES: u32 = 30;

/// Downloads (or reuses the cached) recording. `placement` = the player's final place, which
/// settles the last round (the recording stops before its result is known).
pub fn fetch_match_timeline(url: &str, placement: u8) -> Result<MatchTimeline> {
    crate::match_detail::ensure_metatft_url(url)?;
    let client = http_client()?;
    let raw: RawAppMatch = get_cached_json(&client, url, TIMELINE_TTL_MS, false).map_err(|err| {
        let text = format!("{err:#}");
        if text.contains("HTTP 404") || text.contains("HTTP 403") { anyhow!("MetaTFT không còn bản ghi trận này") } else { err }
    })?;
    timeline_from_raw(raw, placement)
}

/// Parses a recording body (tests use a fixture).
pub fn parse_match_timeline(json: &str, placement: u8) -> Result<MatchTimeline> {
    timeline_from_raw(serde_json::from_str(json).context("bản ghi trận không đúng định dạng")?, placement)
}

fn timeline_from_raw(raw: RawAppMatch, placement: u8) -> Result<MatchTimeline> {
    let stages: Vec<RawStage> = serde_json::from_str(&raw.stage_data).context("dữ liệu từng vòng không đúng định dạng")?;
    let me = (raw.summoner_name.as_str(), raw.tagline.as_str());
    // The last entry lists the results of every earlier round: fills the ones an entry lacks.
    let results: BTreeMap<String, RoundOutcome> = stages
        .last()
        .map(|s| s.outcomes.iter().filter_map(|(label, players)| Some((label.clone(), outcome_of(players, me)?))).collect())
        .unwrap_or_default();
    // A recording started mid-game opens with a round called "unknown": nothing to show it under.
    let mut rounds: Vec<TimelineRound> = stages.into_iter().map(|s| round_from_raw(s, me, &results)).filter(|r| r.stage() > 0).collect();
    let health_after_previous = rounds.len().checked_sub(2).map_or(0, |i| rounds[i].health);
    let last = rounds.last_mut().context("bản ghi trận không có vòng nào")?;
    // The start health of the last round is sometimes written after the player is already out.
    if last.health_before == 0 {
        last.health_before = health_after_previous;
    }
    if placement > 1 {
        last.outcome = Some(RoundOutcome::Loss);
        last.health = 0;
    } else if placement == 1 {
        last.outcome = Some(RoundOutcome::Win);
        last.health = last.health_before;
    }
    let my_id = riot_id(me.0, me.1);
    if let Some(mine) = last.standings.iter_mut().find(|s| s.riot_id == my_id) {
        mine.health = last.health;
    }
    Ok(MatchTimeline { riot_id: my_id, rounds })
}

fn outcome_of(players: &BTreeMap<String, RawOutcome>, me: (&str, &str)) -> Option<RoundOutcome> {
    let mine = players.get(me.0).filter(|o| o.tag_line.is_empty() || o.tag_line == me.1)?;
    match mine.outcome.as_str() {
        "victory" => Some(RoundOutcome::Win),
        "defeat" => Some(RoundOutcome::Loss),
        _ => None,
    }
}

fn round_from_raw(s: RawStage, me: (&str, &str), results: &BTreeMap<String, RoundOutcome>) -> TimelineRound {
    let label = s.match_info.round_type.stage;
    let pvp = s.match_info.round_type.kind == "PVP";
    let before = s.round_start_health.player_status.values().find(|p| p.localplayer).map(|p| whole(p.health));
    // `me.health` is the health AFTER the round.
    let after = s.me.health.map(whole);
    let health = after.or(before).unwrap_or(0);
    let health_before = before.unwrap_or(health);
    let outcome = outcome_of(&s.match_info.round_outcome, me)
        .or_else(|| results.get(&label).copied())
        // Not recorded: losing (or drawing) always costs health, winning never does.
        .or_else(|| before.zip(after).filter(|_| pvp).map(|(before, after)| if after < before { RoundOutcome::Loss } else { RoundOutcome::Win }));
    let board = if s.matchup_boards.player_board.is_empty() { pieces(s.board.board_pieces) } else { matchup(s.matchup_boards.player_board) };
    // Monster rounds still carry the previous opponent: not shown.
    let opponent_board = match (pvp, s.matchup_boards.opponent_board.is_empty()) {
        (false, _) => Vec::new(),
        (true, true) => pieces(s.board.opponent_board_pieces),
        (true, false) => matchup(s.matchup_boards.opponent_board),
    };
    let (mut damage, mut opponent_damage) = (Vec::new(), Vec::new());
    for team in s.damage_tracker {
        let rows = unit_damage(team.units);
        if team.team == 0 {
            damage = rows;
        } else if pvp {
            opponent_damage = rows;
        }
    }
    TimelineRound {
        pvp,
        outcome,
        opponent: if pvp { riot_id(&s.match_info.opponent.name, &s.match_info.opponent.tag_line) } else { String::new() },
        health_before,
        health,
        gold: s.me.gold.map(whole),
        level: whole(s.me.xp.level).min(20) as u8,
        rolls: whole(s.rerolls).saturating_sub(1),
        scouting_ms: s.scouting_duration.iter().filter(|(who, _)| !who.is_empty()).map(|(_, ms)| whole(*ms)).sum(),
        board,
        opponent_board,
        bench: pieces(s.bench.bench_pieces),
        item_bench: s
            .item_bench
            .into_iter()
            .find(|b| b.summoner == me.0 && b.tag_line == me.1)
            .map(|b| b.bench_items.into_iter().filter(|i| !i.name.is_empty()).map(|i| (i.name, whole(i.count).clamp(1, MAX_ITEM_COPIES))).collect())
            .unwrap_or_default(),
        shops: s.shops.into_iter().map(shop).filter(|slots| !slots.is_empty()).collect(),
        damage,
        opponent_damage,
        standings: s.roster.player_status.iter().map(|(name, p)| Standing { riot_id: riot_id(name, &p.tag_line), health: whole(p.health) }).collect(),
        label,
    }
}

fn riot_id(name: &str, tag: &str) -> String {
    if name.is_empty() || tag.is_empty() { name.to_string() } else { format!("{name}#{tag}") }
}

/// Counts arrive as JSON numbers; a knocked-out player's health can be negative (→ 0).
fn whole(v: f64) -> u32 {
    v.round().max(0.) as u32
}

fn pieces(raw: BTreeMap<String, RawPiece>) -> Vec<PlacedUnit> {
    let mut out: Vec<PlacedUnit> = raw
        .into_iter()
        .filter(|(_, p)| !p.name.is_empty())
        .filter_map(|(key, p)| {
            // "cell_12" → 12.
            let cell = key.rsplit_once('_')?.1.parse().ok()?;
            let items = [p.item_1, p.item_2, p.item_3].into_iter().filter(|i| !i.is_empty()).collect();
            Some(PlacedUnit { cell, unit: MatchUnit { id: p.name, stars: p.level.parse().unwrap_or(1), items } })
        })
        .collect();
    out.sort_by_key(|p| p.cell);
    out
}

/// "D1" / "D_7" → board cell: row D is cells 1–7, C 8–14, B 15–21, A 22–28.
fn loc_cell(loc: &str) -> Option<u8> {
    let (row, col) = [("D", 0), ("C", 1), ("B", 2), ("A", 3)].iter().find_map(|(letter, row)| Some((*row, loc.strip_prefix(letter)?)))?;
    let col: u8 = col.trim_start_matches('_').parse().ok()?;
    (1..=COLS).contains(&col).then_some(row * COLS + col)
}

fn matchup(raw: Vec<RawMatchupUnit>) -> Vec<PlacedUnit> {
    let mut out: Vec<PlacedUnit> = raw
        .into_iter()
        .filter(|u| !u.unit.is_empty())
        .filter_map(|u| Some(PlacedUnit { cell: loc_cell(&u.loc)?, unit: MatchUnit { id: u.unit, stars: whole(u.tier).clamp(1, 4) as u8, items: u.items } }))
        .collect();
    out.sort_by_key(|p| p.cell);
    out
}

fn shop(raw: RawShop) -> Vec<ShopSlot> {
    // "slot_1".."slot_5": single digits, so key order is slot order.
    raw.shop_pieces.into_values().filter(|p| !p.name.is_empty()).map(|p| ShopSlot { unit: p.name, bought: p.bought }).collect()
}

fn unit_damage(raw: Vec<RawUnitDamage>) -> Vec<UnitDamage> {
    let mut out: Vec<UnitDamage> = raw
        .into_iter()
        .filter(|u| !u.name.is_empty())
        .map(|u| UnitDamage {
            unit: u.name,
            physical: whole(u.phy_dmg),
            magic: whole(u.mag_dmg),
            true_damage: whole(u.true_dmg),
            total: whole(u.total_dmg),
            blocked: whole(u.total_blocked),
            healed: whole(u.healed) + whole(u.shielded),
        })
        .collect();
    out.sort_by(|a, b| b.total.cmp(&a.total));
    out
}
