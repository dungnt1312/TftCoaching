//! Icons in AI chat answers: every **bold** champion / item / trait / augment name the model
//! writes (exactly as the app names it) gets its small icon in front, as a markdown image
//! `![](tft-icon:<kind>/<stem>)` that the chat view resolves to the icon already on disk
//! (`icon_cache`), shrunk to `ANSWER_ICON_PX`. Only icons that exist are inserted; the raw
//! answer kept in the conversation history is never changed.

use crate::icon_cache::{IconKind, icon_path, icon_stem};
use crate::meta_snapshot::MetaSnapshot;
use std::collections::HashMap;
use std::path::PathBuf;

pub const ICON_URI_PREFIX: &str = "tft-icon:";
/// Rendered icon size in the chat (pixels of the shrunk PNG).
pub const ANSWER_ICON_PX: u32 = 20;
/// Longer bold runs are sentences, not names.
const MAX_BOLD_CHARS: usize = 80;

fn kind_key(kind: IconKind) -> &'static str {
    match kind {
        IconKind::Champion => "champion",
        IconKind::Item => "item",
        IconKind::Trait => "trait",
        IconKind::Augment => "augment",
    }
}

fn kind_from_key(key: &str) -> Option<IconKind> {
    Some(match key {
        "champion" => IconKind::Champion,
        "item" => IconKind::Item,
        "trait" => IconKind::Trait,
        "augment" => IconKind::Augment,
        _ => return None,
    })
}

/// Lower-cased display name → icon URI, for icons present on disk. Champions win over items,
/// items over traits, traits over augments when names collide.
pub fn icon_index(s: &MetaSnapshot) -> HashMap<String, String> {
    let mut index = HashMap::new();
    let mut add = |kind: IconKind, id: &str, name: &str| {
        let Some(stem) = icon_stem(s, kind, id) else { return };
        if name.trim().is_empty() || !icon_path(kind, &stem).exists() {
            return;
        }
        index.entry(name.trim().to_lowercase()).or_insert_with(|| format!("{ICON_URI_PREFIX}{}/{stem}", kind_key(kind)));
    };
    for (id, u) in s.champion_pool() {
        add(IconKind::Champion, id, &u.name);
    }
    for (id, i) in &s.items {
        add(IconKind::Item, id, &i.name);
    }
    for (id, t) in &s.traits {
        add(IconKind::Trait, id, &t.name);
    }
    for (id, a) in &s.augments {
        add(IconKind::Augment, id, &a.name);
    }
    index
}

/// Icon images for a bold run: the whole run as one name, else each part of a list
/// ("Vô Cực Kiếm, Cung Xanh" / "Kiếm B.F. + Giáp Lưới").
fn icons_for(index: &HashMap<String, String>, bold: &str) -> String {
    let key = bold.trim().to_lowercase();
    if let Some(uri) = index.get(&key) {
        return format!("![]({uri}) ");
    }
    key.split([',', '+', '/'])
        .filter_map(|part| index.get(part.trim()))
        .map(|uri| format!("![]({uri}) "))
        .collect()
}

/// `text` with icons in front of every bold entity name.
pub fn decorate_answer(index: &HashMap<String, String>, text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut rest = text;
    while let Some(open) = rest.find("**") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("**") else { break };
        let bold = &after[..close];
        out.push_str(&rest[..open]);
        if !bold.contains('\n') && bold.chars().count() <= MAX_BOLD_CHARS {
            out.push_str(&icons_for(index, bold));
        }
        out.push_str("**");
        out.push_str(bold);
        out.push_str("**");
        rest = &after[close + 2..];
    }
    out.push_str(rest);
    out
}

/// Icon file of a `tft-icon:<kind>/<stem>` URI (stem re-checked: it becomes a path).
pub fn icon_uri_file(uri: &str) -> Option<PathBuf> {
    let (kind, stem) = uri.strip_prefix(ICON_URI_PREFIX)?.split_once('/')?;
    let safe = !stem.is_empty() && !stem.contains("..") && stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if !safe {
        return None;
    }
    Some(icon_path(kind_from_key(kind)?, stem))
}

/// The icon at `path` shrunk to `px`×`px` PNG bytes (`None` when unreadable).
pub fn small_icon_png(path: &PathBuf, px: u32) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?.resize_exact(px, px, image::imageops::FilterType::Triangle);
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(out)
}
