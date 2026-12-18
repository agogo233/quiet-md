//! 导出为压缩包… in a folder's "…" (a top-level folder's, a folder's in the sidebar or on its page):
//! the folder as one `.zip` where the user picks, its pictures and attachments inside wherever
//! the library keeps them (`fdl_core::zip_export`), so it opens with them anywhere once unpacked.
//! Made off the main thread; a toast says where it went, with 在访达中显示.

use crate::l10n::tr;
#[cfg(not(target_family = "wasm"))]
use gpui::*;
#[cfg(not(target_family = "wasm"))]
use std::path::PathBuf;

/// Whether this system can save one: not the web, not a phone (no save panel, no file manager).
pub(crate) fn offered() -> bool { !cfg!(any(target_family = "wasm", mobile)) }

/// The menu item's words.
pub(crate) fn label() -> &'static str { tr("导出为压缩包…", "Export as .zip…") }

#[cfg(not(target_family = "wasm"))]
/// Where to save: the system save panel in Downloads, or a scripted answer (`pick`).
pub(crate) fn save_path(name: &str, cx: &mut App) -> impl std::future::Future<Output = Option<PathBuf>> + use<> {
    let picked = crate::devtools::take_pick().and_then(|p| p.into_iter().next());
    let downloads = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
    let prompt = picked.is_none().then(|| cx.prompt_for_new_path(&downloads, Some(name)));
    async move {
        match prompt {
            Some(p) => p.await.ok().and_then(Result::ok).flatten(),
            None => picked,
        }
    }
}
