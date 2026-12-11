//! "Thẻ Người Chơi" + "Phong Cách Chơi" of the player page (MetaTFT-like): from the latest
//! `STYLE_GAMES` matches derive three 0..1 playstyle sliders and a few coloured tags.
//! Pure and deterministic: same matches + snapshot always give the same result.

use crate::meta_snapshot::MetaSnapshot;
use crate::player_coaching_analysis::match_meta_comp;
use crate::player_profile::PlayerMatch;
use std::collections::{BTreeMap, BTreeSet};

/// Matches (newest first) the style looks at.
pub const STYLE_GAMES: usize = 20;
const MAX_TAGS: usize = 7;
const MIN_TAGS: usize = 4;
/// Below this many games the "habit" tags (flexibility, passion, win rate) are not awarded.
const MIN_GAMES_FOR_HABITS: usize = 5;

/// Item stat keywords of `ItemInfo::stat_line` (Vietnamese UI text of MetaTFT).
const TANK_WORDS: [&str; 4] = ["Giáp", "Kháng", "Máu", "Lá chắn"];
const DAMAGE_WORDS: [&str; 5] = ["SMCK", "SMPT", "Tốc đánh", "Chí mạng", "Xuyên"];

/// Slider positions 0..=1; 0 = the left label, 1 = the right label of each row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayStyle {
    /// "Linh Hoạt" (0) ↔ "Ép Bài" (1): 1 − distinct comps / games.
    pub forcing: f32,
    /// "Đỡ Đòn" (0) ↔ "Sát Thương" (1): share of item slots on offensive units.
    pub damage: f32,
    /// "STVL" (0) ↔ "STPT" (1): AP share of the carries' item stats.
    pub ap: f32,
}

/// Colour class of a tag; the UI maps it to a colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagTone {
    Good,
    Warn,
    Neutral,
    /// Hot streak (🔥 style).
    Fire,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyleTag {
    pub text: String,
    pub tone: TagTone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerStyle {
    /// Matches looked at (≤ `STYLE_GAMES`); 0 = nothing to show.
    pub games: usize,
    pub style: PlayStyle,
    pub tags: Vec<StyleTag>,
}

/// Style of the player from `matches` (newest first; only the first `STYLE_GAMES` count).
pub fn player_style(matches: &[PlayerMatch], snapshot: &MetaSnapshot) -> PlayerStyle {
    let recent: Vec<&PlayerMatch> = matches.iter().filter(|m| m.placement > 0).take(STYLE_GAMES).collect();
    let style = play_style(&recent, snapshot);
    PlayerStyle { games: recent.len(), tags: style_tags(&recent, &style, snapshot), style }
}

fn play_style(recent: &[&PlayerMatch], snapshot: &MetaSnapshot) -> PlayStyle {
    if recent.is_empty() {
        return PlayStyle { forcing: 0.5, damage: 0.5, ap: 0.5 };
    }
    let flexibility = distinct_comps(recent, snapshot) as f32 / recent.len() as f32;
    let (damage, ap) = item_leaning(recent, snapshot);
    PlayStyle { forcing: (1. - flexibility).clamp(0., 1.), damage, ap }
}

/// Distinct boards by meta comp; an off-meta board counts as its highest-tier trait.
fn distinct_comps(recent: &[&PlayerMatch], snapshot: &MetaSnapshot) -> usize {
    let keys: BTreeSet<String> = recent
        .iter()
        .enumerate()
        .map(|(i, m)| match match_meta_comp(snapshot, m) {
            Some(comp) => format!("comp-{comp}"),
            None => match m.traits.iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))) {
                Some((id, _)) => format!("trait-{id}"),
                None => format!("unknown-{i}"),
            },
        })
        .collect();
    keys.len()
}

fn count_words(stat_line: &str, words: &[&str]) -> usize {
    words.iter().filter(|w| stat_line.contains(**w)).count()
}

