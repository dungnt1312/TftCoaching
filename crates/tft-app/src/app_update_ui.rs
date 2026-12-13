//! Self-update in the app: a background check at start (at most every 6 h, `tft_core::
//! app_update_check`), a small banner "Có bản vX.Y.Z" under the top bar (Cập nhật / Ghi chú / ẩn),
//! download progress on the banner, then swap the exe (`tft_core::app_update_install`), start the
//! new one and quit. The new exe waits for this one to release the single-instance lock
//! (`single_instance_guard::UPDATED_FROM_ENV`) and deletes `<exe>.old` on start (`main`).

use crate::app_assets::AppAssets;
use crate::app_root::AppRoot;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, IconButtonVariant, button_icon, ui_button, ui_icon_button};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tft_core::app_update_check::{UpdateCheck, UpdateInfo, UpdateState, check_for_update};
use tft_core::app_update_install::{Cancelled, discard_download, download_update, roll_back, swap_in};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub(crate) enum UpdateStatus {
    #[default]
    Idle,
    Available(UpdateInfo),
    Downloading { info: UpdateInfo, done: u64, total: u64 },
    Failed { info: UpdateInfo, message: String },
    /// A newer release exists but the app cannot install it (no portable exe / .sha256).
    NotInstallable { version: String, notes_url: String },
    /// The new exe was started; this one is quitting.
    Restarting,
}

#[derive(Default)]
pub(crate) struct AppUpdate {
    pub(crate) status: UpdateStatus,
    checking: bool,
    /// Set to stop the running download (Huỷ button, window close).
    cancel: Arc<AtomicBool>,
}

enum DownloadMsg {
    Progress(u64, u64),
    /// Download, swap and start of the new exe are all finished (or failed).
    Done(anyhow::Result<()>),
}

