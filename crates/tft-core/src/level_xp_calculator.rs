//! "How much gold to level up" maths for the Tools page. PER-SET constant: `XP_TO_NEXT`
//! (Set 14+ values: dotesports "champion pool, shop odds" article); update when Riot retunes it.

/// XP needed to go from level `n` to `n + 1`, index `n - 1` (levels 1..=9).
pub const XP_TO_NEXT: [u32; 9] = [2, 2, 6, 10, 20, 36, 48, 76, 84];
/// Highest level.
pub const TOP_LEVEL: u8 = 10;
/// Gold buys XP in chunks: 4 gold = 4 XP.
pub const BUY_XP_GOLD: u32 = 4;
/// Passive XP at the end of each round (from level 2 on).
pub const PASSIVE_XP_PER_ROUND: u32 = 2;

/// XP still missing to reach `target` from `level` with `xp` already in the bar.
/// `None` when `level`/`target` are out of 1..=10 or target is not above level.
pub fn xp_to_reach(level: u8, xp: u32, target: u8) -> Option<u32> {
    if level < 1 || target > TOP_LEVEL || target <= level {
        return None;
    }
    let need: u32 = XP_TO_NEXT[usize::from(level - 1)..usize::from(target - 1)].iter().sum();
    Some(need.saturating_sub(xp))
}

/// Gold to buy `xp` XP (rounded up to whole 4-XP buys), after `rounds` rounds of passive XP.
pub fn gold_for_xp(xp: u32, rounds: u32) -> u32 {
    let left = xp.saturating_sub(rounds * PASSIVE_XP_PER_ROUND);
    left.div_ceil(BUY_XP_GOLD) * BUY_XP_GOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_between_levels() {
        assert_eq!(xp_to_reach(5, 0, 6), Some(20));
        assert_eq!(xp_to_reach(5, 7, 6), Some(13));
        assert_eq!(xp_to_reach(6, 10, 8), Some(36 + 48 - 10));
        assert_eq!(xp_to_reach(8, 100, 9), Some(0));
    }

    #[test]
    fn invalid_targets_are_none() {
        assert_eq!(xp_to_reach(8, 0, 8), None);
        assert_eq!(xp_to_reach(8, 0, 11), None);
        assert_eq!(xp_to_reach(0, 0, 3), None);
    }

    #[test]
    fn gold_rounds_up_to_buys_and_uses_passive_xp() {
        assert_eq!(gold_for_xp(20, 0), 20);
        assert_eq!(gold_for_xp(21, 0), 24);
        assert_eq!(gold_for_xp(20, 3), 16);
        assert_eq!(gold_for_xp(20, 10), 0);
    }
}
