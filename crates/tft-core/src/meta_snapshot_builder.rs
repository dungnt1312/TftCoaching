//! Builds a `MetaSnapshot` from one MetaTFT download: lookup → names/icons/recipes/breakpoints,
//! comps + comp stats → ranked comps, unit/item/trait placement tables → per-entity stats,
//! augment tier list → tiers. Pure; tested against trimmed real responses.

use crate::meta_snapshot::*;
use crate::meta_stats_filter::StatsFilter;
use crate::metatft_raw_lookup::{RawCurves, RawLookup, RawLookupItem, RawLookupUnit, RawUnitAbility};
use crate::metatft_raw_models::{RawCluster, RawPlacesStats, RawSources, RawTrendDay};
use std::collections::HashMap;
use serde_json::Value;

/// Comps / champions / items seen in fewer games than this are dropped (noise).
const MIN_GAMES: f64 = 200.;

fn split_list(s: &str) -> Vec<String> {
    s.split(',').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// "DA_Jazz19_2" → ("DA_Jazz19", 2).
pub fn split_trait_tier(s: &str) -> (String, u8) {
    match s.rsplit_once('_') {
        Some((name, tier)) if !tier.is_empty() && tier.chars().all(|c| c.is_ascii_digit()) => (name.to_string(), tier.parse().unwrap_or(1)),
        _ => (s.to_string(), 1),
    }
}

/// Lookup rows a description may reference: `curveValues` first, then `curveTable`.
#[derive(Clone, Copy)]
struct Curves<'a>(Option<(&'a RawCurves, &'a RawCurves)>);

impl Curves<'_> {
    /// Value of `row` at `column`: exact entry, else linear interpolation (clamped at the ends)
    /// like the game's curve tables. `None` when the row is unknown or malformed.
    fn value(&self, row: &str, column: f64) -> Option<f64> {
        let (values, table) = self.0?;
        let entries = values.get(row).or_else(|| table.get(row))?.as_array()?;
        let mut pairs: Vec<(f64, f64)> = entries
            .iter()
            .filter_map(|e| {
                let pair = e.as_array()?;
                Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
            })
            .collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = (*pairs.first()?, *pairs.last()?);
        if column <= first.0 {
            return Some(first.1);
        }
        if column >= last.0 {
            return Some(last.1);
        }
        pairs.windows(2).find(|w| column >= w[0].0 && column <= w[1].0).map(|w| {
            let span = w[1].0 - w[0].0;
            if span <= 0. { w[1].1 } else { w[0].1 + (w[1].1 - w[0].1) * (column - w[0].0) / span }
        })
    }
}

/// Attribute value of a tag body (`row="X" column="2"`), name matched case-insensitively and only
/// at a word start (so `row` never matches `fallbackRow`).
fn tag_attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{key}=\"");
    let mut from = 0;
    while let Some(i) = lower[from..].find(&needle) {
        let at = from + i;
        if at > 0 && lower.as_bytes()[at - 1].is_ascii_whitespace() {
            let value = &tag[at + needle.len()..];
            return value.find('"').map(|end| &value[..end]);
        }
        from = at + needle.len();
    }
    None
}

/// 0.25 → "0.25", 12.000000000000002 → "12".
fn fmt_value(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Short Vietnamese stat names for the `icon.X` ids used by MetaTFT markup; unknown ids add nothing.
fn icon_label(id: &str) -> Option<&'static str> {
    Some(match id.trim().to_ascii_lowercase().trim_start_matches("icon.") {
        "ad" => "SMCK",
        "ap" => "SMPT",
        "as" => "TĐĐ",
        "armor" => "Giáp",
        "mr" => "Kháng phép",
        "health" => "Máu",
        "manaregen" => "Hồi năng lượng",
        "critchance" => "Tỉ lệ chí mạng",
        "critdmg" => "ST chí mạng",
        "dura" => "Giảm sát thương",
        "damageamp" => "Sát thương gây ra",
        "omnivamp" => "Hút máu",
        "coin" => "vàng",
        _ => return None,
    })
}

