//! Text / colour helpers of the "Người chơi" page: Vietnamese rank names, rank tier colours,
//! compact rating ticks for the LP chart, placement colours, queue names and relative times.

use gpui_kit::{Hsla, rgb};

pub(crate) use super::player_time_format::{format_ago, format_duration};

/// Vietnamese tier name for the first word of a Riot rank text ("GOLD II 71 LP" → "Vàng II 71 LP");
/// anything that is not an upper-case tier word (e.g. already localized) is returned unchanged.
pub(crate) fn localize_rank(text: &str) -> String {
    let (tier, rest) = text.split_once(' ').unwrap_or((text, ""));
    let name = match tier {
        "IRON" => "Sắt",
        "BRONZE" => "Đồng",
        "SILVER" => "Bạc",
        "GOLD" => "Vàng",
        "PLATINUM" => "Bạch Kim",
        "EMERALD" => "Lục Bảo",
        "DIAMOND" => "Kim Cương",
        "MASTER" => "Cao Thủ",
        "GRANDMASTER" => "Đại Cao Thủ",
        "CHALLENGER" => "Thách Đấu",
        _ => return text.to_string(),
    };
    if rest.is_empty() { name.to_string() } else { format!("{name} {rest}") }
}

/// Colour of a rank text's tier ("CHALLENGER I 774 LP" → gold); unranked → neutral grey.
pub(crate) fn rank_tier_color(text: &str) -> Hsla {
    let tier = text.split(' ').next().unwrap_or("");
    rgb(match tier {
        "IRON" => 0x7a6f6a,
        "BRONZE" => 0xa0715e,
        "SILVER" => 0x8fa0ae,
        "GOLD" => 0xd4a440,
        "PLATINUM" => 0x3fb8a8,
        "EMERALD" => 0x2fbf71,
        "DIAMOND" => 0x5a8dee,
        "MASTER" => 0xb061e0,
        "GRANDMASTER" => 0xe0505a,
        "CHALLENGER" => 0xf0c040,
        _ => 0x8a949e,
    })
    .into()
}

/// Two-letter badge text of a rank ("GRANDMASTER I 10 LP" → "GM"); unranked → "—".
pub(crate) fn rank_short(text: &str) -> &'static str {
    match text.split(' ').next().unwrap_or("") {
        "IRON" => "I",
        "BRONZE" => "B",
        "SILVER" => "S",
        "GOLD" => "G",
        "PLATINUM" => "P",
        "EMERALD" => "E",
        "DIAMOND" => "D",
        "MASTER" => "M",
        "GRANDMASTER" => "GM",
        "CHALLENGER" => "C",
        _ => "—",
    }
}

/// MetaTFT's rating number → short axis label. Below Master each tier spans 400 (4 divisions of
/// 100 LP): 1471 → "G2". Master and up share one LP ladder from 2800: 3574 → "774 LP".
pub(crate) fn rating_tick(value: f64) -> String {
    const APEX: f64 = 2800.;
    if value >= APEX {
        return format!("{:.0} LP", value - APEX);
    }
    let v = value.max(0.) as u32;
    let tier = ["I", "B", "S", "G", "P", "E", "D"].get((v / 400) as usize).copied().unwrap_or("D");
    format!("{tier}{}", 4 - (v % 400) / 100)
}

/// Placement colour: 1st gold, 2nd–4th green, 5th–8th grey.
pub(crate) fn placement_color(placement: u8) -> Hsla {
    rgb(match placement {
        1 => 0xe0a422,
        2..=4 => 0x2fa866,
        _ => 0x7d8790,
    })
    .into()
}

/// Average placement colour on the same scale (≤3.5 great, ≤4.5 okay, worse = red).
pub(crate) fn avg_place_color(avg: f64) -> Hsla {
    rgb(if avg <= 3.5 {
        0x2fa866
    } else if avg <= 4.5 {
        0xd4a440
    } else {
        0xd9534f
    })
    .into()
}

/// Medal colours for the placement strip / bars: 1st gold, 2nd silver, 3rd bronze, 4th the green of
/// `placement_color` (still a top 4, so it must not look like a loss), 5th–8th grey.
pub(crate) fn medal_color(placement: u8) -> Hsla {
    rgb(match placement {
        1 => 0xe0a422,
        2 => 0xaab4be,
        3 => 0xc07a45,
        4 => 0x2fa866,
        _ => 0x7d8790,
    })
    .into()
}

/// LP inside the current division from MetaTFT's rating number (1471 → 71; Master+ 3574 → 774).
pub(crate) fn lp_in_division(rating: i32) -> i32 {
    if rating >= 2800 { rating - 2800 } else { rating.max(0) % 100 }
}

pub(crate) fn queue_label(queue_id: u32) -> &'static str {
    match queue_id {
        1100 => "Xếp hạng",
        1090 => "Thường",
        1130 => "Siêu Tốc",
        1160 => "Song Đấu",
        _ => "Khác",
    }
}

/// "+35" / "−13" / "0".
pub(crate) fn signed_lp(delta: i32) -> String {
    match delta {
        d if d > 0 => format!("+{d}"),
        d if d < 0 => format!("−{}", -d),
        _ => "0".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localizes_tier_word_only() {
        assert_eq!(localize_rank("GOLD II 71 LP"), "Vàng II 71 LP");
        assert_eq!(localize_rank("GRANDMASTER"), "Đại Cao Thủ");
        assert_eq!(localize_rank("Vàng II"), "Vàng II");
        assert_eq!(localize_rank(""), "");
    }

    #[test]
    fn rating_ticks() {
        assert_eq!(rating_tick(1471.), "G2");
        assert_eq!(rating_tick(1200.), "G4");
        assert_eq!(rating_tick(2799.), "D1");
        assert_eq!(rating_tick(3574.), "774 LP");
        assert_eq!(rating_tick(0.), "I4");
    }

    #[test]
    fn lp_inside_division() {
        assert_eq!((lp_in_division(1471), lp_in_division(3574), lp_in_division(1400)), (71, 774, 0));
    }

    #[test]
    fn fourth_place_does_not_look_like_a_loss() {
        assert_eq!(medal_color(4), placement_color(4));
        assert_ne!(medal_color(4), medal_color(5));
        assert_eq!(medal_color(5), medal_color(8));
    }

    #[test]
    fn signed_lp_text() {
        assert_eq!(signed_lp(35), "+35");
        assert_eq!(signed_lp(-13), "−13");
        assert_eq!(signed_lp(0), "0");
        assert_eq!(rank_short("GRANDMASTER I 1 LP"), "GM");
        assert_eq!(rank_short(""), "—");
    }
}
