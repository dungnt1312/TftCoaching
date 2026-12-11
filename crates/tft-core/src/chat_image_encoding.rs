//! Screenshots for the AI chat: any pasted/picked image (PNG, BMP from the Windows clipboard,
//! JPEG, WebP, GIF) → downscaled JPEG `data:` URL, small enough to re-send with later turns.

use anyhow::{Context, Result};
use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;

/// Longest edge sent to the model (vision models downscale beyond this anyway).
pub const MAX_EDGE_PX: u32 = 1568;
pub const JPEG_QUALITY: u8 = 85;
/// Refuse absurd inputs before decoding.
pub const MAX_INPUT_BYTES: usize = 40 * 1024 * 1024;

/// One attached screenshot: the JPEG (for the preview) and its `data:` URL (for the model).
#[derive(Debug, Clone)]
pub struct ChatImage {
    pub jpeg: Vec<u8>,
    pub data_url: String,
}

/// Downscaled JPEG of the image in `bytes` (format sniffed from the content).
pub fn encode_chat_image(bytes: &[u8]) -> Result<ChatImage> {
    anyhow::ensure!(bytes.len() <= MAX_INPUT_BYTES, "Ảnh quá lớn (tối đa {} MB)", MAX_INPUT_BYTES / 1024 / 1024);
    let mut img = image::load_from_memory(bytes).context("không đọc được ảnh (hỗ trợ PNG, JPEG, BMP, WebP, GIF)")?;
    if img.width().max(img.height()) > MAX_EDGE_PX {
        img = img.resize(MAX_EDGE_PX, MAX_EDGE_PX, FilterType::Triangle);
    }
    let rgb = img.to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&rgb).context("không nén được ảnh")?;
    let data_url = format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&jpeg));
    Ok(ChatImage { jpeg, data_url })
}
