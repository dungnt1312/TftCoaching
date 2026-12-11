//! Image resolver of the chat's markdown answers: `tft-icon:<kind>/<stem>` (inserted by
//! `tft_core::chat_answer_icons::decorate_answer`) → the icon on disk shrunk to a small PNG,
//! built once per icon and cached for the process (the resolver runs on every layout).

use gpui_kit::*;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use tft_core::chat_answer_icons::{ANSWER_ICON_PX, icon_uri_file, small_icon_png};

static ICONS: LazyLock<Mutex<HashMap<String, Option<Arc<Image>>>>> = LazyLock::new(Default::default);

/// Small icon for a `tft-icon:` URI; any other URL keeps the default handling.
pub(super) fn answer_image_source(uri: &SharedUri) -> ImageSource {
    let key = uri.to_string();
    let Some(path) = icon_uri_file(&key) else { return ImageSource::from(uri.clone()) };
    let mut cache = ICONS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let icon = cache
        .entry(key)
        .or_insert_with(|| small_icon_png(&path, ANSWER_ICON_PX).map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png))))
        .clone();
    match icon {
        Some(image) => ImageSource::Image(image),
        None => ImageSource::from(uri.clone()),
    }
}
