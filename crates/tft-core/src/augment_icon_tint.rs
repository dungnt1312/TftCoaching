//! Augment icons coloured by rarity, the way MetaTFT shows them: the game icon's red channel is
//! the brightness and is multiplied by a silver / gold gradient, or by MetaTFT's prismatic texture
//! (darkened 12%); the alpha stays. Tinted copies are built once into
//! `icons/augments_tinted/<stem>_<rarity>.png` (plus the 3 rarity filter badges).

use crate::http_body_limit::{MAX_PICTURE_BYTES, read_body_capped};
use crate::icon_cache::{IconKind, icon_path, icon_stem};
use crate::meta_cache_store::cache_dir;
use crate::meta_snapshot::MetaSnapshot;
use image::{Rgba, RgbaImage};
use std::path::PathBuf;

const CDN: &str = "https://cdn.metatft.com/file/metatft/augments";
/// (position 0..1 from the top, colour) — MetaTFT's CSS gradients.
const SILVER: [(f32, [f32; 3]); 3] = [(0.2, [170., 186., 206.]), (0.5, [159., 180., 206.]), (0.8, [104., 134., 165.])];
const GOLD: [(f32, [f32; 3]); 3] = [(0.2, [222., 186., 49.]), (0.5, [231., 186., 30.]), (0.8, [214., 156., 49.])];
/// Used when the prismatic texture could not be downloaded.
const PRISMATIC_FALLBACK: [(f32, [f32; 3]); 3] = [(0.2, [236., 160., 255.]), (0.5, [150., 190., 255.]), (0.8, [190., 120., 240.])];
const PRISMATIC_DARKEN: f32 = 0.88;
/// Brightness at which a pixel becomes fully opaque (×2.5 → 40% brightness).
const GLOW_TO_ALPHA: f32 = 2.5;
/// Bumped when the tint changes, so older tinted files are rebuilt.
const TINT_VERSION: u32 = 2;

pub fn tinted_dir() -> PathBuf {
    cache_dir().join("icons").join("augments_tinted")
}

pub fn tinted_icon_path(stem: &str, rarity: &str) -> PathBuf {
    tinted_dir().join(format!("{stem}_{}_v{TINT_VERSION}.png", rarity.to_ascii_lowercase()))
}

/// MetaTFT's rarity filter badge (`1` silver, `2` gold, `3` prismatic).
pub fn rarity_badge_path(level: u8) -> PathBuf {
    tinted_dir().join(format!("missing-t{level}.png"))
}

fn gradient(stops: &[(f32, [f32; 3]); 3], t: f32) -> [f32; 3] {
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if t <= b {
            let k = (t - a) / (b - a);
            return [0, 1, 2].map(|i| ca[i] + (cb[i] - ca[i]) * k);
        }
    }
    stops[2].1
}

/// The icon tinted for `rarity` (`Silver` / `Gold` / `Prismatic`; anything else = unchanged).
pub fn tint(icon: &RgbaImage, rarity: &str, prismatic: Option<&RgbaImage>) -> RgbaImage {
    let (w, h) = icon.dimensions();
    let mut out = icon.clone();
    for (x, y, px) in out.enumerate_pixels_mut() {
        let t = y as f32 / h.max(1) as f32;
        let color = match rarity {
            "Silver" => gradient(&SILVER, t),
            "Gold" => gradient(&GOLD, t),
            "Prismatic" => match prismatic {
                Some(tex) => {
                    let (tw, th) = tex.dimensions();
                    let p = tex.get_pixel((x * tw / w.max(1)).min(tw - 1), (y * th / h.max(1)).min(th - 1));
                    [0, 1, 2].map(|i| p[i] as f32 * PRISMATIC_DARKEN)
                }
                None => gradient(&PRISMATIC_FALLBACK, t),
            },
            _ => continue,
        };
        let src = icon.get_pixel(x, y);
        let brightness = src[0] as f32 / 255.;
        let c = color.map(|v| (v * brightness).round().clamp(0., 255.) as u8);
        // The CDN serves the art on opaque black: dark pixels become transparent, so the glyph
        // sits on any background like MetaTFT's (soft edge from the brightest channel).
        let glow = src[0].max(src[1]).max(src[2]) as f32 / 255.;
        let alpha = (px[3] as f32 * (glow * GLOW_TO_ALPHA).min(1.)).round() as u8;
        *px = Rgba([c[0], c[1], c[2], alpha]);
    }
    out
}

/// Downloads `url` to `path` once (blocking; failures are left for the next start).
fn fetch_once(url: &str, path: &PathBuf) {
    if path.exists() {
        return;
    }
    let bytes = crate::metatft_client::http_client().ok().and_then(|c| c.get(url).send().ok()).filter(|r| r.status().is_success()).and_then(|r| read_body_capped(r, MAX_PICTURE_BYTES).ok());
    if let Some(bytes) = bytes {
        let _ = std::fs::write(path, bytes);
    }
}

/// (icon stem, rarity) of every augment that has an icon — the work list of `build_tinted`
/// (`Send`, unlike a snapshot behind an `Rc`).
pub fn tint_jobs(s: &MetaSnapshot) -> Vec<(String, String)> {
    s.augments.iter().filter(|(_, a)| !a.rarity.is_empty()).filter_map(|(id, a)| Some((icon_stem(s, IconKind::Augment, id)?, a.rarity.clone()))).collect()
}

/// Builds every missing tinted augment icon (and fetches the prismatic texture and the 3 rarity
/// badges once). Blocking — run off the UI thread. Returns how many icons were written.
pub fn build_tinted_icons(s: &MetaSnapshot) -> usize {
    build_tinted(&tint_jobs(s))
}

/// `build_tinted_icons` for a precomputed work list.
pub fn build_tinted(jobs: &[(String, String)]) -> usize {
    let dir = tinted_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return 0;
    }
    let texture_path = dir.join("tier3.png");
    fetch_once(&format!("{CDN}/tiers/tier3.png"), &texture_path);
    for level in 1..=3 {
        fetch_once(&format!("{CDN}/missing-t{level}.png"), &rarity_badge_path(level));
    }
    let texture = image::open(&texture_path).ok().map(|i| i.to_rgba8());
    let mut written = 0;
    for (stem, rarity) in jobs {
        let out = tinted_icon_path(stem, rarity);
        if out.exists() {
            continue;
        }
        let Ok(icon) = image::open(icon_path(IconKind::Augment, stem)) else { continue };
        if tint(&icon.to_rgba8(), rarity, texture.as_ref()).save(&out).is_ok() {
            written += 1;
        }
    }
    written
}
