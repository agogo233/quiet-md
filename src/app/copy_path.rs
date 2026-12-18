//! The window's side of `copy_path` (its `impl Workspace`): moved here from src/copy_path.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use gpui::*;
use std::path::{Path, PathBuf};
use crate::copy_path::shown;

impl Workspace {
    /// Where row `id` is on disk (see the module comment).
    pub(crate) fn disk_path(&self, id: &str) -> Option<PathBuf> {
        if let Some(key) = crate::shared_store::top_of_row(id) { return self.store.top_path(key); }
        let doc = self.note_or(id);
        self.store.file_path(&doc).or_else(|| self.store.folder_dir(Some(id)))
    }

    /// Row `id`'s path from its top-level folder (`None` for the top-level folder itself).
    pub(crate) fn relative_path(&self, id: &str) -> Option<PathBuf> {
        let path = self.disk_path(id)?;
        let top = self.store.top_path(&self.store.top_of(id)?)?;
        path.strip_prefix(&top).ok().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
    }

    /// 复制路径 (`relative`: 复制相对路径) of row `id`, plain text on the clipboard.
    pub(crate) fn copy_path(&mut self, id: &str, relative: bool, cx: &mut Context<Self>) {
        self.row_menu = None;
        let path = if relative { self.relative_path(id) } else { self.disk_path(id) };
        if let Some(p) = path {
            // scripted runs keep off the system clipboard
            let text = shown(&p);
            match crate::clipboard::FAKE_CLIPBOARD.lock().unwrap().as_mut() {
                Some(f) => { f.text = text; f.html = None; }
                None => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            }
            self.show_toast(if relative { crate::l10n::tr("已复制相对路径", "Relative path copied") } else { crate::l10n::tr("已复制路径", "Path copied") }, cx);
        }
        cx.notify();
    }

    /// The shortcuts: the page in front, a document or a folder's page.
    pub(crate) fn copy_current_path(&mut self, relative: bool, cx: &mut Context<Self>) {
        let id = match self.view {
            crate::shell::View::Doc => self.current.clone(),
            crate::shell::View::Folder => self.folder_current.clone(),
            _ => None,
        };
        if let Some(id) = id { self.copy_path(&id, relative, cx); }
    }
}

/// The two menu items, for a row menu (`relative`: whether 复制相对路径 is offered).
/// None on the web, nor on a phone: their paths are the browser's or the app's own, nothing another program can open.
pub(crate) fn items(id: &str, relative: bool, cx: &Context<Workspace>) -> Vec<crate::design::MenuItem> {
    if cfg!(any(target_family = "wasm", mobile)) { return vec![] }
    let item = |key: &'static str, label: &'static str| crate::design::MenuItem::new(key).icon("copy").label(label);
    let (a, b) = (id.to_string(), id.to_string());
    let mut out = vec![item("rm-copy-path", crate::l10n::tr("复制路径", "Copy Path")).on_click(cx.listener(move |w, _, _, cx| w.copy_path(&a, false, cx)))];
    if relative { out.push(item("rm-copy-rel", crate::l10n::tr("复制相对路径", "Copy Relative Path")).on_click(cx.listener(move |w, _, _, cx| w.copy_path(&b, true, cx)))); }
    out
}
