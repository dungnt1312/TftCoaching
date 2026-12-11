//! Self-update in the app: a background check at start (at most every 6 h, `tft_core::
//! app_update_check`), a small banner "Có bản vX.Y.Z" under the top bar (Cập nhật / Ghi chú / ẩn),
//! download progress on the banner, then swap the exe (`tft_core::app_update_install`), start the
//! new one and quit. The new exe waits for this one to release the single-instance lock
//! (`single_instance_guard::UPDATED_FROM_ENV`) and deletes `<exe>.old` on start (`main`).

use crate::app_root::AppRoot;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, IconButtonVariant, button_icon, ui_button, ui_icon_button};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::app_update_check::{UpdateInfo, UpdateState, check_for_update};
use tft_core::app_update_install::{download_update, roll_back, swap_in};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub(crate) enum UpdateStatus {
    #[default]
    Idle,
    Available(UpdateInfo),
    Downloading { info: UpdateInfo, done: u64, total: u64 },
    Failed { info: UpdateInfo, message: String },
    /// The new exe was started; this one is quitting.
    Restarting,
}

#[derive(Default)]
pub(crate) struct AppUpdate {
    pub(crate) status: UpdateStatus,
    checking: bool,
}

enum DownloadMsg {
    Progress(u64, u64),
    Done(anyhow::Result<std::path::PathBuf>),
}

impl AppRoot {
    /// Automatic (`manual` = false: only when due, errors ignored) or "Kiểm tra ngay" check.
    /// Debug builds never check on their own (they are not release exes).
    pub(crate) fn start_update_check(&mut self, manual: bool, cx: &mut Context<Self>) {
        let now = tft_core::metatft_client::now_ms();
        let state = UpdateState::load();
        if self.update.checking || (!manual && (cfg!(debug_assertions) || !state.auto_check_due(now))) {
            return;
        }
        self.update.checking = true;
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { check_for_update(CURRENT_VERSION) }).await;
            this.update(cx, |root, cx| {
                root.update.checking = false;
                let mut state = UpdateState::load();
                state.last_check_ms = now;
                state.save();
                let note: Option<(SharedString, bool)> = match result {
                    Ok(Some(info)) => {
                        let note = format!("Có bản v{} — xem thanh thông báo phía trên.", info.version);
                        // A manual check shows even a version the owner hid before.
                        if manual || !state.is_dismissed(&info.version) {
                            if matches!(root.update.status, UpdateStatus::Idle | UpdateStatus::Available(_)) {
                                root.update.status = UpdateStatus::Available(info);
                            }
                        }
                        Some((note.into(), true))
                    }
                    Ok(None) => Some((format!("Đang dùng bản mới nhất (v{CURRENT_VERSION}).").into(), true)),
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
        if let UpdateStatus::Available(info) | UpdateStatus::Failed { info, .. } = &self.update.status {
            let mut state = UpdateState::load();
            state.dismissed_version = Some(info.version.clone());
            state.save();
        }
        self.update.status = UpdateStatus::Idle;
        cx.notify();
    }

    /// Downloads + verifies, swaps the exe, starts the new one and quits. Any failure leaves the
    /// running exe in place and shows the error on the banner (with "Thử lại").
    fn install_update(&mut self, cx: &mut Context<Self>) {
        let info = match &self.update.status {
            UpdateStatus::Available(info) | UpdateStatus::Failed { info, .. } => info.clone(),
            _ => return,
        };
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
        std::thread::spawn(move || {
            let mut report = |done, total| {
                let _ = tx.send_blocking(DownloadMsg::Progress(done, total));
            };
            let result = download_update(&job_info, &job_exe, &mut report);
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
                        DownloadMsg::Done(Ok(new_exe)) => match swap_and_restart(&exe, &new_exe) {
                            Ok(()) => {
                                root.update.status = UpdateStatus::Restarting;
                                cx.quit();
                            }
                            Err(err) => root.update.status = UpdateStatus::Failed { info: info.clone(), message: format!("{err:#}") },
                        },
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
            UpdateStatus::Restarting => ("Đang khởi động lại bản mới…".into(), None),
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
        Some(bar)
    }
}

/// Puts the new exe in place and starts it; on any failure the running exe is back in place.
fn swap_and_restart(exe: &std::path::Path, new_exe: &std::path::Path) -> anyhow::Result<()> {
    swap_in(exe, new_exe)?;
    let started = std::process::Command::new(exe).env(crate::single_instance_guard::UPDATED_FROM_ENV, std::process::id().to_string()).spawn();
    if let Err(err) = started {
        roll_back(exe)?;
        return Err(anyhow::Error::new(err).context("không mở được bản mới (đã khôi phục bản cũ)"));
    }
    Ok(())
}
