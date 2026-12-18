//! The window's side of `external_link` (its `impl Workspace`): moved here from src/external_link.rs,
//! which keeps the feature's own types and logic.
use crate::app::{Confirm, Workspace};
use crate::l10n::tr;
use crate::ui::ToastKind;
use fdl_core::vfs::PathExt as _;
use gpui::*;
use std::path::Path;
use crate::external_link::{Kind, kind, launch, opens_paths};

/// The front window's workspace, which shows the asks.
fn front(cx: &mut App) -> Option<WindowHandle<Workspace>> {
    cx.active_window().and_then(|w| w.downcast::<Workspace>()).or_else(|| cx.windows().into_iter().find_map(|w| w.downcast::<Workspace>()))
}

/// Opens a link from anywhere (a note, a table cell, a button): a web page at once (`link::open`);
/// a path or another app through the front window, asking first where it should. False when it is
/// not a link that opens (the caller says so with `link::not_opened`).
pub(crate) fn follow(cx: &mut App, url: &str) -> bool {
    match kind(url) {
        Kind::Web => crate::editor::open_link(cx, url),
        Kind::Refused => false,
        Kind::Path(_) if !opens_paths() => false,
        Kind::Path(_) | Kind::App(_) => {
            let Some(h) = front(cx) else { return false };
            let url = url.to_string();
            // The caller may be updating that window (a click in it): after it is done.
            cx.defer(move |cx| { let _ = h.update(cx, |w, window, cx| w.follow_link(&url, crate::shell::OpenIn::Here, window, cx)); });
            true
        }
    }
}

impl Workspace {
    /// A path or another app's link (`follow`): what it names opens, or the ask comes up.
    pub(crate) fn follow_link(&mut self, url: &str, how: crate::shell::OpenIn, window: &mut Window, cx: &mut Context<Self>) {
        // a page's own link (复制链接), straight to it: where `how` says, not through the system
        if crate::local_files::is_link(url) { return self.open_link_in(url, how, window, cx) }
        match kind(url) {
            Kind::Path(p) => self.open_local_path(&p, "", how, window, cx),
            Kind::App(scheme) => {
                if crate::prefs::prefs().link_schemes.contains(&scheme) { self.open_app_link(url, &scheme, cx) }
                else { self.confirm = Some(Confirm::OpenApp { url: url.to_string(), scheme, always: false }); cx.notify(); }
            }
            Kind::Web => { crate::editor::open_link(cx, url); }
            Kind::Refused => self.show_toast_kind(ToastKind::Info, crate::editor::link_not_opened(), cx),
        }
    }

    /// A file or folder a link names, by its full path (a relative link's, resolved, too): a page
    /// of the library opens as that page, a Markdown file here, a folder in the system's file
    /// manager, a file that would run a program asks first, any other file in its app.
    pub(crate) fn open_local_path(&mut self, path: &Path, anchor: &str, how: crate::shell::OpenIn, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = path.fs_canonicalize().ok().filter(|p| p.fs_exists()) else {
            return self.show_toast_kind(ToastKind::Error, tr("文件已移走或删除", "The file was moved or deleted"), cx);
        };
        // A folder of the library (a Markdown page's `@` mention of one, #471) opens as its page.
        let folder = path.fs_is_dir().then(|| self.entries.iter().find(|e| e.meta.folder.is_some()
            && self.store.folder_dir(Some(&e.id)).and_then(|d| d.fs_canonicalize().ok()).is_some_and(|d| d == path)).map(|e| e.id.clone())).flatten();
        if let Some(id) = folder { self.open_in(&id, how, window, cx); return; }
        let existing = self.entries.iter().find(|e| self.store.file_path(&e.id)
            .is_some_and(|p| p.file_name() == path.file_name() && p.fs_canonicalize().is_ok_and(|p| p == path))).map(|e| e.id.clone());
        if existing.is_none() && !(crate::local_files::is_markdown_path(&path) && path.fs_is_file()) {
            if !path.fs_is_dir() && crate::local_files::runs_program(&path) { self.confirm = Some(Confirm::RunFile(path)); cx.notify(); }
            else if crate::devtools::scripted() { eprintln!("devtools: open {}", path.display()) }
            else { cx.open_with_system(&path) }
            return;
        }
        let id = existing.or_else(|| self.store.open_local(&path).ok());
        let Some(id) = id else { return };
        self.entries.set(self.store.list());
        self.sort();
        if self.open_in(&id, how, window, cx) && !anchor.is_empty() && let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| {
                if let Some(id) = crate::markdown::find_heading(&e.core.doc, anchor) { e.scroll_to_block(id, cx); }
            });
        }
    }

    /// Another app's link, allowed: handed to the system; a toast when nothing took it.
    pub(crate) fn open_app_link(&mut self, url: &str, scheme: &str, cx: &mut Context<Self>) {
        if cfg!(target_os = "macos") || crate::devtools::scripted() {
            if !launch(url) { self.show_toast_kind(ToastKind::Error, &crate::localized_format!("没有能打开 {}: 链接的应用", "No app can open {}: links", scheme), cx) }
        } else { cx.open_url(url) }
    }

    /// 运行 in the ask for a file that would run a program: opened as the system opens it.
    pub(crate) fn run_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        if crate::devtools::scripted() { eprintln!("devtools: run {}", path.display()); return }
        cx.open_with_system(path);
    }

    /// 打开 in the ask for another app's link, with 始终允许 kept for its scheme.
    pub(crate) fn allow_app_link(&mut self, url: &str, scheme: &str, always: bool, cx: &mut Context<Self>) {
        if always { self.set_pref(|p| if !p.link_schemes.iter().any(|s| s == scheme) { p.link_schemes.push(scheme.to_string()) }, cx) }
        self.open_app_link(url, scheme, cx);
    }
}
