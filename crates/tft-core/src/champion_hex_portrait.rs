//! Champion portraits cut to the board's pointy-top hexagon: centre-cropped to the hex's aspect,
//! upscaled, and made transparent outside the hexagon (anti-aliased edge). GPUI cannot clip an
//! image to a polygon, so the boards draw these pre-cut files instead of painting the corners
//! over a square picture (which bled over neighbouring hexes and showed on other backgrounds).
//! Built once into `icons/champions_hex/<stem>_v<N>.png`.

use crate::icon_cache::{IconKind, icon_path};
use crate::meta_cache_store::cache_dir;
use image::RgbaImage;
use image::imageops::FilterType;
use std::path::PathBuf;

/// Height of a pointy-top hex per unit of width (2 / √3), same as the UI's board geometry.
const HEX_RATIO: f32 = 1.1547;
/// Output width in px (sharp on a 100 px hex at 1.5× scale).
const OUT_W: u32 = 160;
/// Sub-samples per axis for the edge coverage.
const AA: u32 = 4;
/// Bumped when the cut changes, so older files are rebuilt.
const VERSION: u32 = 1;

pub fn hex_portrait_dir() -> PathBuf {
    cache_dir().join("icons").join("champions_hex")
}

pub fn hex_portrait_path(stem: &str) -> PathBuf {
    hex_portrait_dir().join(format!("{stem}_v{VERSION}.png"))
}

/// Whether the normalised point (u, v) in 0..1 lies inside the pointy-top hexagon
/// (vertices (.5,0) (1,.25) (1,.75) (.5,1) (0,.75) (0,.25)).
fn inside_hex(u: f32, v: f32) -> bool {
    (0. ..=1.).contains(&u) && (v - 0.5).abs() <= 0.5 - 0.5 * (u - 0.5).abs()
}

/// `src` centre-cropped to the hex aspect, resized to `OUT_W` wide, alpha zero outside the hex.
pub fn cut_hex(src: &RgbaImage) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    // Widest crop of hex aspect (w : w·HEX_RATIO) that fits the source.
    let crop_h = sh.min((sw as f32 * HEX_RATIO) as u32).max(1);
    let crop_w = ((crop_h as f32 / HEX_RATIO) as u32).clamp(1, sw);
    let cropped =
        image::imageops::crop_imm(src, (sw - crop_w) / 2, (sh - crop_h) / 2, crop_w, crop_h)
            .to_image();
    let out_h = (OUT_W as f32 * HEX_RATIO).round() as u32;
    let mut out = image::imageops::resize(&cropped, OUT_W, out_h, FilterType::CatmullRom);
    let samples = (AA * AA) as f32;
    for (x, y, px) in out.enumerate_pixels_mut() {
        let mut hits = 0u32;
        for sy in 0..AA {
            for sx in 0..AA {
                let u = (x as f32 + (sx as f32 + 0.5) / AA as f32) / OUT_W as f32;
                let v = (y as f32 + (sy as f32 + 0.5) / AA as f32) / out_h as f32;
                hits += inside_hex(u, v) as u32;
            }
        }
        px.0[3] = (px.0[3] as f32 * hits as f32 / samples).round() as u8;
    }
    out
}

/// Builds every missing hex portrait for these champion icon stems (plain icons must be on
/// disk). Blocking — run off the UI thread. Returns the stems whose hex portrait exists.
pub fn build_hex_portraits(stems: &[String]) -> Vec<String> {
    if std::fs::create_dir_all(hex_portrait_dir()).is_err() {
        return Vec::new();
    }
    stems
        .iter()
        .filter(|stem| {
            let out = hex_portrait_path(stem);
            out.exists()
                || image::open(icon_path(IconKind::Champion, stem))
                    .is_ok_and(|icon| cut_hex(&icon.to_rgba8()).save(&out).is_ok())
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_shape_bounds() {
        assert!(inside_hex(0.5, 0.01) && inside_hex(0.5, 0.99) && inside_hex(0.01, 0.5));
        assert!(!inside_hex(0.02, 0.02) && !inside_hex(0.98, 0.98) && !inside_hex(0.02, 0.9));
    }

    #[test]
    fn cut_is_hex_aspect_with_transparent_corners() {
        let src = RgbaImage::from_pixel(64, 64, image::Rgba([200, 100, 50, 255]));
        let out = cut_hex(&src);
        assert_eq!(
            out.dimensions(),
            (OUT_W, (OUT_W as f32 * HEX_RATIO).round() as u32)
        );
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
        assert_eq!(out.get_pixel(OUT_W / 2, out.height() / 2).0[3], 255);
    }
}
