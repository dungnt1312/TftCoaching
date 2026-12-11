//! Rarity tint: red channel × silver / gold gradient (or the prismatic texture), alpha kept.

use image::{Rgba, RgbaImage};
use tft_core::augment_icon_tint::tint;

#[test]
fn tint_uses_red_channel_as_brightness_and_keeps_alpha() {
    let mut icon = RgbaImage::from_pixel(10, 10, Rgba([255, 0, 255, 255]));
    icon.put_pixel(0, 0, Rgba([0, 255, 255, 255]));
    icon.put_pixel(1, 0, Rgba([255, 255, 255, 0]));

    let gold = tint(&icon, "Gold", None);
    assert_eq!(gold.get_pixel(0, 0), &Rgba([0, 0, 0, 255]), "no red = black");
    assert_eq!(gold.get_pixel(1, 0)[3], 0, "transparent stays transparent");
    assert_eq!(gold.get_pixel(5, 0), &Rgba([222, 186, 49, 255]), "top of the gold gradient");

    let silver = tint(&icon, "Silver", None);
    assert_eq!(silver.get_pixel(5, 9), &Rgba([104, 134, 165, 255]), "bottom of the silver gradient");

    let texture = RgbaImage::from_pixel(4, 4, Rgba([100, 200, 50, 255]));
    assert_eq!(tint(&icon, "Prismatic", Some(&texture)).get_pixel(5, 5), &Rgba([88, 176, 44, 255]), "texture darkened 12%");
    assert_eq!(tint(&icon, "", None), icon, "unknown rarity unchanged");
}
