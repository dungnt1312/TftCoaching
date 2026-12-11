//! Pro-player guides attached to a comp (`results.proComps[]` of MetaTFT's `comp_details`):
//! author, title, free-text notes (English, kept as written), the pro's own board and its
//! variations. "UNLOCKS:" note lines are split out into a chip list. The pro's "Augments" tier list
//! (a `tierlist` variation, S-D) and the guide's featured augments are kept as `CompAugment`s
//! (MetaTFT web data only, never the live game). Parsing is lenient: missing/null → empty.

use crate::comp_augments::{CompAugment, FEATURED_TIER};
use crate::metatft_raw_models::null_as_default;
use serde::Deserialize;
use std::collections::HashMap;

/// Guides kept per comp / variations kept per guide.
const MAX_GUIDES: usize = 3;
const MAX_VARIATIONS: usize = 12;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProGuide {
    /// Riot ID of the author ("Name#EUW"); may be empty.
    pub author: String,
    pub title: String,
    /// "2026-12-10" (empty when unknown).
    pub updated: String,
    /// Note lines without the "UNLOCKS:" line, markup stripped, bullet dash removed.
    pub notes: Vec<String>,
    /// Entries of the "UNLOCKS:" line, e.g. "Pyke (lvl 7 & 85 gold)".
    pub unlocks: Vec<String>,
    /// The pro's main board, by cell.
    pub board: Vec<ProUnit>,
    pub variations: Vec<ProVariation>,
    /// The guide's augment tier list (best tier first) plus its featured augments (tier "★" first).
    pub augments: Vec<CompAugment>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProVariation {
    pub title: String,
    /// Lines not already present in the guide's own notes.
    pub notes: Vec<String>,
    pub units: Vec<ProUnit>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProUnit {
    /// `DA_Vayne19`.
    pub unit: String,
    pub items: Vec<String>,
}

// ---------------------------------------------------------------- raw shapes

macro_rules! lenient {
    ($($name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? })*) => {$(
        #[derive(Debug, Default, Deserialize)]
        pub(crate) struct $name { $( #[serde(default, deserialize_with = "null_as_default")] $(#[$fm])* $f: $t, )* }
    )*};
}

lenient! {
    RawProComp { content: RawProOuter }
    RawProOuter { author: RawAuthor, metadata: RawMeta, updated_at: String, content: RawProBody }
    RawAuthor { riotid: String }
    RawMeta { title: String }
    RawProBody { notes: String, unit_positions: HashMap<String, RawPos>, variations: Vec<RawVariation>, augments: Vec<String> }
    RawVariation { title: String, #[serde(rename = "type")] kind: String, notes: String, unit_positions: HashMap<String, RawPos>, tiers: Vec<RawTier> }
    RawTier { label: String, content: Vec<RawItem> }
    RawPos { #[serde(rename = "apiName")] api_name: String, items: Vec<RawItem> }
    RawItem { #[serde(rename = "apiName")] api_name: String, #[serde(rename = "type")] kind: String }
}

// ---------------------------------------------------------------- normalizing

pub(crate) fn normalize_pro_guides(raw: Vec<RawProComp>) -> Vec<ProGuide> {
    raw.into_iter().map(|p| p.content).filter_map(guide).take(MAX_GUIDES).collect()
}

fn guide(p: RawProOuter) -> Option<ProGuide> {
    let (lines, unlocks) = split_notes(&p.content.notes);
    let board = units(&p.content.unit_positions);
    let augments = guide_augments(&p.content);
    if lines.is_empty() && unlocks.is_empty() && board.is_empty() && augments.is_empty() {
        return None;
    }
    let variations = p
        .content
        .variations
        .into_iter()
        .filter_map(|v| {
            let (mut notes, _) = split_notes(&v.notes);
            notes.retain(|l| !lines.contains(l));
            let units = units(&v.unit_positions);
            (!units.is_empty() || !notes.is_empty()).then(|| ProVariation { title: v.title.trim().to_string(), notes, units })
        })
        .take(MAX_VARIATIONS)
        .collect();
    Some(ProGuide {
        author: p.author.riotid,
        title: p.metadata.title.trim().to_string(),
        updated: p.updated_at.get(..10).unwrap_or_default().to_string(),
        notes: lines,
        unlocks,
        board,
        variations,
        augments,
    })
}

/// Featured augments first (tier "★"), then every "Augments" tier-list variation tier by tier.
fn guide_augments(body: &RawProBody) -> Vec<CompAugment> {
    let featured = body.augments.iter().map(|id| CompAugment { id: id.clone(), tier: FEATURED_TIER.to_string() });
    let listed = body
        .variations
        .iter()
        .filter(|v| v.kind == "tierlist" && v.title.to_lowercase().contains("augment"))
        .flat_map(|v| &v.tiers)
        .flat_map(|t| t.content.iter().filter(|i| i.kind == "augment" || i.kind.is_empty()).map(|i| CompAugment { id: i.api_name.clone(), tier: t.label.trim().to_uppercase() }));
    crate::comp_augments::dedupe_best_tier(featured.chain(listed).filter(|a| !a.id.is_empty()).collect())
}

/// Units ordered by cell number.
fn units(map: &HashMap<String, RawPos>) -> Vec<ProUnit> {
    let mut cells: Vec<(u32, &RawPos)> = map.iter().filter(|(_, p)| !p.api_name.is_empty()).map(|(k, p)| (k.parse().unwrap_or(u32::MAX), p)).collect();
    cells.sort_by_key(|(c, _)| *c);
    cells
        .into_iter()
        .map(|(_, p)| ProUnit { unit: p.api_name.clone(), items: p.items.iter().map(|i| i.api_name.clone()).filter(|i| !i.is_empty()).collect() })
        .collect()
}

/// Cleaned note lines + the entries of the "UNLOCKS:" line (not repeated in the lines).
fn split_notes(notes: &str) -> (Vec<String>, Vec<String>) {
    let (mut lines, mut unlocks) = (Vec::new(), Vec::new());
    for raw in notes.lines() {
        let line = strip_markup(raw);
        let line = line.trim().trim_start_matches(['-', '*', '•']).trim().trim_end_matches(';').trim();
        if line.is_empty() {
            continue;
        }
        match line.get(..8).filter(|h| h.eq_ignore_ascii_case("unlocks:")) {
            Some(_) => unlocks.extend(split_top_level_commas(&line[8..])),
            None => lines.push(line.to_string()),
        }
    }
    (lines, unlocks)
}

/// Splits "Vayne (lvl 7), Pyke (lvl 7, 85 gold)" on commas outside parentheses.
fn split_top_level_commas(s: &str) -> Vec<String> {
    let (mut out, mut depth, mut cur) = (Vec::new(), 0i32, String::new());
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            ',' | ';' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    out.push(cur);
    out.into_iter().map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect()
}

/// Drops `<tag>` markup, keeping the text between tags.
fn strip_markup(s: &str) -> String {
    let (mut out, mut in_tag) = (String::with_capacity(s.len()), false);
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_line_is_split_outside_parentheses() {
        let (lines, unlocks) = split_notes("- UNLOCKS: Vayne (lvl 7), Pyke (lvl 7 & 85 gold);\n- <b>Hold</b> Olaf;");
        assert_eq!(unlocks, ["Vayne (lvl 7)", "Pyke (lvl 7 & 85 gold)"]);
        assert_eq!(lines, ["Hold Olaf"]);
    }
}