fn icon_labels(icons: &str) -> String {
    icons.split(',').filter_map(icon_label).collect::<Vec<_>>().join("/")
}

/// One `<...>` tag → its replacement text (curve tables become numbers, everything else vanishes).
fn render_tag(tag: &str, curves: Curves, default_column: f64) -> String {
    let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
    match name.as_str() {
        "tftcurvetable" => {
            let Some(row) = tag_attr(tag, "row") else { return String::new() };
            let column = tag_attr(tag, "column").and_then(|c| c.trim().parse::<f64>().ok()).unwrap_or(default_column);
            let Some(v) = curves.value(row, column) else { return String::new() };
            let format = tag_attr(tag, "format").unwrap_or("").to_ascii_lowercase();
            let mut text = match format.as_str() {
                "percent" | "p" => format!("{}%", fmt_value(v * 100.)),
                "percentminusone" => format!("{}%", fmt_value((v - 1.) * 100.)),
                "invertedpercent" => format!("{}%", fmt_value((1. - v) * 100.)),
                "minus1" => fmt_value(v - 1.),
                _ => fmt_value(v),
            };
            if let Some(label) = tag_attr(tag, "icon").map(icon_labels).filter(|l| !l.is_empty()) {
                text = format!("{text} {label}");
            }
            text
        }
        "img" => format!(" {} ", tag_attr(tag, "id").and_then(icon_label).unwrap_or("")),
        _ => " ".to_string(),
    }
}

/// Replaces MetaTFT's `<TFTCurveTable row=.. column=.. format=../>` markup with the numbers from
/// `curves` ("percent" → ×100 + "%"), drops every other tag, `{Loc.Key}` placeholders and extra
/// whitespace. A value that cannot be found disappears (never a raw tag in the UI).
/// `default_column` is used when the tag has no `column` (the tier index in a trait effect line).
fn resolve_markup(s: &str, curves: Curves, default_column: f64) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            rest = "";
            break;
        };
        out.push_str(&render_tag(&after[..end], curves, default_column));
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    // `{Set19.Unit.X.Tooltip.Dim3}` style localisation placeholders carry no text.
    let mut cleaned = String::with_capacity(out.len());
    let mut depth = 0u32;
    for c in out.chars() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => cleaned.push(c),
            _ => {}
        }
    }
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    // Tags replaced by nothing can leave "X ," behind.
    joined.replace(" ,", ",").replace(" ;", ";").replace(" .", ".")
}

/// Markup-only strip (no numbers available): used where a description has no curve data.
pub fn plain_text(s: &str) -> String {
    resolve_markup(s, Curves(None), 1.)
}

/// Description with its numbers filled in from the entry's own curves.
fn describe(desc: &str, values: &RawCurves, table: &RawCurves) -> String {
    resolve_markup(desc, Curves(Some((values, table))), 1.)
}

/// Star-scaled values at most this many times the 1★ value are real; MetaTFT pads the 3★ slot of
/// units that cannot reach 3★ with placeholders (5999, 12000, ...).
const MAX_PLAUSIBLE_STAR_RATIO: f64 = 20.;

/// "25/38/124" for per-star numbers; one number when every star is equal. A placeholder 3★
/// value (see `MAX_PLAUSIBLE_STAR_RATIO`) is left out. Empty when `stars` is.
fn join_stars(mut stars: Vec<(f64, String)>) -> String {
    if stars.len() == 3 && stars[0].0 > 0. && stars[2].0 / stars[0].0 > MAX_PLAUSIBLE_STAR_RATIO {
        stars.pop();
    }
    let mut texts: Vec<String> = stars.into_iter().map(|(_, t)| t).collect();
    if texts.iter().all(|t| *t == texts[0]) {
        texts.truncate(1);
    }
    texts.join("/")
}

/// 1★/2★/3★ numbers of an ability attribute (`attributeValues[id]` = `[1★, 2★, 3★, 4★]`).
fn attribute_stars(attrs: &HashMap<String, Value>, id: &str) -> String {
    let Some(values) = attrs.get(id).and_then(Value::as_array) else { return String::new() };
    let stars = values.iter().take(3).map_while(Value::as_f64).map(|v| (v, fmt_value(v))).collect();
    join_stars(stars)
}

