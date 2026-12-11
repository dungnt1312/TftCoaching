//! Icon seed pack embedded in portable release builds (`build.rs` sets `cfg(icon_seed)` when
//! `TFT_ICON_SEED_DIR` is given); `None` in normal builds. Read by `tft_core::icon_seed_bundle`.

#[cfg(icon_seed)]
pub const ICON_SEED_PACK: Option<&[u8]> = Some(include_bytes!(concat!(env!("OUT_DIR"), "/icon-seed.pack")));

#[cfg(not(icon_seed))]
pub const ICON_SEED_PACK: Option<&[u8]> = None;
