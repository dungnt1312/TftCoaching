//! Number formats shared by every page, so the same stat reads the same everywhere:
//! games "1.2k / 35k", rates "58%" on cards and "58.0%" in tables, placements "4.21".

/// "850", "1.2k", "35k", "1.4M".
pub fn fmt_games(games: f64) -> String {
    if games >= 1_000_000. {
        format!("{:.1}M", games / 1_000_000.)
    } else if games >= 10_000. {
        format!("{:.0}k", games / 1_000.)
    } else if games >= 1_000. {
        format!("{:.1}k", games / 1_000.)
    } else {
        format!("{games:.0}")
    }
}

/// Full game count "876,039" (tables with room for it; a comma, as decimals use a dot).
pub fn fmt_count(games: u64) -> String {
    let digits = games.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Rate 0..1 → "58%" (cards, chips).
pub fn pct(rate: f64) -> String {
    format!("{:.0}%", rate * 100.)
}

/// Rate 0..1 → "58.0%" (tables).
pub fn pct1(rate: f64) -> String {
    format!("{:.1}%", rate * 100.)
}

/// Average placement "4.21".
pub fn avg_place(place: f64) -> String {
    format!("{place:.2}")
}

/// Change of the average placement: "-0.25" (better), "+0.10", "0.00".
pub fn place_change(diff: f64) -> String {
    let rounded = (diff * 100.).round() / 100.;
    if rounded == 0. { "0.00".into() } else { format!("{rounded:+.2}") }
}

#[cfg(test)]
mod tests {
    use super::{fmt_count, place_change};

    #[test]
    fn counts_are_grouped_by_thousands() {
        assert_eq!([0, 999, 1_000, 876_039, 5_613_375].map(fmt_count), ["0", "999", "1,000", "876,039", "5,613,375"]);
    }

    #[test]
    fn place_change_is_signed_and_never_minus_zero() {
        assert_eq!(place_change(4.12 - 4.37), "-0.25");
        assert_eq!(place_change(0.104), "+0.10");
        assert_eq!(place_change(-0.004), "0.00");
    }
}
