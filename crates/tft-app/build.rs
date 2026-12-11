//! Embeds the app icon (resources/app-icon.ico, resource ID 1) into the Windows exe, and — when
//! `TFT_ICON_SEED_DIR` is set (release builds) — packs the prefetched icons into the exe as the
//! first-start icon seed (see `tft_core::icon_seed_bundle` for the pack format and the reader).

use std::path::PathBuf;

/// Must match `tft_core::icon_seed_bundle::PACK_MAGIC` and its icon folders.
const PACK_MAGIC: &[u8] = b"TFTICON1";
const ICON_FOLDERS: [&str; 4] = ["champions", "items", "traits", "augments"];

fn main() {
    println!("cargo:rerun-if-changed=resources/app-icon.rc");
    println!("cargo:rerun-if-changed=resources/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("resources/app-icon.rc", embed_resource::NONE).manifest_optional().expect("compile app-icon.rc");
    }
    embed_icon_seed();
}

/// `TFT_ICON_SEED_DIR` (absolute path of a prefetched `icons` folder) → `$OUT_DIR/icon-seed.pack`
/// + `cfg(icon_seed)`. Unset (normal dev builds): nothing is embedded.
/// Pack: magic, then per icon `u16 LE name len, name ("champions/x.png"), u32 LE data len, data`.
/// PNGs are already compressed (zip measured 103% of raw), so the pack is stored uncompressed.
fn embed_icon_seed() {
    println!("cargo:rustc-check-cfg=cfg(icon_seed)");
    println!("cargo:rerun-if-env-changed=TFT_ICON_SEED_DIR");
    let Some(dir) = std::env::var_os("TFT_ICON_SEED_DIR").map(PathBuf::from) else { return };
    assert!(dir.is_absolute() && dir.is_dir(), "TFT_ICON_SEED_DIR must be an absolute path to an icons folder: {}", dir.display());
    let mut pack = PACK_MAGIC.to_vec();
    let mut count = 0usize;
    for folder in ICON_FOLDERS {
        let sub = dir.join(folder);
        println!("cargo:rerun-if-changed={}", sub.display());
        let Ok(read) = std::fs::read_dir(&sub) else { continue };
        let mut files: Vec<PathBuf> = read.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
        files.sort();
        for path in files {
            let file = path.file_name().and_then(|n| n.to_str()).expect("icon file name is UTF-8");
            let name = format!("{folder}/{file}");
            let data = std::fs::read(&path).expect("read seed icon");
            pack.extend_from_slice(&u16::try_from(name.len()).expect("icon name length").to_le_bytes());
            pack.extend_from_slice(name.as_bytes());
            pack.extend_from_slice(&u32::try_from(data.len()).expect("icon size").to_le_bytes());
            pack.extend_from_slice(&data);
            count += 1;
        }
    }
    assert!(count > 0, "TFT_ICON_SEED_DIR has no icons: {}", dir.display());
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("icon-seed.pack");
    std::fs::write(&out, pack).expect("write icon-seed.pack");
    println!("cargo:rustc-cfg=icon_seed");
}
