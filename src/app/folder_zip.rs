//! The window's side of `folder_zip` (its `impl Workspace`): moved here from src/folder_zip.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
#[cfg(not(target_family = "wasm"))]
use crate::{folder_zip::save_path, l10n::tr, ui::ToastKind};
use gpui::*;
use std::path::PathBuf;

#[cfg(not(target_family = "wasm"))]
impl Workspace {
    /// 导出为压缩包… for the folder `dir` on disk (a top-level folder, or a folder in one).
    pub(crate) fn export_folder_zip(&mut self, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.row_menu = None;
        cx.notify();
        let top = self.store.folder_of_path(&dir).and_then(|k| self.store.top_path(&k)).unwrap_or_else(|| dir.clone());
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Quiet".into());
        let path = save_path(&format!("{name}.zip"), cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(mut out) = path.await else { return };
            if out.extension().is_none_or(|e| !e.eq_ignore_ascii_case("zip")) { out.set_extension("zip"); }
            let busy = tr("正在导出压缩包…", "Exporting .zip…");
            let _ = this.update(cx, |w, cx| w.show_toast_kind(ToastKind::Info, busy, cx));
            let done = cx.background_spawn(async move { fdl_core::zip_export::export(&top, &dir, &out) }).await;
            let _ = this.update(cx, |w, cx| {
                w.dismiss_progress(busy, cx);
                match done {
                    Ok(e) => {
                        let file = e.zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let mut t = crate::design::Toast::new(ToastKind::Success, crate::localized_format!("已导出到「{}」", "Exported to “{}”", file));
                        let missing = e.missing.len();
                        if missing > 0 {
                            t = t.description(crate::localized_count!(missing, "{missing} 个图片或附件没有找到", "{missing} picture or attachment wasn't found", "{missing} pictures or attachments weren't found"));
                        }
                        if crate::local_folders::can_reveal() {
                            let zip = e.zip.clone();
                            t = t.action(crate::local_folders::show_in_files(), move |_, cx| cx.reveal_path(&zip));
                        }
                        w.show_toast_with(t, cx);
                    }
                    Err(err) => {
                        log::warn!("export as zip: {err:#}");
                        w.show_toast_kind(ToastKind::Error, crate::l10n::text("导出失败，请重试"), cx);
                    }
                }
            });
        })
        .detach();
    }
}

#[cfg(target_family = "wasm")]
impl Workspace {
    pub(crate) fn export_folder_zip(&mut self, _: PathBuf, _: &mut Window, _: &mut Context<Self>) {}
}
