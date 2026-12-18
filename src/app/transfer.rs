//! The window's side of `transfer` (its `impl Workspace`): moved here from src/transfer.rs,
//! which keeps the feature's own types and logic.
use fdl_core::vfs::PathExt as _;
use crate::app::Workspace;
use crate::printing::{self, Job};
use crate::design::{Button, Dialog, scrim};
use crate::design::Pointer;
use crate::ui::ToastKind;
use gpui::*;
use std::path::{Path, PathBuf};
use crate::transfer::{Choice, ExportMd, IMPORT_FOLDER_LIMIT, ImportApps, ImportKind, ImportPick, Imported, ImportedFiles, Listed, cloud_skipped, file_name, import_all, import_list, import_problems, import_tree, is_siyuan_zip, open_paths, radio, save_path, scan_folder};

/// What to do with a folder 导入文件夹 brought in (a drop puts it in its slot).
pub(crate) type AfterImport = Box<dyn FnOnce(&mut Workspace, &str)>;

/// What `import_paths_then` does with what it made, once it is in (a drop puts it in its slot).
pub(crate) type AfterImports = Box<dyn FnOnce(&mut Workspace, &[String])>;

/// The modal mask (the window dimmed) and its dialog.
fn mask(id: &'static str, dialog: impl IntoElement, close: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static, cx: &mut Context<Workspace>) -> AnyElement {
    deferred(
        scrim()
            .id(id)
            .on_mouse_down(MouseButton::Left, cx.listener(move |w, _, _, cx| close(w, cx)))
            .child(dialog),
    )
    .with_priority(3)
    .into_any_element()
}

impl Workspace {
    fn close_menus(&mut self) {
        self.doc_menu = false;
        self.doc_sub = None;
        self.row_menu = None;
    }

    /// Titles of `id`'s child pages, for its 子页面列表 blocks.
    fn sub_page_titles(&self, id: &str) -> Vec<String> {
        crate::tree::Tree::new(&self.entries).children(Some(id)).iter().map(|e| e.title.clone()).collect()
    }

    /// 下载为 → Markdown: the 导出 Markdown 设置 first.
    pub fn open_export_md(&mut self, id: &str, cx: &mut Context<Self>) {
        self.close_menus();
        self.export_md = Some(ExportMd { id: id.to_string(), all: false });
        cx.notify();
    }

