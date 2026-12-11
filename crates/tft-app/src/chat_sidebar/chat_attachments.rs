//! Screenshots for the chat: Ctrl+V of a clipboard image (Win+Shift+S, PrtScn) or of copied image
//! files, and the "Đính kèm ảnh" file picker. Each image is downscaled + JPEG-encoded off the UI
//! thread (`chat_image_encoding`) before it is shown as a thumbnail and later sent.

use super::{Attachment, ChatEntry, ChatSidebar};
use gpui_kit::*;
use std::path::PathBuf;
use std::sync::Arc;
use tft_core::chat_image_encoding::{MAX_INPUT_BYTES, encode_chat_image};

/// A message carries at most this many screenshots.
pub(crate) const MAX_ATTACHMENTS: usize = 4;
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "webp", "gif"];

fn is_image_path(path: &PathBuf) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

impl ChatSidebar {
    /// Paste hook of the chat input: takes clipboard images / image files (returns true so no text
    /// is inserted); anything else falls through to the normal text paste.
    pub(crate) fn paste_handler(weak: WeakEntity<Self>) -> impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static {
        move |item, _window, cx| {
            let mut images: Vec<Vec<u8>> = Vec::new();
            let mut files: Vec<PathBuf> = Vec::new();
            for entry in item.entries() {
                match entry {
                    ClipboardEntry::Image(image) => images.push(image.bytes().to_vec()),
                    ClipboardEntry::ExternalPaths(paths) => files.extend(paths.paths().iter().filter(|p| is_image_path(p)).cloned()),
                    ClipboardEntry::String(_) => {}
                }
            }
            if images.is_empty() && files.is_empty() {
                return false;
            }
            weak.update(cx, |chat, cx| {
                for bytes in images {
                    chat.add_image_bytes(bytes, cx);
                }
                chat.add_image_files(files, cx);
            })
            .ok();
            true
        }
    }

    /// "Đính kèm ảnh": native file picker, images only.
    pub(crate) fn pick_images(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Chọn ảnh chụp màn hình".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                this.update(cx, |chat, cx| chat.add_image_files(paths.into_iter().filter(is_image_path).collect(), cx)).ok();
            }
        })
        .detach();
    }

    fn add_image_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        for path in files {
            // Size first: a huge file is refused without being read on the UI thread.
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_INPUT_BYTES as u64) {
                self.entries.push(ChatEntry::Error(format!("Ảnh quá lớn: {}", path.display())));
                continue;
            }
            match std::fs::read(&path) {
                Ok(bytes) => self.add_image_bytes(bytes, cx),
                Err(err) => self.entries.push(ChatEntry::Error(format!("Không đọc được {}: {err}", path.display()))),
            }
        }
        cx.notify();
    }

    fn add_image_bytes(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        if self.attachments.len() >= MAX_ATTACHMENTS {
            self.entries.push(ChatEntry::Error(format!("Mỗi tin nhắn đính kèm tối đa {MAX_ATTACHMENTS} ảnh.")));
            cx.notify();
            return;
        }
        let task = cx.background_spawn(async move { encode_chat_image(&bytes) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |chat, cx| {
                match result {
                    Ok(image) if chat.attachments.len() < MAX_ATTACHMENTS => chat
                        .attachments
                        .push(Attachment { preview: Arc::new(Image::from_bytes(ImageFormat::Jpeg, image.jpeg)), data_url: image.data_url }),
                    Ok(_) => {}
                    Err(err) => chat.entries.push(ChatEntry::Error(format!("{err:#}"))),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn remove_attachment(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.attachments.len() {
            self.attachments.remove(index);
            cx.notify();
        }
    }
}
