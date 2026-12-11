//! Chat answers get small icons before bold entity names whose icon is on disk (isolated
//! `TFT_CACHE_DIR` with one fake champion icon and one fake item icon).

use std::collections::HashMap;
use tft_core::chat_answer_icons::{ANSWER_ICON_PX, decorate_answer, icon_index, icon_uri_file, small_icon_png};
use tft_core::icon_cache::{IconKind, icon_path};
use tft_core::meta_snapshot::{ItemInfo, MetaSnapshot, UnitInfo};

#[test]
fn bold_names_with_icons_on_disk_get_an_icon() {
    let dir = std::env::temp_dir().join(format!("tft-answer-icons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: set once, before anything in this test binary reads it.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };
    let png = |path: std::path::PathBuf| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255])).save(&path).unwrap();
    };
    png(icon_path(IconKind::Champion, "da_jhin19"));
    png(icon_path(IconKind::Item, "da_ie"));

    let s = MetaSnapshot {
        units: HashMap::from([
            ("DA_Jhin19".to_string(), UnitInfo { name: "Jhin".into(), cost: 4, traits: vec!["t".into()], ..Default::default() }),
            ("DA_Vi19".to_string(), UnitInfo { name: "Vi".into(), cost: 1, traits: vec!["t".into()], ..Default::default() }),
        ]),
        items: HashMap::from([("DA_IE".to_string(), ItemInfo { name: "Vô Cực Kiếm".into(), ..Default::default() })]),
        ..Default::default()
    };
    let index = icon_index(&s);
    assert_eq!(index.len(), 2, "Vi has no icon file, so no entry");

    let out = decorate_answer(&index, "Cho **Jhin** cầm **Vô Cực Kiếm, Cung Xanh**; **Vi** chỉ là phụ. **Cổ Điển Jhin** là đội.");
    assert!(out.starts_with("Cho ![](tft-icon:champion/da_jhin19) **Jhin**"), "{out}");
    assert!(out.contains("![](tft-icon:item/da_ie) **Vô Cực Kiếm, Cung Xanh**"), "list parts get icons: {out}");
    assert!(out.contains("; **Vi** chỉ"), "no icon file → unchanged: {out}");
    assert!(out.contains(". **Cổ Điển Jhin** là"), "comp names are not entities: {out}");
    assert_eq!(decorate_answer(&index, "a **unclosed"), "a **unclosed");

    let file = icon_uri_file("tft-icon:champion/da_jhin19").unwrap();
    let small = image::load_from_memory(&small_icon_png(&file, ANSWER_ICON_PX).unwrap()).unwrap();
    assert_eq!((small.width(), small.height()), (ANSWER_ICON_PX, ANSWER_ICON_PX));
    assert!(icon_uri_file("tft-icon:champion/../secret").is_none(), "path-like stems refused");
    assert!(icon_uri_file("tft-icon:weapon/x").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