/// Replaces the tags whose value depends on the star level with plain "a/b/c" text:
/// `<TFTAttribute attributeID=X/>` and `<TFTCurveTable row=R/>` without a `column`. Every other
/// tag is kept verbatim for `resolve_markup`.
fn fill_star_values(s: &str, curves: Curves, attrs: &HashMap<String, Value>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            rest = &rest[start..];
            break;
        };
        let tag = &after[..end];
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
        let filled = match name.as_str() {
            "tftattribute" => Some(tag_attr(tag, "attributeid").map(|id| attribute_stars(attrs, id)).unwrap_or_default()),
            "tftcurvetable" if tag_attr(tag, "column").is_none() => tag_attr(tag, "row").map(|row| {
                let stars = (1..=3)
                    .map_while(|c| curves.value(row, c as f64).map(|v| (v, render_tag(tag, curves, c as f64))))
                    .collect();
                join_stars(stars)
            }),
            _ => None,
        };
        match filled {
            Some(text) => out.push_str(&text),
            None => {
                out.push('<');
                out.push_str(tag);
                out.push('>');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Ability text with per-star numbers; one paragraph per source line, joined by "\n".
fn describe_ability(text: &str, curves: Curves, attrs: &HashMap<String, Value>) -> String {
    let filled = fill_star_values(text, curves, attrs);
    filled.lines().map(|l| resolve_markup(l, curves, 1.)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Item `statLine` → "35% SMCK · 35% Chí mạng": one entry per curve tag, unknown rows skipped.
fn stat_line(s: &str, values: &RawCurves, table: &RawCurves) -> String {
    let curves = Curves(Some((values, table)));
    let mut parts = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end];
        if tag.to_ascii_lowercase().starts_with("tftcurvetable") {
            let text = render_tag(tag, curves, 1.);
            if !text.is_empty() {
                parts.push(text);
            }
        }
        rest = &after[end + 1..];
    }
    parts.join(" · ")
}

fn unit_ability(unit: &RawLookupUnit, ability: &RawUnitAbility) -> AbilityInfo {
    let curves = Curves(Some((&unit.curve_values, &unit.curve_table)));
    let attrs = &ability.attribute_values;
    let footer = ability
        .footer
        .iter()
        .filter(|f| f.show != Some(false))
        .filter_map(|f| {
            // The line's own rows win over the unit's.
            let mut values = unit.curve_values.clone();
            values.extend(f.curve_values.iter().map(|(k, v)| (k.clone(), v.clone())));
            let line = describe_ability(&f.desc, Curves(Some((&values, &unit.curve_table))), attrs);
            (!line.is_empty()).then_some(line)
        })
        .collect();
    AbilityInfo { name: ability.name.clone(), desc: describe_ability(&ability.desc, curves, attrs), footer }
}

/// 1★ base stats; `None` when the lookup has no stats block.
fn unit_stats(raw: &HashMap<String, Value>) -> Option<UnitBaseStats> {
    if raw.is_empty() {
        return None;
    }
    let get = |k: &str| raw.get(k).and_then(Value::as_f64).unwrap_or(0.);
    Some(UnitBaseStats {
        hp: get("hp"),
        damage: get("damage"),
        armor: get("armor"),
        magic_resist: get("magicResist"),
        attack_speed: get("attackSpeed"),
        range: get("range"),
        mana: get("mana"),
        initial_mana: get("initialMana"),
        crit_chance: get("critChance"),
    })
}

/// "(4) +30% SMPT" → "+30% SMPT"; the breakpoint is stored separately.
fn strip_breakpoint_prefix(s: &str) -> &str {
    let t = s.trim_start();
    match t.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => rest.trim_start(),
        _ => t,
    }
}

/// "Gun Goddess" → "gun-goddess" (MetaTFT trait icon file stem).
fn slug(s: &str) -> String {
    let lower: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    lower.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

fn item_kind(item: &RawLookupItem) -> ItemKind {
    let id = item.api_name.as_str();
    let tagged = |t: &str| item.tags.iter().any(|tag| tag.contains(t));
    if id.contains("_Component_") {
        ItemKind::Component
    } else if id.contains("Emblem") {
        ItemKind::Emblem
    } else if id.contains("Radiant") {
        ItemKind::Radiant
    } else if id.contains("Artifact") || tagged("Artifact") {
        ItemKind::Artifact
    } else if item.composition.len() == 2 {
        ItemKind::Completed
    } else {
        ItemKind::Other
    }
}

/// Unlock conditions as plain text (markup stripped); `None` when there is nothing to show.
fn unit_unlock(raw: &crate::metatft_raw_lookup::RawUnitUnlock) -> Option<crate::meta_snapshot::UnitUnlock> {
    let clean = |t: &str| strip_markup(t).split_whitespace().collect::<Vec<_>>().join(" ");
    let mut conditions: Vec<String> = raw.conditions.iter().map(|c| clean(&c.text)).filter(|t| !t.is_empty()).collect();
    if conditions.is_empty() {
        conditions = raw.manual_conditions.split(" / ").map(clean).filter(|t| !t.is_empty()).collect();
    }
    let level_required = raw.level_required.filter(|l| *l >= 1. && *l <= 20.).map(|l| l as u8);
    (!conditions.is_empty() || level_required.is_some()).then_some(crate::meta_snapshot::UnitUnlock { level_required, conditions })
}

/// Drops `<...>` tags (icons, curve-table refs) from lookup text.
fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Forms the lookup lists without a Team Planner id (Nidalee's cougar, an evolved Seraphine) take
/// the id of the champion with the same name, when that name has exactly one id (the two Akalis
/// keep their own).
fn share_planner_codes_by_name(units: &mut HashMap<String, UnitInfo>) {
    let mut by_name: HashMap<String, Option<u16>> = HashMap::new();
    for unit in units.values() {
        if let Some(code) = unit.planner_code {
            // A second, different id for the same name makes the name ambiguous (None).
            by_name.entry(unit.name.clone()).and_modify(|known| *known = known.filter(|k| *k == code)).or_insert(Some(code));
        }
    }
    for unit in units.values_mut().filter(|u| u.planner_code.is_none()) {
        unit.planner_code = by_name.get(&unit.name).copied().flatten();
    }
}

fn install_lookup(snapshot: &mut MetaSnapshot, lookup: RawLookup) {
    for unit in lookup.units {
        let ability = unit.ability.as_ref().map(|a| unit_ability(&unit, a));
        let stats = unit_stats(&unit.stats);
        let role = lookup.roles.get(&unit.role).and_then(Value::as_str).unwrap_or_default().to_string();
        let name = if unit.name.is_empty() { pretty_id(&unit.api_name) } else { unit.name };
        let unlock = unit.unlock.as_ref().and_then(unit_unlock);
        let planner_code = unit.code_value.filter(|c| c.fract() == 0. && (1. ..=4095.).contains(c)).map(|c| c as u16);
        let info = UnitInfo { name, cost: unit.cost.unwrap_or(1.).clamp(0., 255.) as u8, traits: unit.trait_api_names, ability, stats, role, unlock, planner_code, ..Default::default() };
        for asset in unit.asset_names {
            snapshot.units.insert(asset, info.clone());
        }
        snapshot.units.entry(unit.api_name).or_insert(info);
    }
    share_planner_codes_by_name(&mut snapshot.units);
    for t in lookup.traits {
        let en = if t.en_name.is_empty() { t.name.clone() } else { t.en_name };
        let breakpoints = t.effects.iter().map(|e| e.min_units).filter(|n| *n > 0).collect();
        let effects = t
            .effects
            .iter()
            .enumerate()
            .filter(|(_, e)| e.min_units > 0)
            .filter_map(|(i, e)| {
                let curves = Curves(Some((&t.curve_values, &t.curve_table)));
                let text = resolve_markup(&e.desc, curves, (i + 1) as f64);
                let text = strip_breakpoint_prefix(&text);
                (!text.is_empty()).then(|| (e.min_units, text.to_string()))
            })
            .collect();
        // The lowercased icon name is the CDN file for every trait; the English slug is a fallback.
        let icon_slug = if t.icon.is_empty() { slug(&en) } else { t.icon.to_lowercase() };
        let desc = describe(&t.desc, &t.curve_values, &t.curve_table);
        snapshot.traits.insert(t.api_name, TraitInfo { name: t.name, icon_slug, desc, breakpoints, effects });
    }
    for item in lookup.items {
        let kind = item_kind(&item);
        let stat_line = stat_line(&item.stat_line, &item.curve_values, &item.curve_table);
        snapshot.items.insert(
            item.api_name,
            ItemInfo { name: item.name, recipe: item.composition, desc: describe(&item.desc, &item.curve_values, &item.curve_table), kind, stat_line },
        );
    }
    for a in lookup.augments {
        snapshot.augments.insert(a.api_name, AugmentInfo { name: a.name, desc: describe(&a.desc, &a.curve_values, &a.curve_table), icon_file: a.icon.to_lowercase(), rarity: a.rarity });
    }
}

/// Placement table → per-id stats, best first; play rate = games / total boards.
fn entity_stats(table: &RawPlacesStats, total_boards: f64) -> Vec<EntityStat> {
    let mut rows: Vec<EntityStat> = table
        .results
        .iter()
        .filter_map(|r| {
            let stats = stats_from_places(&r.places)?;
            (stats.games >= MIN_GAMES).then(|| EntityStat { id: r.key().to_string(), stats, play_rate: rate(stats.games, total_boards) })
        })
        .collect();
    rows.sort_by(|a, b| a.stats.avg_place.total_cmp(&b.stats.avg_place));
    rows
}

fn rate(games: f64, total: f64) -> f64 {
    if total > 0. { (games / total).min(1.) } else { 0. }
}

pub fn build_snapshot(raw: RawSources, fetched_at_ms: u64, filter: StatsFilter) -> MetaSnapshot {
    let mut snapshot = MetaSnapshot {
        format_version: SNAPSHOT_FORMAT_VERSION,
        patch: format!("{}{}", raw.patch.patch, raw.patch.b_patch_version),
        set_name: raw.comps.results.data.tft_set.clone(),
        fetched_at_ms,
        filter,
        ..Default::default()
    };
    install_lookup(&mut snapshot, raw.lookup);
    for (unit, entry) in raw.unit_items.units {
        if let Some(info) = snapshot.units.get_mut(&unit) {
            info.best_items = entry.items.into_iter().map(|i| i.item_name).filter(|i| !i.is_empty()).collect();
        }
    }

    // Every board has one comp: the comp table's total is the number of boards in the sample.
    let comp_stats: HashMap<String, CompStats> =
        raw.comp_stats.results.iter().filter_map(|s| stats_from_places(&s.places).map(|st| (s.cluster.clone(), st))).collect();
    let total_boards: f64 = comp_stats.values().map(|s| s.games).sum();

    snapshot.unit_stats = entity_stats(&raw.unit_stats, total_boards);
    snapshot.item_stats = entity_stats(&raw.item_stats, total_boards);
    snapshot.trait_stats = entity_stats(&raw.trait_stats, total_boards)
        .into_iter()
        .map(|e| {
            let (id, tier) = split_trait_tier(&e.id);
            TraitStat { id, tier, stats: e.stats, play_rate: e.play_rate }
        })
        .collect();
    snapshot.augment_tiers = raw
        .augment_tiers
        .content
        .content
        .tier_list
        .into_iter()
        .map(|t| AugmentTier { label: t.label, color: t.color, augments: t.content.into_iter().map(|e| e.id).filter(|id| !id.is_empty()).collect() })
        .filter(|t| !t.augments.is_empty())
        .collect();

    // One lobby = 8 boards; a comp's pick rate is its average number of copies per lobby.
    let lobbies = total_boards / 8.;
    let mut comps: Vec<MetaComp> = raw
        .comps
        .results
        .data
        .cluster_details
        .into_iter()
        .filter_map(|(id, cluster)| {
            let stats = comp_stats.get(&id).copied().or_else(|| {
                cluster.overall.as_ref().map(|o| CompStats { games: o.count, avg_place: o.avg, top4: 0., win: 0. })
            })?;
            // MetaTFT skips clusters without a real centre (largest unit weight below 1).
            let hollow = !cluster.centroid.is_empty() && cluster.centroid.iter().all(|w| *w < 1.);
            (stats.games >= MIN_GAMES && !hollow).then(|| build_comp(&snapshot, id, cluster, stats, lobbies))
        })
        .collect();
    comps.sort_by(|a, b| a.stats.avg_place.total_cmp(&b.stats.avg_place));
    finalize_comps(&mut comps);
    snapshot.comps = comps;
    snapshot
}

/// Fills the fields that are relative to the other comps of this snapshot (nothing absolute, so
/// it holds for any set): tier cut-offs = 10% / 35% / 70% marks of the mainstream comps' average placement (S / A / B / C;
/// situational comps get the tier their own average would have earned); difficulty = quartiles of
/// the difficulty scores (lowest quarter hard, highest quarter easy).
fn finalize_comps(comps: &mut [MetaComp]) {
    let mut avgs: Vec<f64> = comps.iter().filter(|c| !c.situational).map(|c| c.stats.avg_place).collect();
    if avgs.is_empty() {
        avgs = comps.iter().map(|c| c.stats.avg_place).collect();
    }
    avgs.sort_by(f64::total_cmp);
    let cut = |frac: f64| avgs.get(((avgs.len() as f64 * frac).ceil() as usize).clamp(1, avgs.len().max(1)) - 1).copied().unwrap_or(f64::MAX);
    let (s, a, b) = (cut(0.10), cut(0.35), cut(0.70));
    let mut scores: Vec<f64> = comps.iter().filter_map(|c| c.difficulty).collect();
    scores.sort_by(f64::total_cmp);
    let quartile = |q: usize| scores.get(scores.len() * q / 4).copied();
    let (hard_below, easy_from) = (quartile(1), quartile(3));
    for c in comps {
        let avg = c.stats.avg_place;
        c.tier = if avg <= s { CompTier::S } else if avg <= a { CompTier::A } else if avg <= b { CompTier::B } else { CompTier::C };
        c.difficulty_level = c.difficulty.zip(hard_below).zip(easy_from).map(|((d, lo), hi)| {
            if d < lo && lo < hi {
                Difficulty::Hard
            } else if d >= hi && lo < hi {
                Difficulty::Easy
            } else {
                Difficulty::Medium
            }
        });
    }
}

/// Average placement of the last 3 days minus that of the days before (game-count weighted, so
/// the partial first/last days weigh little). `None` with fewer than 4 days or thin samples.
pub fn trend_delta(days: &[RawTrendDay]) -> Option<f64> {
    const MIN_SIDE_GAMES: f64 = 300.;
    if days.len() < 4 {
        return None;
    }
    let (earlier, recent) = days.split_at(days.len() - 3);
    let mean = |d: &[RawTrendDay]| {
        let games: f64 = d.iter().map(|x| x.count).sum();
        (games >= MIN_SIDE_GAMES).then(|| d.iter().map(|x| x.avg * x.count).sum::<f64>() / games)
    };
    Some(mean(recent)? - mean(earlier)?)
}

/// Comp name as MetaTFT's web client builds it (`get_title`): the `name` parts (trait first, then
/// the main carry), each shown by its localized trait / unit name, joined by a space. The
/// Vietnamese client reverses the parts ("Ashe Dũng Sĩ"); our lookup is Vietnamese, so we do too.
/// Without `name`, falls back to `name_string` minus hero-augment tokens (`..._HeroAugment` is a
/// per-champion augment marker, never part of the readable name).
pub fn comp_title(snapshot: &MetaSnapshot, cluster: &RawCluster) -> String {
    let mut parts: Vec<String> = cluster.name.iter().map(|p| p.name.clone()).filter(|n| !n.is_empty()).collect();
    if parts.is_empty() {
        parts = split_list(&cluster.name_string).into_iter().filter(|p| !p.contains("Augment")).collect();
    } else {
        parts.reverse();
    }
    parts
        .iter()
        .map(|part| if snapshot.traits.contains_key(part) { snapshot.trait_name(part) } else { snapshot.unit_name(part) })
        .collect::<Vec<_>>()
        .join(" ")
}

/// MetaTFT's "Situational" comps (hidden until that toggle is on): the comp needs a specific
/// augment (its name holds one, e.g. `DA_Sett19_HeroAugment`) or an emblem that it holds on at
/// least half of its boards (`top_itemNames[].pcnt >= 0.5`).
pub fn is_situational(snapshot: &MetaSnapshot, cluster: &RawCluster) -> bool {
    const EMBLEM_SHARE: f64 = 0.5;
    let emblem = |id: &str| snapshot.items.get(id).is_some_and(|i| i.kind == ItemKind::Emblem) || id.contains("Emblem");
    cluster.name_string.contains("Augment") || cluster.top_items.iter().any(|t| t.pcnt >= EMBLEM_SHARE && emblem(&t.item))
}

fn build_comp(snapshot: &MetaSnapshot, id: String, cluster: RawCluster, stats: CompStats, lobbies: f64) -> MetaComp {
    let situational = is_situational(snapshot, &cluster);
    let units = split_list(&cluster.units_string);
    let traits = split_list(&cluster.traits_string).iter().map(|t| split_trait_tier(t)).collect();
    let title = comp_title(snapshot, &cluster);
    let carries = cluster
        .builds
        .into_iter()
        .filter(|b| !b.unit.is_empty() && !b.build_name.is_empty())
        .map(|b| CarryBuild { unit: b.unit, items: b.build_name, avg_place: b.avg })
        .collect();
    let levelling = cluster.levelling.as_str().filter(|s| !s.is_empty()).map(String::from);
    let pick_rate = if lobbies > 0. { stats.games / lobbies } else { 0. };
    let three_star = cluster.stars.iter().filter(|u| units.contains(u)).cloned().collect();
    MetaComp {
        id,
        title,
        units,
        traits,
        carries,
        levelling,
        stats,
        tier: CompTier::default(),
        difficulty: cluster.difficulty,
        difficulty_level: None,
        pick_rate,
        situational,
        trend: trend_delta(&cluster.trends),
        three_star,
    }
}

#[cfg(test)]
mod title_tests {
    use super::comp_title;
    use crate::meta_snapshot::{MetaSnapshot, TraitInfo, UnitInfo};
    use crate::metatft_raw_models::{RawCluster, RawNamePart};

    fn snapshot() -> MetaSnapshot {
        let mut s = MetaSnapshot::default();
        s.traits.insert("DA_Juggernaut19".into(), TraitInfo { name: "Dũng Sĩ".into(), ..Default::default() });
        s.units.insert("DA_Ashe19".into(), UnitInfo { name: "Ashe".into(), ..Default::default() });
        s.units.insert("DA_Jax19".into(), UnitInfo { name: "Jax".into(), ..Default::default() });
        s
    }

    fn parts(names: &[&str]) -> Vec<RawNamePart> {
        names.iter().map(|n| RawNamePart { name: n.to_string() }).collect()
    }

    #[test]
    fn title_uses_localized_name_parts_reversed_like_metatft_vi() {
        let c = RawCluster { name: parts(&["DA_Juggernaut19", "DA_Ashe19"]), name_string: "DA_OceanSong19, DA_Ashe19".into(), ..Default::default() };
        assert_eq!(comp_title(&snapshot(), &c), "Ashe Dũng Sĩ");
    }

    #[test]
    fn title_without_name_parts_drops_hero_augment_tokens() {
        let c = RawCluster { name_string: "DA_Renekton19_HeroAugment, DA_Jax19".into(), ..Default::default() };
        let title = comp_title(&snapshot(), &c);
        assert_eq!(title, "Jax");
        assert!(!title.contains("HeroAugment"));
    }
}