/// (damage share, AP share) from the item stat lines of the final boards.
fn item_leaning(recent: &[&PlayerMatch], snapshot: &MetaSnapshot) -> (f32, f32) {
    let stat = |id: &str| snapshot.items.get(id).map(|i| i.stat_line.as_str()).unwrap_or("");
    let (mut tank_slots, mut damage_slots) = (0usize, 0usize);
    let (mut ad, mut ap) = (0usize, 0usize);
    for unit in recent.iter().flat_map(|m| m.units.iter()) {
        let tank: usize = unit.items.iter().map(|i| count_words(stat(i), &TANK_WORDS)).sum();
        let damage: usize = unit.items.iter().map(|i| count_words(stat(i), &DAMAGE_WORDS)).sum();
        // A unit is judged as a whole: its items go to the side with more matching stats.
        if tank > damage {
            tank_slots += unit.items.len();
        } else if damage > tank {
            damage_slots += unit.items.len();
        }
        // Carries = units holding at least 2 items.
        if unit.items.len() >= 2 {
            ad += unit.items.iter().map(|i| stat(i).matches("SMCK").count()).sum::<usize>();
            ap += unit.items.iter().map(|i| stat(i).matches("SMPT").count()).sum::<usize>();
        }
    }
    let share = |a: usize, b: usize| if a + b == 0 { 0.5 } else { a as f32 / (a + b) as f32 };
    (share(damage_slots, tank_slots), share(ap, ad))
}

/// Length of the run of matching placements from the newest match.
fn streak(recent: &[&PlayerMatch], good: bool) -> usize {
    recent.iter().take_while(|m| (m.placement <= 4) == good).count()
}

/// Most played trait: (id, games it appeared in); ties → smallest id.
fn favourite_trait(recent: &[&PlayerMatch]) -> Option<(String, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for m in recent {
        for id in m.traits.iter().map(|(id, _)| id.as_str()).collect::<BTreeSet<_>>() {
            *counts.entry(id).or_default() += 1;
        }
    }
    counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0))).map(|(id, n)| (id.to_string(), n))
}