impl AppRoot {
    /// Automatic (`manual` = false: only when due, errors ignored) or "Kiểm tra ngay" check.
    /// Debug builds never check on their own (they are not release exes).
    pub(crate) fn start_update_check(&mut self, manual: bool, cx: &mut Context<Self>) {
        let now = tft_core::metatft_client::now_ms();
        let mut state = UpdateState::load();
        if self.update.checking || (!manual && (cfg!(debug_assertions) || !state.auto_check_due(now))) {
            return;
        }
        if manual {
            // Rate-limit friendliness: at most one manual check a minute.
            let wait_ms = state.manual_check_wait_ms(now);
            if wait_ms > 0 {
                let note = format!("Vừa kiểm tra xong — thử lại sau {} giây.", wait_ms.div_ceil(1000));
                self.settings.update(cx, |view, cx| view.set_update_note(Some((note.into(), true)), cx));
                return;
            }
            state.last_manual_check_ms = now;
            state.save();
        }
        self.update.checking = true;
        let known_etag = state.etag_for(CURRENT_VERSION).map(str::to_owned);
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { check_for_update(CURRENT_VERSION, known_etag.as_deref()) }).await;
            this.update(cx, |root, cx| {
                root.update.checking = false;
                // Stamp only a successful check; after an error the next auto check comes sooner.
                let mut state = UpdateState::load();
                state.mark_checked(now, result.is_ok());
                if let Ok((_, etag)) = &result {
                    state.remember_etag(CURRENT_VERSION, etag.clone());
                }
                state.save();
                let result = result.map(|(check, _)| check);
                let note: Option<(SharedString, bool)> = match result {
                    Ok(UpdateCheck::Available(info)) => {
                        let note = format!("Có bản v{} — xem thanh thông báo phía trên.", info.version);
                        // A manual check shows even a version the owner hid before.
                        if manual || !state.is_dismissed(&info.version) {
                            if matches!(root.update.status, UpdateStatus::Idle | UpdateStatus::Available(_)) {
                                root.update.status = UpdateStatus::Available(info);
                            }
                        }
                        Some((note.into(), true))
                    }
                    Ok(UpdateCheck::NotInstallable { version, notes_url }) => {
                        let note = format!("Có bản v{version} nhưng chưa thể tự cài đặt — tải thủ công tại {notes_url}");
                        if (manual || !state.is_dismissed(&version)) && matches!(root.update.status, UpdateStatus::Idle | UpdateStatus::NotInstallable { .. }) {
                            root.update.status = UpdateStatus::NotInstallable { version, notes_url };
                        }
                        Some((note.into(), false))
                    }
                    Ok(UpdateCheck::UpToDate) => Some((format!("Đang dùng bản mới nhất (v{CURRENT_VERSION}).").into(), true)),
                    Err(err) => Some((format!("Không kiểm tra được: {err:#}").into(), false)),
                };
                if manual {
                    root.settings.update(cx, |view, cx| view.set_update_note(note, cx));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn set_auto_update(&mut self, on: bool) {
        let mut state = UpdateState::load();
        state.auto_check = on;
        state.save();
    }

    fn dismiss_update(&mut self, cx: &mut Context<Self>) {
        // Only an offered version is remembered as dismissed; closing a failed attempt must not
        // hide that version for good.
        let dismissed = match &self.update.status {
            UpdateStatus::Available(info) => Some(info.version.clone()),
            UpdateStatus::NotInstallable { version, .. } => Some(version.clone()),
            _ => None,
        };
        if let Some(version) = dismissed {
            let mut state = UpdateState::load();
            state.dismissed_version = Some(version);
            state.save();
        }
        self.update.status = UpdateStatus::Idle;
        cx.notify();
    }

    /// Stops a running download and removes its partial `<exe>.new`. Called when the window closes.
    pub(crate) fn cancel_update_download(&mut self) {
        if matches!(self.update.status, UpdateStatus::Downloading { .. }) {
            self.update.cancel.store(true, Ordering::Relaxed);
            if let Ok(exe) = std::env::current_exe() {
                discard_download(&exe);
            }
        }
    }

    /// Downloads + verifies, swaps the exe, starts the new one and quits. Any failure leaves the
    /// running exe in place and shows the error on the banner (with "Thử lại").
    fn install_update(&mut self, cx: &mut Context<Self>) {
        let info = match &self.update.status {
            UpdateStatus::Available(info) | UpdateStatus::Failed { info, .. } => info.clone(),
            _ => return,
        };
        if cfg!(debug_assertions) {
            self.update.status = UpdateStatus::Failed { info, message: "bản debug không tự cập nhật (chỉ bản phát hành)".into() };
            cx.notify();
            return;
        }
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(err) => {
                self.update.status = UpdateStatus::Failed { info, message: format!("không tìm được exe đang chạy: {err}") };
                cx.notify();
                return;
            }
        };
        self.update.status = UpdateStatus::Downloading { info: info.clone(), done: 0, total: info.exe_size };
        cx.notify();
        let (tx, rx) = async_channel::unbounded::<DownloadMsg>();
        let job_info = info.clone();
        let job_exe = exe.clone();
        self.update.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.update.cancel.clone();
        // Download, swap and start of the new exe all run off the UI thread (an AV scan of the
        // new exe can take seconds).
        std::thread::spawn(move || {
            let mut report = |done, total| {
                let _ = tx.send_blocking(DownloadMsg::Progress(done, total));
            };
            let result = download_update(&job_info, &job_exe, &cancel, &mut report).and_then(|new_exe| {
                if cancel.load(Ordering::Relaxed) {
                    let _ = std::fs::remove_file(&new_exe);
                    return Err(Cancelled.into());
                }
                swap_and_restart(&job_exe, &new_exe)
            });
            let _ = tx.send_blocking(DownloadMsg::Done(result));
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let finished = matches!(msg, DownloadMsg::Done(_));
                this.update(cx, |root, cx| {
                    match msg {
                        DownloadMsg::Progress(done, total) => {
                            if let UpdateStatus::Downloading { done: d, total: t, .. } = &mut root.update.status {
                                (*d, *t) = (done, total);
                            }
                        }
                        DownloadMsg::Done(Ok(())) => {
                            root.update.status = UpdateStatus::Restarting;
                            cx.quit();
                        }
                        // Cancelled by the user: back to the offer.
                        DownloadMsg::Done(Err(err)) if err.is::<Cancelled>() => root.update.status = UpdateStatus::Available(info.clone()),
                        DownloadMsg::Done(Err(err)) => root.update.status = UpdateStatus::Failed { info: info.clone(), message: format!("{err:#}") },
                    }
                    cx.notify();
                })
                .ok();
                if finished {
                    break;
                }
            }
        })
        .detach();
    }

    /// The banner under the top bar while an update is offered / downloading / failed.
    pub(crate) fn render_update_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let tk = tokens(cx);
        let (text, info): (String, Option<&UpdateInfo>) = match &self.update.status {
            UpdateStatus::Idle => return None,
            UpdateStatus::Available(info) => (format!("Có bản v{} (đang dùng v{CURRENT_VERSION}).", info.version), Some(info)),
            UpdateStatus::Downloading { info, done, total } => {
                let pct = if *total > 0 { (*done * 100 / *total).min(100) } else { 0 };
                (format!("Đang tải v{}… {pct}% ({:.1} / {:.1} MB)", info.version, *done as f64 / 1e6, *total as f64 / 1e6), None)
            }
            UpdateStatus::Failed { info, message } => (format!("Cập nhật v{} không thành công: {message}", info.version), Some(info)),
            UpdateStatus::NotInstallable { version, .. } => (format!("Có bản v{version} nhưng chưa thể tự cài đặt — hãy tải thủ công từ trang phát hành."), None),
            UpdateStatus::Restarting => ("Đang khởi động lại bản mới…".into(), None),
        };
        let downloading = matches!(self.update.status, UpdateStatus::Downloading { .. });
        let not_installable_notes = match &self.update.status {
            UpdateStatus::NotInstallable { notes_url, .. } => Some(notes_url.clone()),
            _ => None,
        };
        let failed = matches!(self.update.status, UpdateStatus::Failed { .. });
        let mut bar = h_flex()
            .flex_none()
            .gap(px(10.))
            .items_center()
            .mx(px(16.))
            .mt(px(8.))
            .px(px(12.))
            .py(px(6.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if failed { tk.danger } else { tk.fb_blue })
            .bg(tk.surface_raised)
            .text_size(px(text_size::caption()))
            .child(button_icon(if failed { "alert-circle" } else { "download" }, 15.))
            .child(div().flex_1().min_w_0().child(text));
        if let Some(info) = info {
            let notes = info.notes_url.clone();
            bar = bar
                .when(!notes.is_empty(), |d| {
                    d.child(ui_button("update-notes", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).child("Ghi chú phát hành").on_click(move |_, _, cx| cx.open_url(&notes)))
                })
                .child(
                    ui_button("update-install", ButtonVariant::Primary, ButtonSize::Sm, false, false, cx)
                        .child(if failed { "Thử lại" } else { "Cập nhật" })
                        .on_click(cx.listener(|root, _, _, cx| root.install_update(cx))),
                )
                .child(ui_icon_button("update-dismiss", "close", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).on_click(cx.listener(|root, _, _, cx| root.dismiss_update(cx))));
        }
        if let Some(notes) = not_installable_notes {
            bar = bar
                .when(!notes.is_empty(), |d| {
                    d.child(ui_button("update-notes", ButtonVariant::Primary, ButtonSize::Sm, false, false, cx).child("Mở trang phát hành").on_click(move |_, _, cx| cx.open_url(&notes)))
                })
                .child(ui_icon_button("update-dismiss", "close", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).on_click(cx.listener(|root, _, _, cx| root.dismiss_update(cx))));
        }
        if downloading {
            bar = bar.child(
                ui_button("update-cancel", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
                    .child("Huỷ")
                    .on_click(cx.listener(|root, _, _, _| root.update.cancel.store(true, Ordering::Relaxed))),
            );
        }
        Some(bar)
    }
}

/// `--self-check` (run by the old build on a freshly downloaded exe before it is swapped in):
/// no window, no single-instance lock; proves the exe starts and its embedded resources load.
/// Exit code 0 = healthy.
pub fn run_self_check() -> ! {
    let embedded_ok = AppAssets.load("icons/tft/logo.png").is_ok_and(|asset| asset.is_some_and(|bytes| !bytes.is_empty()));
    let exe_ok = std::env::current_exe().is_ok();
    std::process::exit(if embedded_ok && exe_ok { 0 } else { 1 });
}

/// Puts the new exe in place and starts it; on any failure the running exe is back in place.
fn swap_and_restart(exe: &std::path::Path, new_exe: &std::path::Path) -> anyhow::Result<()> {
    swap_in(exe, new_exe)?;
    let started = std::process::Command::new(exe).env(crate::single_instance_guard::UPDATED_FROM_ENV, std::process::id().to_string()).spawn();
    if let Err(err) = started {
        // Keep the spawn error as the headline even when the restore also fails.
        return Err(match roll_back(exe) {
            Ok(()) => anyhow::Error::new(err).context("không mở được bản mới (đã khôi phục bản cũ)"),
            Err(restore) => anyhow::Error::new(err).context(format!("không mở được bản mới và không khôi phục được bản cũ: {restore:#}")),
        });
    }
    Ok(())
}
