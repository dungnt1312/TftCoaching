//! Dev aid for screenshots / end-to-end checks without typing into the app (like
//! `TFT_PALETTE_QUERY`): once the meta is loaded, `TFT_CHAT_IMAGE=<file>` attaches an image and
//! `TFT_CHAT_ASK=<question>` sends it, `TFT_CHAT_VIEW=history|memory` opens that view. Unset in
//! normal use.

use super::{Attachment, ChatEntry, ChatSidebar};
use gpui_kit::*;
use std::sync::Arc;
use tft_core::chat_image_encoding::encode_chat_image;

impl ChatSidebar {
    pub(super) fn run_dev_autostart(&mut self, cx: &mut Context<Self>) {
        match std::env::var("TFT_CHAT_VIEW").as_deref() {
            Ok("history") => self.toggle_view(super::PanelView::History, cx),
            Ok("memory") => self.toggle_view(super::PanelView::Memory, cx),
            _ => {}
        }
        let Ok(question) = std::env::var("TFT_CHAT_ASK") else { return };
        if let Ok(path) = std::env::var("TFT_CHAT_IMAGE") {
            // Encoded on the UI thread: a one-off at startup, dev only.
            match std::fs::read(&path).map_err(anyhow::Error::from).and_then(|bytes| encode_chat_image(&bytes)) {
                Ok(image) => self.attachments.push(Attachment { preview: Arc::new(Image::from_bytes(ImageFormat::Jpeg, image.jpeg)), data_url: image.data_url }),
                Err(err) => self.entries.push(ChatEntry::Error(format!("TFT_CHAT_IMAGE: {err:#}"))),
            }
        }
        self.submit(question, cx);
    }
}