fn style_tags(recent: &[&PlayerMatch], style: &PlayStyle, snapshot: &MetaSnapshot) -> Vec<StyleTag> {
    let games = recent.len();
    if games == 0 {
        return Vec::new();
    }
    let n = games as f64;
    let wins = recent.iter().filter(|m| m.placement == 1).count();
    let avg = recent.iter().map(|m| m.placement as f64).sum::<f64>() / n;
    let top4 = recent.iter().filter(|m| m.placement <= 4).count() as f64 / n;
    let lp: i32 = recent.iter().filter_map(|m| m.lp_delta).sum();
    let habits = games >= MIN_GAMES_FOR_HABITS;
    let flexibility = 1. - style.forcing;
    let mut tags: Vec<StyleTag> = Vec::new();
    let tag = |text: String, tone: TagTone| StyleTag { text, tone };

    if habits && flexibility >= 0.6 {
        tags.push(tag("Linh Hoạt".into(), TagTone::Good));
    } else if habits && flexibility <= 0.3 {
        tags.push(tag("Ép Bài".into(), TagTone::Neutral));
    }
    if let Some((id, _)) = favourite_trait(recent).filter(|(_, played)| habits && *played as f64 / n >= 0.4) {
        tags.push(tag(format!("Đam Mê {}", snapshot.trait_name(&id)), TagTone::Good));
    }
    if habits && wins as f64 / n >= 0.3 {
        tags.push(tag("Thắng Là Dễ".into(), TagTone::Good));
    }
    if wins >= 3 {
        tags.push(tag("Nhà Vô Địch".into(), TagTone::Good));
    }
    if streak(recent, true) >= 3 {
        tags.push(tag("Chuỗi Thắng".into(), TagTone::Fire));
    } else if streak(recent, false) >= 3 {
        tags.push(tag("Chuỗi Thua".into(), TagTone::Warn));
    }
    if avg <= 3.5 {
        tags.push(tag("Trùm Cuối".into(), TagTone::Good));
    }
    if lp > 0 {
        tags.push(tag("Leo Rank".into(), TagTone::Good));
    } else if lp < 0 {
        tags.push(tag("Tụt Rank".into(), TagTone::Warn));
    }
    // Fill up to the minimum with neutral summaries so the card never looks empty.
    for (text, tone, cond) in [
        ("Ổn Định", TagTone::Neutral, avg <= 4.5 && top4 >= 0.5),
        ("Cân Bằng", TagTone::Neutral, flexibility > 0.3 && flexibility < 0.6),
        ("Cần Cải Thiện", TagTone::Warn, avg > 4.5),
    ] {
        if tags.len() < MIN_TAGS && cond {
            tags.push(tag(text.to_string(), tone));
        }
    }
    tags.truncate(MAX_TAGS);
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_snapshot::{ItemInfo, TraitInfo};
    use crate::player_profile::MatchUnit;

    fn snapshot() -> MetaSnapshot {
        let mut s = MetaSnapshot::default();
        let item = |stat: &str| ItemInfo { stat_line: stat.to_string(), ..Default::default() };
        s.items.insert("ie".into(), item("35% SMCK · 35% Chí mạng"));
        s.items.insert("rod".into(), item("50% SMPT"));
        s.items.insert("warmog".into(), item("1000 Máu"));
        s.items.insert("bramble".into(), item("60 Giáp"));
        s.traits.insert("T_Rapper".into(), TraitInfo { name: "Rapper".into(), ..Default::default() });
        s
    }

    fn game(placement: u8, trait_id: &str, items: &[&str]) -> PlayerMatch {
        PlayerMatch {
            placement,
            traits: vec![(trait_id.to_string(), 2)],
            units: vec![MatchUnit { id: "u".into(), stars: 2, items: items.iter().map(|s| s.to_string()).collect() }],
            ..Default::default()
        }
    }

    #[test]
    fn no_matches_gives_no_tags_and_centered_sliders() {
        let r = player_style(&[], &snapshot());
        assert_eq!((r.games, r.tags.len()), (0, 0));
        assert_eq!(r.style, PlayStyle { forcing: 0.5, damage: 0.5, ap: 0.5 });
    }

    #[test]
    fn same_trait_every_game_is_forcing_and_a_passion() {
        let ms: Vec<PlayerMatch> = (0..10).map(|_| game(5, "T_Rapper", &[])).collect();
        let r = player_style(&ms, &snapshot());
        assert!((r.style.forcing - 0.9).abs() < 1e-6);
        assert!(r.tags.iter().any(|t| t.text == "Ép Bài"));
        assert!(r.tags.iter().any(|t| t.text == "Đam Mê Rapper"));
        assert!(r.tags.iter().any(|t| t.text == "Cần Cải Thiện" || t.tone == TagTone::Warn));
    }

    #[test]
    fn varied_boards_are_flexible() {
        let ms: Vec<PlayerMatch> = (0..10).map(|i| game(3, &format!("T_{i}"), &[])).collect();
        let r = player_style(&ms, &snapshot());
        assert!(r.style.forcing < 0.05);
        assert_eq!(r.tags[0], StyleTag { text: "Linh Hoạt".into(), tone: TagTone::Good });
    }

    #[test]
    fn items_decide_damage_and_ap_sliders() {
        let ms = vec![game(2, "a", &["rod", "rod", "ie"]), game(2, "b", &["warmog", "bramble"])];
        let r = player_style(&ms, &snapshot());
        // 3 offensive slots vs 2 defensive; AP 2 vs AD 1.
        assert!((r.style.damage - 0.6).abs() < 1e-6, "{}", r.style.damage);
        assert!((r.style.ap - 2. / 3.).abs() < 1e-6, "{}", r.style.ap);
    }

    #[test]
    fn streaks_wins_and_lp_tags() {
        let mut ms: Vec<PlayerMatch> = vec![game(1, "a", &[]), game(2, "b", &[]), game(1, "c", &[]), game(1, "d", &[]), game(7, "e", &[])];
        ms[0].lp_delta = Some(30);
        let r = player_style(&ms, &snapshot());
        let names: Vec<&str> = r.tags.iter().map(|t| t.text.as_str()).collect();
        for want in ["Thắng Là Dễ", "Nhà Vô Địch", "Chuỗi Thắng", "Trùm Cuối", "Leo Rank"] {
            assert!(names.contains(&want), "{want} in {names:?}");
        }
        assert_eq!(r.tags.iter().find(|t| t.text == "Chuỗi Thắng").unwrap().tone, TagTone::Fire);
        assert!(r.tags.len() <= MAX_TAGS);
        assert_eq!(player_style(&ms, &snapshot()), r, "deterministic");
    }

    #[test]
    fn losing_streak_and_only_recent_games_count() {
        let mut ms: Vec<PlayerMatch> = (0..3).map(|_| game(8, "a", &[])).collect();
        ms.extend((0..30).map(|i| game(1, &format!("t{i}"), &[])));
        let r = player_style(&ms, &snapshot());
        assert_eq!(r.games, STYLE_GAMES);
        assert!(r.tags.iter().any(|t| t.text == "Chuỗi Thua" && t.tone == TagTone::Warn));
    }
}