    /// 导出: the .md where the user picks; 所有内容 copies local images into
    /// `<name>.assets` beside it.
    fn export_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ExportMd { id, all }) = self.export_md.take() else { return };
        cx.notify();
        let Some(doc) = self.doc_of(&id, cx) else { return };
        let subs = self.sub_page_titles(&id);
        let path = save_path(&format!("{}.md", file_name(&doc)), cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(path) = path.await else { return };
            let written = crate::markdown::export_to(&doc, &path, &subs, all, &crate::store::Store::active_dir(), Some(fdl_core::table::block_markdown));
            let missing = *written.as_ref().unwrap_or(&0);
            if written.is_err() {
                let _ = this.update(cx, |w, cx| w.show_toast_kind(ToastKind::Error, crate::l10n::text("导出失败，请重试"), cx));
            } else if missing > 0 {
                let _ = this.update(cx, |w, cx| w.show_toast_kind(ToastKind::Error, &crate::localized_count!(missing, "已导出，{missing} 个图片或附件复制失败", "Exported; {missing} image or attachment failed to copy", "Exported; {missing} images or attachments failed to copy"), cx));
            }
        })
        .detach();
    }

    /// 下载为 → PDF: the page laid out on A4 by WebKit, saved where the user picks.
    pub fn export_pdf(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menus();
        if !printing::SUPPORTED {
            self.show_toast_kind(ToastKind::Error, crate::l10n::tr("打印和导出 PDF 需要 macOS 或 Windows", "Printing and PDF export need macOS or Windows"), cx);
            return;
        }
        cx.notify();
        let Some(doc) = self.doc_of(id, cx) else { return };
        let subs = self.sub_page_titles(id);
        let name = file_name(&doc);
        let path = save_path(&format!("{name}.pdf"), cx);
        let view = crate::platform::handle_of(window);
        cx.spawn_in(window, async move |this, cx| {
            let Some(mut path) = path.await else { return };
            // The save panel lets the name lose its `.pdf`; add it back, but never
            // replace a file the panel didn't ask about.
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                let mut p = path.into_os_string();
                p.push(".pdf");
                path = PathBuf::from(p);
                if path.fs_exists() {
                    let msg = crate::localized_format!("已有同名文件：{}", "A file with this name already exists: {}", path.display());
                    let _ = this.update(cx, |w, cx| w.show_toast_kind(ToastKind::Error, &msg, cx));
                    return;
                }
            }
            let _ = this.update(cx, |w, cx| w.show_toast_kind(ToastKind::Info, crate::l10n::text("正在导出文档"), cx));
            let style = crate::themes::active();
            let html = crate::html::to_html(&doc, &crate::html::Options { sub_pages: &subs, style });
            let _ = fdl_core::vfs::remove_file(&path);
            let res = printing::run(html, name, Job::Pdf(path.clone()), view, cx).await;
            let ok = matches!(res, Ok(true)) && path.fs_is_file();
            let _ = this.update(cx, |w, cx| {
                if ok {
                    w.dismiss_progress(crate::l10n::text("正在导出文档"), cx);
                } else {
                    w.show_toast_kind(ToastKind::Error, crate::l10n::text("导出失败，请重试"), cx);
                }
            });
        })
        .detach();
    }

    /// 打印: the system print panel over the same A4 layout as PDF.
    pub fn print_doc(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menus();
        if !printing::SUPPORTED {
            self.show_toast_kind(ToastKind::Error, crate::l10n::tr("打印和导出 PDF 需要 macOS 或 Windows", "Printing and PDF export need macOS or Windows"), cx);
            return;
        }
        let Some(doc) = self.doc_of(id, cx) else { return };
        let subs = self.sub_page_titles(id);
        let name = file_name(&doc);
        let html = crate::html::to_html(&doc, &crate::html::Options { sub_pages: &subs, style: crate::themes::active() });
        let view = crate::platform::handle_of(window);
        self.show_toast_kind(ToastKind::Info, crate::l10n::text("文档打印中"), cx);
        cx.spawn_in(window, async move |this, cx| {
            let res = printing::run(html, name, Job::Print, view, cx).await;
            let _ = this.update(cx, |w, cx| match res {
                Ok(_) => w.dismiss_progress(crate::l10n::text("文档打印中"), cx),
                Err(e) => w.show_toast_kind(ToastKind::Error, &e, cx),
            });
        })
        .detach();
    }

    /// 上传 / 导入为文档: pick Markdown or DocxXML files, each becoming a
    /// document; the last one opens.
    pub fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menus();
        if self.still_loading(cx) { return }
        cx.notify();
        let paths = open_paths(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(paths) = paths.await else { return };
            let _ = this.update_in(cx, |w, window, cx| w.import_paths(&paths, None, true, window, cx));
        })
        .detach();
    }

    /// Import files into `parent` (a folder; None: the top of 我的文档); with
    /// `open`, the last one opens (a drop on a list stays on the list).
    pub(crate) fn import_paths(&mut self, paths: &[PathBuf], parent: Option<String>, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.import_paths_then(paths, parent, open, None, window, cx)
    }

    /// `import_paths` of files and folders, then `then` with what came in at `parent`.
    /// A lone folder is 导入文件夹's (its own messages); with files beside it, all in one import (`import_all`).
    pub(crate) fn import_paths_then(&mut self, paths: &[PathBuf], parent: Option<String>, open: bool, then: Option<AfterImports>, window: &mut Window, cx: &mut Context<Self>) {
        // 思源笔记 (a workspace, a notebook folder, a .sy.zip): its own import, with its report.
        if let [p] = paths && fdl_core::siyuan::recognizes(p) { return self.import_siyuan(p, parent, window, cx); }
        let paths: Vec<PathBuf> = paths.iter().filter(|p| !is_siyuan_zip(p)).cloned().collect();
        let paths = paths.as_slice();
        if paths.is_empty() { return; }
        if let [dir] = paths && dir.fs_is_dir() {
            let then = then.map(|t| Box::new(move |w: &mut Workspace, id: &str| t(w, &[id.to_string()])) as AfterImport);
            return self.import_folder_then(dir, parent, open, then, window, cx);
        }
        if self.store.file_task_busy() || self.file_history.busy { return; }
        // Behind a rename or move on its way: the folder it goes into may be the one moving.
        if self.tree_writes_pending() {
            let (later, into) = (paths.to_vec(), parent.clone());
            self.after_tree_writes(move |w, window, cx| w.import_paths_then(&later, into, open, then, window, cx));
            return;
        }
        let held = std::rc::Rc::new(std::cell::Cell::new(then));
        let (again, retry, later) = (paths.to_vec(), parent.clone(), held.clone());
        if !self.save_before(cx, move |w, window, cx| w.import_paths_then(&again, retry.clone(), open, later.take(), window, cx)) {
            return;
        }
        let then = held.take();
        let Some((key, mut writer)) = self.store.tree_writer(parent.as_deref()) else { return self.show_toast_kind(ToastKind::Error, &crate::shared_store::no_folder().to_string(), cx) };
        let Some(task_guard) = self.store.begin_file_task() else { return };
        let place = self.place_name(parent.as_deref());
        let parent = self.store.real_parent(parent.as_deref()).map(str::to_string);
        let paths = paths.to_vec();
        let task = cx.background_executor().spawn(async move {
            let journal = writer.track_file_changes();
            let batch = writer.begin_batch().is_ok();
            let mut brought = import_all(&mut writer, &paths, parent.as_deref());
            if batch && writer.end_batch().is_err() { brought.bad = true; }
            (ImportedFiles { brought, changes: journal.take() }, Listed::of(key, writer))
        });
        self.show_toast_kind(ToastKind::Info, crate::l10n::tr("正在导入…", "Importing…"), cx);
        cx.spawn_in(window, async move |this, cx| {
            let (imported, listed) = task.await;
            drop(task_guard);
            let _ = this.update_in(cx, |w, window, cx| {
                w.take_import(listed, cx);
                w.remember_file_changes(imported.changes, crate::l10n::tr("导入", "Import"));
                let b = imported.brought;
                let made: Vec<String> = b.made.iter().map(|(id, _)| id.clone()).collect();
                if let Some(then) = then { then(w, &made); }
                for (id, _) in b.made.iter().filter(|(_, folder)| *folder) { w.reveal_in_tree(id); }
                // The last document, else the last folder.
                if let Some(id) = b.last.clone().or_else(|| made.last().cloned()).filter(|_| open) { w.reveal_in_tree(&id); w.open(&id, window, cx); }
                if let Some(files) = b.too_many {
                    w.show_toast_kind(ToastKind::Error, &crate::localized_format!("共有 {} 个文件，一次最多导入 {} 个", "There are {} files; up to {} can be imported at once", files, IMPORT_FOLDER_LIMIT), cx);
                } else if b.bad { w.show_toast_kind(ToastKind::Error, crate::l10n::text("导入失败，请检查文件格式"), cx); }
                else if let Some(msg) = import_problems(b.failed, b.cloud) { w.show_toast_kind(ToastKind::Error, &msg, cx); }
                else if b.done == 0 && b.empty > 0 { w.show_toast_kind(ToastKind::Error, crate::l10n::tr("请选含有 Markdown 或 XML 文件的文件夹", "Pick a folder with Markdown or XML files"), cx); }
                // 导入 copies: say into where, and that the originals stay as they were.
                else { w.show_toast_with(crate::design::Toast::new(ToastKind::Success, crate::localized_count!(b.done, "已复制 {} 个文件到「{}」", "Copied {} file into “{}”", "Copied {} files into “{}”", b.done, place))
                    .description(crate::l10n::tr("原文件保持原样", "The originals stay as they were")), cx); }
                cx.notify();
            });
        }).detach();
    }

    /// 导入 (a folder's "+", the app menu): what it imports goes
    /// into the folder shown, or the top of 我的文档.
    pub(crate) fn open_import_kind(&mut self, kind: ImportKind, parent: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_import_kind_asking(kind, parent, true, window, cx)
    }

    /// `open_import_kind`; `ask`: a folder picked that is an Obsidian vault asks first (not when that was just answered).
    fn open_import_kind_asking(&mut self, kind: ImportKind, parent: Option<String>, ask: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menus();
        cx.notify();
        let picked = crate::devtools::take_pick();
        let (folders, extensions): (bool, &[&str]) = match kind {
            ImportKind::Markdown => (false, &["md", "markdown", "mdown", "mdx"]),
            ImportKind::Folder => (true, &[]),
            // A workspace or notebook folder, or a `.sy.zip`.
            ImportKind::SiYuan => (true, &["zip"]),
            ImportKind::DocxXml => (false, &["xml"]),
            ImportKind::Csv => (false, &["csv", "tsv"]),
        };
        let options = PathPromptOptions {
            files: !folders || !extensions.is_empty(), directories: folders, multiple: !folders,
            // The confirm button says where the copy goes.
            prompt: Some(crate::localized_format!("导入到「{}」", "Import into “{}”", self.place_name(parent.as_deref())).into()),
            extensions: (!extensions.is_empty()).then(|| extensions.iter().map(|e| SharedString::from(*e)).collect()),
        };
        let prompt = picked.is_none().then(|| cx.prompt_for_paths(options));
        cx.spawn_in(window, async move |this, cx| {
            let paths = match prompt {
                Some(p) => p.await.ok().and_then(Result::ok).flatten(),
                None => picked,
            };
            let Some(paths) = paths.filter(|p| !p.is_empty()) else { return };
            let _ = this.update_in(cx, |w, window, cx| match kind {
                // An Obsidian vault: ask first, open where it is or copy (the 从其他应用导入 panel).
                ImportKind::Folder if ask && paths[0].join(".obsidian").is_dir() => {
                    let name = paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    w.open_import_apps(parent.clone(), window, cx);
                    if let Some(a) = w.import_apps.as_mut() { a.choose = Some(Choice::At(paths[0].clone(), name)); }
                }
                ImportKind::Folder => w.import_folder(&paths[0], parent.clone(), true, window, cx),
                ImportKind::SiYuan => w.import_siyuan(&paths[0], parent.clone(), window, cx),
                _ => w.import_paths(&paths, parent.clone(), true, window, cx),
            });
        })
        .detach();
    }

    /// 从其他应用导入…: the panel listing the apps notes come in from, and their folders found
    /// on this computer, which are looked for meanwhile. What it imports goes into `parent`.
    pub(crate) fn open_import_apps(&mut self, parent: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menus();
        self.import_apps = Some(ImportApps { parent, found: None, choose: None });
        // Never a folder already open here, nor one around or inside it.
        let skip: Vec<PathBuf> = self.store.top_folders().into_iter().map(|(_, _, p, _)| p).collect();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx.background_executor().spawn(async move { crate::import_sources::discover(&skip) }).await;
            let _ = this.update(cx, |w, cx| if let Some(a) = w.import_apps.as_mut() { a.found = Some(found); cx.notify(); });
        }).detach();
        cx.notify();
    }

    fn close_import_apps(&mut self, cx: &mut Context<Self>) { self.import_apps = None; cx.notify(); }

    /// An app picked in the panel: its own file picker, then its import.
    fn import_from_source(&mut self, source: crate::import_sources::Source, window: &mut Window, cx: &mut Context<Self>) {
        // Obsidian: first, where it is or a copy.
        if source == crate::import_sources::Source::Obsidian { return self.toggle_choice(Choice::Pick, cx) }
        let Some(apps) = self.import_apps.take() else { return };
        self.open_import_kind(source.kind(), apps.parent, window, cx);
    }

    /// A found folder picked in the panel: straight in, under the name it showed.
    fn import_found(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.import_apps.as_ref().and_then(|a| a.found.as_ref()).and_then(|f| f.get(i)).filter(|f| f.source() == crate::import_sources::Source::Obsidian) {
            return self.toggle_choice(Choice::At(f.path.clone(), f.name.clone()), cx);
        }
        let Some(apps) = self.import_apps.take() else { return };
        let Some(f) = apps.found.and_then(|f| f.into_iter().nth(i)) else { return cx.notify() };
        match f.source().kind() {
            ImportKind::SiYuan => self.import_siyuan(&f.path, apps.parent, window, cx),
            _ => self.import_folder_as(&f.path, Some(f.name), apps.parent, true, None, window, cx),
        }
        cx.notify();
    }

    fn toggle_choice(&mut self, c: Choice, cx: &mut Context<Self>) {
        if let Some(a) = self.import_apps.as_mut() { a.choose = if a.choose.as_ref() == Some(&c) { None } else { Some(c) }; }
        cx.notify();
    }

    /// The vault asked about: used where it is (打开, recommended: Obsidian goes on using it), or copied in (导入).
    fn choose_vault(&mut self, in_place: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(apps) = self.import_apps.take() else { return };
        match (apps.choose, in_place) {
            (Some(Choice::Pick), true) => self.open_folder_dialog(window, cx),
            (Some(Choice::Pick), false) => self.open_import_kind_asking(ImportKind::Folder, apps.parent, false, window, cx),
            (Some(Choice::At(p, _)), true) => self.add_folders(&[p], window, cx),
            (Some(Choice::At(p, name)), false) => self.import_folder_as(&p, Some(name), apps.parent, true, None, window, cx),
            (None, _) => {}
        }
        cx.notify();
    }

    /// What 原位打开 and 导入一份副本 do, as two rows under the vault they are about. Android can
    /// only copy a picked folder in, so there 原位打开 is left out (#740).
    fn vault_rows(&self, place: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use crate::design::MenuItem;
        let in_place = !cfg!(target_os = "android");
        in_place.then(|| MenuItem::new("vault-in-place").icon("folder").label(crate::l10n::tr("原位打开（推荐）", "Open where it is (recommended)"))
                .description(crate::l10n::tr("和 Obsidian 共用同一份文件", "Shared with Obsidian"))
                .ml(px(24.)).on_click(cx.listener(|w, _, window, cx| w.choose_vault(true, window, cx))).into_any_element()).into_iter().chain([
            MenuItem::new("vault-copy").icon("copy").label(crate::l10n::tr("导入一份副本", "Import a copy"))
                .description(crate::localized_format!("复制到「{}」", "Copies into “{}”", place))
                .ml(px(24.)).on_click(cx.listener(|w, _, window, cx| w.choose_vault(false, window, cx))).into_any_element(),
        ]).collect()
    }

    /// Where an import into `parent` lands, by name (None: the top-level folder in front).
    pub(crate) fn place_name(&self, parent: Option<&str>) -> String {
        match parent {
            Some(p) => self.entries.iter().find(|e| e.id == p).map(|e| if crate::shared_store::top_of_row(&e.id).is_some() { self.folder_name(&e.top) } else { crate::l10n::display_title(&e.title) }).unwrap_or_default(),
            None => self.front_top_name(),
        }
    }

    /// The 从其他应用导入… panel (`Dialog`): each app with what to pick, then what was found here.
    pub(crate) fn render_import_apps(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::design::{MenuItem, MenuLabel};
        use crate::import_sources::Source;
        let apps = self.import_apps.as_ref()?;
        let chevron = || crate::design::icon("chevron-right", 16., crate::design::color::muted_foreground());
        let place = self.place_name(apps.parent.as_deref());
        let mut sources: Vec<AnyElement> = vec![];
        for s in Source::ALL {
            sources.push(MenuItem::new(SharedString::from(format!("import-app-{}", s.key()))).icon(s.icon()).label(s.name()).description(s.hint())
                .child(chevron()).on_click(cx.listener(move |w, _, window, cx| w.import_from_source(s, window, cx))).into_any_element());
            if s == Source::Obsidian && apps.choose == Some(Choice::Pick) { sources.extend(self.vault_rows(&place, cx)); }
        }
        // A vault picked through 导入文件夹… and not among those found: asked about above the list.
        let asked = match &apps.choose { Some(Choice::At(p, name)) if !apps.found.as_ref().is_some_and(|f| f.iter().any(|f| &f.path == p)) => Some(name.clone()), _ => None };
        let asked = asked.map(|name| crate::table::style::inset_list("import-vault-ask")
            .child(MenuLabel::new(crate::localized_format!("「{}」是一个 Obsidian 库", "“{}” is an Obsidian vault", name)))
            .children(self.vault_rows(&place, cx)));
        let found = apps.found.as_ref().filter(|f| !f.is_empty()).map(|found| {
            // the shared scrollbar in its own lane, as the table's inset lists keep it
            crate::design::scroll::make_room(crate::table::style::inset_list("import-found-list").max_h(px(220.)).overflow_y_scroll().track_scroll(&crate::design::scroll::handle("import-found-list")), "import-found-list", crate::design::menu::PAD)
                .child(MenuLabel::new(crate::l10n::tr("在这台电脑上找到", "Found on this computer")))
                .children(found.iter().enumerate().flat_map(|(i, f)| {
                    let row = MenuItem::new(("import-found", i)).icon(f.source().icon()).label(f.title()).description(f.desc())
                        .child(chevron()).on_click(cx.listener(move |w, _, window, cx| w.import_found(i, window, cx))).into_any_element();
                    let open = matches!(&apps.choose, Some(Choice::At(p, _)) if *p == f.path);
                    std::iter::once(row).chain(if open { self.vault_rows(&place, cx) } else { vec![] })
                }).collect::<Vec<_>>())
                .child(crate::design::scroll::bar("import-found-list", &crate::design::scroll::handle("import-found-list"), crate::design::geo().menu_r))
        });
        let ws = cx.entity().downgrade();
        let dialog = Dialog::new("import-apps")
            .keys(&self.dialog_focus, move |_, cx| { let _ = ws.update(cx, |w, cx| w.close_import_apps(cx)); }, None::<fn(&mut Window, &mut App)>)
            .relative()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .title(crate::l10n::tr("从其他应用导入", "Import from Another App"))
            .description(crate::localized_format!("笔记来自哪个应用？导入的是副本，放进「{}」，原来的文件不会被改动。", "Which app are your notes in? Imports are copies, put in “{}”; your files stay as they are.", place))
            .closable(cx.listener(|w, _, _, cx| w.close_import_apps(cx)))
            .children(asked)
            .child(crate::table::style::inset_list("import-app-list").children(sources))
            .children(found);
        Some(deferred(scrim().id("import-apps-mask").on_mouse_down(MouseButton::Left, cx.listener(|w, _, _, cx| w.close_import_apps(cx))).child(dialog))
            .with_priority(3).into_any_element())
    }

    /// The 导入 rows, bringing things into `parent` (None: the top-level folder in front): the 导入 submenu
    /// of every 新建 menu.
    pub(crate) fn import_items(&self, parent: Option<String>, cx: &mut Context<Self>) -> Vec<crate::design::MenuItem> {
        import_list().into_iter().map(|(id, glyph, label, desc, pick)| {
            let parent = parent.clone();
            let row = crate::design::MenuItem::new(id).icon(glyph).label(label);
            match desc { Some(d) => row.description(d), None => row }.on_click(cx.listener(move |w, _, window, cx| w.run_import(pick, parent.clone(), window, cx)))
        }).collect()
    }

    /// What a 导入 row does, into `parent` (from a click or the keyboard).
    pub(crate) fn run_import(&mut self, pick: ImportPick, parent: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.create_menu = None;
        match pick { ImportPick::Kind(kind) => self.open_import_kind(kind, parent, window, cx), ImportPick::Apps => self.open_import_apps(parent, window, cx) }
    }

    /// 导入文件夹: pick a folder; it lands at the top of 我的文档 as a folder,
    /// its sub-folders as folders, its Markdown and DocxXML files as documents.
    pub fn open_import_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.still_loading(cx) { return }
        self.open_import_kind(ImportKind::Folder, None, window, cx);
    }

    /// Import `dir` as a folder inside `parent` (None: the top of 我的文档).
    pub(crate) fn import_folder(&mut self, dir: &Path, parent: Option<String>, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.import_folder_then(dir, parent, open, None, window, cx);
    }

    /// `import_folder`, then `then` with the new folder once it is in.
    pub(crate) fn import_folder_then(&mut self, dir: &Path, parent: Option<String>, open: bool, then: Option<AfterImport>, window: &mut Window, cx: &mut Context<Self>) {
        self.import_folder_as(dir, None, parent, open, then, window, cx);
    }

    /// `import_folder_then` under `name` (None: the folder's own), as an app's
    /// iCloud folder, called Documents, comes in under the app's name.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn import_folder_as(&mut self, dir: &Path, name: Option<String>, parent: Option<String>, open: bool, then: Option<AfterImport>, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.file_task_busy() || self.file_history.busy { return; }
        if self.tree_writes_pending() {
            let (later, named, into) = (dir.to_path_buf(), name.clone(), parent.clone());
            self.after_tree_writes(move |w, window, cx| w.import_folder_as(&later, named, into, open, then, window, cx));
            return;
        }
        let held = std::rc::Rc::new(std::cell::Cell::new(then));
        let (again, named, retry, later) = (dir.to_path_buf(), name.clone(), parent.clone(), held.clone());
        if !self.save_before(cx, move |w, window, cx| w.import_folder_as(&again, named.clone(), retry.clone(), open, later.take(), window, cx)) {
            return;
        }
        let then = held.take();
        // Scanning and writing hundreds of files takes seconds (an fsync each),
        // so it runs on its own store off the window's thread; the library
        // lock keeps it one write, as `tree_writer` does for drags.
        let Some((key, mut writer)) = self.store.tree_writer(parent.as_deref()) else { return self.show_toast_kind(ToastKind::Error, &crate::shared_store::no_folder().to_string(), cx) };
        let Some(task_guard) = self.store.begin_file_task() else { return };
        let parent = self.store.real_parent(parent.as_deref()).map(str::to_string);
        let dir = dir.to_path_buf();
        let task = cx.background_executor().spawn(async move {
            match scan_folder(&dir, 0) {
                None => Imported::Empty { cloud: 0 },
                Some(tree) if tree.files == 0 => Imported::Empty { cloud: tree.cloud },
                Some(tree) if tree.files > IMPORT_FOLDER_LIMIT => Imported::TooMany(tree.files),
                Some(mut tree) => {
            if let Some(n) = name { tree.name = n; }
            let journal = writer.track_file_changes();
            let mut failed = 0;
            // One write for the whole folder: each file is written where it
            // goes and the index once at the end (120 notes took 7 s one by one).
            // Without the batch each file is still written on its own.
            let batch = writer.begin_batch().is_ok();
            let top = import_tree(&mut writer, &tree, parent.as_deref(), &mut failed);
            let saved = if batch { writer.end_batch() } else { Ok(()) };
            let changes = journal.take();
            Imported::Done { top, failed, cloud: tree.cloud, saved, changes, listed: Listed::of(key, writer) }
                }
            }
        });
        self.show_toast_kind(ToastKind::Info, crate::l10n::tr("正在导入…", "Importing…"), cx);
        cx.spawn_in(window, async move |this, cx| {
            let imported = task.await;
            drop(task_guard);
            let _ = this.update_in(cx, |w, window, cx| w.finish_import_folder(imported, open, then, window, cx));
        }).detach();
    }

    /// 导入思源笔记: a workspace, notebook or `.sy.zip` into `parent`, off the
    /// window's thread on its own store as `import_folder_then` does.
    pub(crate) fn import_siyuan(&mut self, path: &Path, parent: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.file_task_busy() || self.file_history.busy { return; }
        let (later, into) = (path.to_path_buf(), parent.clone());
        if self.after_tree_writes(move |w, window, cx| w.import_siyuan(&later, into, window, cx)) { return; }
        if !fdl_core::siyuan::recognizes(path) {
            return self.show_toast_kind(ToastKind::Error, crate::l10n::tr("请选择思源笔记的工作空间、笔记本文件夹或 .sy.zip 文件", "Pick a SiYuan workspace, notebook folder or .sy.zip file"), cx);
        }
        let (again, retry) = (path.to_path_buf(), parent.clone());
        if !self.save_before(cx, move |w, window, cx| w.import_siyuan(&again, retry.clone(), window, cx)) { return; }
        let Some((key, mut writer)) = self.store.tree_writer(parent.as_deref()) else { return self.show_toast_kind(ToastKind::Error, &crate::shared_store::no_folder().to_string(), cx) };
        let Some(task_guard) = self.store.begin_file_task() else { return };
        let parent = self.store.real_parent(parent.as_deref()).map(str::to_string);
        let path = path.to_path_buf();
        let task = cx.background_executor().spawn(async move {
            let journal = writer.track_file_changes();
            let batch = writer.begin_batch().is_ok();
            let done = crate::siyuan::import(&mut writer, &path, parent.as_deref());
            let saved = if batch { writer.end_batch() } else { Ok(()) };
            let changes = journal.take();
            (done.and_then(|d| saved.map(|_| d)), changes, Listed::of(key, writer))
        });
        self.show_toast_kind(ToastKind::Info, crate::l10n::tr("正在导入…", "Importing…"), cx);
        cx.spawn_in(window, async move |this, cx| {
            let (done, changes, listed) = task.await;
            drop(task_guard);
            let _ = this.update_in(cx, |w, window, cx| {
                w.take_import(listed, cx);
                w.remember_file_changes(changes, crate::l10n::tr("导入思源笔记", "Import from SiYuan"));
                match done {
                    Ok((top, report)) => {
                        if let Some(id) = &top { w.reveal_in_tree(id); w.open(id, window, cx); }
                let (error, text) = crate::siyuan::summary(&report);
                        w.show_toast_kind(if error { ToastKind::Error } else { ToastKind::Info }, &text, cx);
                    }
                    Err(e) => w.show_toast_with(crate::design::Toast::new(ToastKind::Error, crate::l10n::tr("导入中断", "Import stopped")).description(crate::l10n::diagnostic(&e.to_string())), cx),
                }
                cx.notify();
            });
        }).detach();
    }

    /// 设置 › 关于 › 导入最新的开始指南: this build's guides as a new folder at the top of the
    /// default top-level folder (the one the first launch put them in, `default_folder`), named
    /// for the interface language and numbered when taken; written off the window's thread
    /// on its own store as `import_siyuan` does, then shown in the sidebar with its first page
    /// open. One step of the folders' history: 撤销 takes the whole folder back.
    pub(crate) fn import_guides(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.store.file_task_busy() || self.file_history.busy { return; }
        if self.after_tree_writes(move |w, window, cx| w.import_guides(window, cx)) { return; }
        if !self.save_before(cx, move |w, window, cx| w.import_guides(window, cx)) { return; }
        let row = self.default_folder();
        let Some((key, mut writer)) = row.as_deref().and_then(|r| self.store.tree_writer(Some(r))) else { return self.show_toast_kind(ToastKind::Error, &crate::shared_store::no_folder().to_string(), cx) };
        let Some(task_guard) = self.store.begin_file_task() else { return };
        let files = crate::guides::import_files(crate::l10n::lang() == crate::l10n::Lang::Zh);
        let name = crate::l10n::tr("Quiet 指南", "Quiet Guide");
        let task = cx.background_executor().spawn(async move {
            let journal = writer.track_file_changes();
            let done = writer.import_guides(&files, name);
            let changes = journal.take();
            (done, changes, Listed::of(key, writer))
        });
        self.show_toast_kind(ToastKind::Info, crate::l10n::tr("正在导入…", "Importing…"), cx);
        cx.spawn_in(window, async move |this, cx| {
            let (done, changes, listed) = task.await;
            drop(task_guard);
            let _ = this.update_in(cx, |w, window, cx| {
                w.take_import(listed, cx);
                match done {
                    Ok(folder) => {
                        w.remember_file_changes(changes, crate::l10n::tr("导入开始指南", "Import the guide"));
                        // 欢迎使用 Quiet: the folder's first page, as a first launch opens it.
                        let first = w.level_entries(Some(&folder)).iter().find(|e| e.meta.folder.is_none()).map(|e| e.id.clone());
                        w.reveal_in_tree(&folder);
                        if let Some(id) = &first { w.reveal_in_tree(id); w.open(id, window, cx); }
                        let title = w.entries.iter().find(|e| e.id == folder).map(|e| crate::l10n::display_title(&e.title)).unwrap_or_else(|| name.to_string());
                        w.show_toast_with(crate::design::Toast::new(ToastKind::Success, crate::localized_format!("已导入「{}」到「{}」", "Imported “{}” into “{}”", title, w.place_name(row.as_deref())))
                            .description(crate::l10n::tr("已有的指南和文档保持原样", "Your existing guides and documents stay as they were")), cx);
                    }
                    Err(e) => w.show_toast_with(crate::design::Toast::new(ToastKind::Error, crate::l10n::tr("未能导入开始指南", "Couldn’t import the guide")).description(crate::l10n::diagnostic(&e.to_string())), cx),
                }
                cx.notify();
            });
        }).detach();
    }

    /// After an import written off the window's thread, its file task let go (`open` waits while
    /// one runs): the window's library takes over what the writer read and wrote (`Store::adopt`),
    /// so opening a new page finds it, and the list the writer made there. Reading the library
    /// again here instead held the window 90 ms for 2000 notes.
    fn take_import(&mut self, listed: Listed, cx: &mut Context<Self>) {
        let Listed { key, writer, entries } = listed;
        let entries = self.store.adopt_listed(&key, writer, entries);
        self.sync_peers(cx, &entries, None);
        self.entries.set(entries);
        self.sort();
    }

    fn finish_import_folder(&mut self, imported: Imported, open: bool, then: Option<AfterImport>, window: &mut Window, cx: &mut Context<Self>) {
        let (top, failed, cloud, saved, changes) = match imported {
            Imported::Empty { cloud } => {
                let msg = if cloud > 0 { cloud_skipped(cloud) } else { crate::l10n::tr("请选含有 Markdown 或 XML 文件的文件夹", "Pick a folder with Markdown or XML files").to_string() };
                self.show_toast_kind(ToastKind::Error, &msg, cx);
                return;
            }
            Imported::TooMany(files) => {
                self.show_toast_kind(ToastKind::Error, &crate::localized_format!("文件夹里有 {} 个文件，一次最多导入 {} 个", "The folder has {} files; up to {} can be imported at once", files, IMPORT_FOLDER_LIMIT), cx);
                return;
            }
            Imported::Done { top, failed, cloud, saved, changes, listed } => { self.take_import(listed, cx); (top, failed, cloud, saved, changes) }
        };
        self.remember_file_changes(changes, crate::l10n::tr("导入文件夹", "Import folder"));
        if let Some(id) = top.clone() {
            if let Some(then) = then { then(self, &id); }
            self.reveal_in_tree(&id);
            if open { self.open(&id, window, cx); }
        }
        if let Err(e) = saved {
            self.show_toast_with(crate::design::Toast::new(ToastKind::Error, crate::l10n::tr("导入中断", "Import stopped")).description(crate::l10n::diagnostic(&e.to_string())), cx);
        } else if let Some(msg) = import_problems(failed, cloud) {
            self.show_toast_kind(ToastKind::Error, &msg, cx);
        } else if let Some(e) = top.as_ref().and_then(|id| self.entries.iter().find(|e| &e.id == id)) {
            // 导入 copies: say what went where, and that the original stayed as it was.
            let (name, place) = (crate::l10n::display_title(&e.title), self.place_name(e.meta.parent.as_deref()));
            self.show_toast_with(crate::design::Toast::new(ToastKind::Success, crate::localized_format!("已复制「{}」到「{}」", "Copied “{}” into “{}”", name, place))
                .description(crate::l10n::tr("原文件夹保持原样", "The original folder stays as it was")), cx);
        } else { self.dismiss_progress(crate::l10n::tr("正在导入…", "Importing…"), cx); }
        cx.notify();
    }

    /// 导出 Markdown 设置 as a `Dialog`: its title, the options, the buttons
    /// on the right.
    pub(crate) fn render_export_md(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let all = self.export_md.as_ref()?.all;
        let option = |id: &'static str, on: bool, label: &'static str, value: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .cursor_control()
                .child(radio(on))
                .child(div().ml(px(8.)).child(label))
                .on_click(cx.listener(move |w, _, _, cx| {
                    if let Some(e) = w.export_md.as_mut() {
                        e.all = value;
                        cx.notify();
                    }
                }))
        };
        let ws = cx.entity().downgrade();
        let ws2 = ws.clone();
        let dialog = Dialog::new("export-md")
            .keys(&self.dialog_focus, move |_, cx| { let _ = ws.update(cx, |w, cx| { w.export_md = None; cx.notify(); }); },
                Some(move |window: &mut Window, cx: &mut App| { let _ = ws2.update(cx, |w, cx| w.export_markdown(window, cx)); }))
            .relative()
            .w(px(720.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .title(crate::l10n::text("导出 Markdown 设置"))
            .closable(cx.listener(|w, _, _, cx| {
                w.export_md = None;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_y(px(12.))
                    .child(div().mr(px(40.)).text_color(crate::design::color::muted_foreground()).child(crate::l10n::text("内容范围")))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(px(24.))
                            .gap_y(px(12.))
                            .child(option("export-md-text", !all, crate::l10n::text("仅文本（不含图片和附件）"), false))
                            .child(option("export-md-all", all, crate::l10n::text("所有内容"), true)),
                    ),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(Button::outline("export-md-cancel").label(crate::l10n::text("取消")).min_w(px(80.)).on_click(cx.listener(|w, _, _, cx| {
                        w.export_md = None;
                        cx.notify();
                    })))
                    .child(Button::primary("export-md-ok").label(crate::l10n::text("导出")).min_w(px(80.)).on_click(cx.listener(|w, _, window, cx| w.export_markdown(window, cx)))),
            );
        Some(mask(
            "export-md-mask",
            dialog,
            |w, cx| {
                w.export_md = None;
                cx.notify();
            },
            cx,
        ))
    }
}

#[cfg(feature = "devtools")]
impl Workspace {
    pub(crate) fn check_export_safety(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::model::*;
        let root = crate::store::Store::active_dir();
        assert!(std::env::var_os("FDL_SCRIPT").is_some() && std::env::var_os("QUIET_MD_HOME").is_some());
        fdl_core::vfs::create_dir_all(root.join("assets")).unwrap();
        fdl_core::vfs::write(root.join("assets/report.pdf"), b"attachment-content").unwrap();
        let outside = root.parent().unwrap().join("outside-private.txt");
        fdl_core::vfs::write(&outside, b"PRIVATE-MUST-NOT-EXPORT").unwrap();
        let file = FileBlock { src_kind: "path".into(), src: "assets/report.pdf".into(), name: "Report".into(), view: FileView::Card };
        let mut text = RichText::plain("Attachment: ");
        text.push("\u{fffc}", Marks { inline: Some(crate::docxml::to_inline(InlineKind::File(file))), ..Default::default() });
        let mut doc = Document { title: RichText::plain("Export safety"), blocks: vec![Block::new(BlockKind::Text, text)], ..Default::default() };
        let image = crate::docxml::parse(&format!("<img href=\"{}\"/>", outside.display())).unwrap();
        assert!(image.blocks.iter().any(|b| matches!(b.kind, BlockKind::Image { .. })));
        doc.blocks.extend(image.blocks);
        let html = crate::html::to_html(&doc, &crate::html::Options { sub_pages: &[], style: crate::themes::active() });
        assert!(!html.contains("PRIVATE-MUST-NOT-EXPORT"));
        assert!(!html.contains("UFJJVkFURS1NVVNULU5PVC1FWFBPUlQ="));
        assert!(!html.contains(&*outside.to_string_lossy()));
        let id = self.store.create_from(&doc).unwrap();
        self.entries.set(self.store.list());
        self.open(&id, window, cx);
        self.export_md = Some(ExportMd { id, all: true });
        self.export_markdown(window, cx);
        eprintln!("export-safety: HTML rejected outside file; Markdown export dispatched");
    }
}
