//! Habit numbers of `player_coaching_analysis`: final level, board fill / upgrades, loose
//! components and carry builds vs the champion's most played items. Pure, over already-filtered
//! matches (known placement, coached queues).

use crate::meta_snapshot::{ItemKind, MetaSnapshot};
use crate::player_coaching_analysis::{BoardStats, ItemStats, LevelStats};
use crate::player_profile::PlayerMatch;

/// A carry build "follows the meta" when this many of its items are among the champion's most
/// played items.
const META_BUILD_MIN_SHARED: usize = 2;
/// How many of a champion's most played items count as "meta" for the check above.
const META_BUILD_TOP_ITEMS: usize = 8;
/// Thief's Gloves hands out random items every round, so its holder's items are not a build the
/// player chose. Its api name has kept this stem since Set 1; a renamed item just isn't skipped.
const RANDOM_ITEMS_HOLDER_STEM: &str = "ThiefsGloves";

pub(crate) fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0., 0usize), |(s, n), v| (s + v, n + 1));
    if n == 0 { 0. } else { sum / n as f64 }
}

pub(crate) fn level_stats(matches: &[PlayerMatch]) -> LevelStats {
    let top4 = || matches.iter().filter(|m| (1..=4).contains(&m.placement));
    let bot4 = || matches.iter().filter(|m| m.placement >= 5);
    let rounds = |it: &mut dyn Iterator<Item = &PlayerMatch>| mean(it.filter(|m| m.last_round > 0).map(|m| m.last_round as f64));
    LevelStats {
        avg_top4: mean(top4().map(|m| m.level as f64)),
        avg_bot4: mean(bot4().map(|m| m.level as f64)),
        bot4_at_7_or_lower: bot4().filter(|m| m.level > 0 && m.level <= 7).count() as u32,
        avg_last_round_top4: rounds(&mut top4()),
        avg_last_round_bot4: rounds(&mut bot4()),
    }
}

pub(crate) fn board_stats(matches: &[PlayerMatch]) -> BoardStats {
    let with_units: Vec<&PlayerMatch> = matches.iter().filter(|m| !m.units.is_empty()).collect();
    BoardStats {
        games_with_empty_slots: with_units.iter().filter(|m| m.level > 0 && m.units.len() < m.level as usize).count() as u32,
        avg_upgraded_share: mean(with_units.iter().map(|m| m.units.iter().filter(|u| u.stars >= 2).count() as f64 / m.units.len() as f64)),
    }
}

pub(crate) fn item_stats(snapshot: &MetaSnapshot, matches: &[PlayerMatch]) -> ItemStats {
    let kind = |id: &str| snapshot.items.get(id).map(|i| i.kind);
    let mut stats = ItemStats::default();
    for m in matches {
        if m.units.iter().flat_map(|u| &u.items).any(|i| kind(i) == Some(ItemKind::Component)) {
            stats.games_with_loose_components += 1;
        }
        for unit in &m.units {
            if unit.items.iter().any(|i| i.contains(RANDOM_ITEMS_HOLDER_STEM)) {
                continue;
            }
            let completed: Vec<String> = unit.items.iter().filter(|i| kind(i) == Some(ItemKind::Completed)).cloned().collect();
            if completed.len() < 3 {
                continue;
            }
            let Some(best) = snapshot.units.get(&unit.id).map(|u| &u.best_items).filter(|b| !b.is_empty()) else { continue };
            let top: Vec<String> = best.iter().take(META_BUILD_TOP_ITEMS).cloned().collect();
            stats.carry_builds += 1;
            if completed.iter().filter(|i| top.contains(i)).count() >= META_BUILD_MIN_SHARED {
                stats.carry_builds_meta += 1;
            } else if stats.off_meta_examples.len() < 3 {
                stats.off_meta_examples.push((unit.id.clone(), completed, top.into_iter().take(3).collect()));
            }
        }
    }
    stats
}
