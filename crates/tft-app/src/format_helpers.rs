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
