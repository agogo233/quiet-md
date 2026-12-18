//! The window's side of `tree` (its `impl Workspace`): moved here from src/tree.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use crate::l10n::display_title;
use crate::editor::view::SubPage;
use crate::input::{TextField, TextFieldEvent};
use crate::store::Entry;
use crate::theme::{self, Theme};
use crate::design::{Button, Dialog, Field, FieldSize, Separator, scrim};
use crate::design::Pointer;
use crate::ui::{ROW_RADIUS, icon, ui_text};
use gpui::{prelude::FluentBuilder, *};
use std::collections::HashSet;
use crate::tree::{MoveDialog, Tree, note_faces, one_top, shown_row};

impl Workspace {
    /// Ancestors of `id`, top level first.
    pub(crate) fn ancestors(&self, id: &str) -> Vec<&Entry> {
        let mut out: Vec<&Entry> = vec![];
        let mut cur = self.entries.iter().find(|e| e.id == id);
        while let Some(p) = cur.and_then(|e| e.meta.parent.as_deref()).and_then(|p| self.entries.iter().find(|e| e.id == p)) {
            if p.id == id || out.iter().any(|e| e.id == p.id) {
                break;
            }
            out.push(p);
            cur = Some(p);
        }
        // A folder's 正文 is the folder's row: the folder is not above it.
        if out.first().is_some_and(|f| f.note.as_deref() == Some(id)) { out.remove(0); }
        out.reverse();
        out
    }

    /// The row document `id` is shown as: its folder when it is the folder's
    /// 正文 (#357), so 删除, 移动 and 重命名 take the whole folder.
    pub(crate) fn row_of(&self, id: &str) -> String {
        self.entries.iter().find(|e| e.note.as_deref() == Some(id)).map_or_else(|| id.to_string(), |f| f.id.clone())
    }

    /// The document row `id` opens: a folder's 正文, or itself.
    pub(crate) fn note_or(&self, id: &str) -> String {
        self.entries.iter().find(|e| e.id == id).and_then(|e| e.note.clone()).unwrap_or_else(|| id.to_string())
    }

    /// Whether 新建子文档 is offered on `id`'s row: a document of the library, or one with children.
    pub(crate) fn takes_children(&self, id: &str) -> bool {
        self.entries.iter().find(|e| e.id == id).is_some_and(|e| match e.meta.folder {
            // a folder with a 正文 page takes pages under it; one a 数据库 lives in (with its 笔记) doesn't
            Some(_) => e.note.as_ref().is_some_and(|n| self.entries.iter().find(|x| &x.id == n).is_none_or(|x| x.meta.kind.is_doc())),
            None => !e.meta.local() && e.meta.kind.is_doc() && !e.meta.markdown && self.store.can_have_children(id),
        })
    }

    /// The folder rows show their 正文's title and icon, also while it is typed.
    pub(crate) fn sync_note_rows(&mut self) {
        let generation = self.entries.generation();
        if generation == self.synced_note_generation { return; }
        self.synced_note_generation = generation;
        // Only when one differs: this runs on every list, a change rebuilds the rows, and the
        // rows the windows share come with them already (`SharedStore::rows`).
        let picks = note_faces(&self.entries);
        if picks.is_empty() { return; }
        let entries = self.entries.edit();
        for (f, title, icon) in picks { let e = &mut entries[f]; e.title = title; e.icon = icon; }
    }

    /// Expand the sidebar down to `id`. Only where the row was just made or changed (renamed,
    /// imported, created) and for 在侧栏中显示: opening a page leaves the folders as they are (#556).
    pub(crate) fn reveal_in_tree(&mut self, id: &str) {
        let ids: Vec<String> = self.ancestors(id).iter().map(|e| e.id.clone()).collect();
        self.expanded.extend(ids);
    }

    /// The row the sidebar marks for the open page (the document, else the folder page): its own,
    /// or, inside folded folders, the outermost folded one holding it (#556).
    pub(crate) fn here_row(&self) -> Option<String> {
        let id = match self.view {
            crate::shell::View::Doc => self.row_of(self.current.as_deref()?),
            crate::shell::View::Folder => self.folder_current.clone()?,
            _ => return None,
        };
        let above: Vec<&str> = self.ancestors(&id).iter().map(|e| e.id.as_str()).collect();
        Some(shown_row(&above, &id, |f| self.expanded.contains(f)).to_string())
    }

    /// `here_row` for this frame's sidebar, worked out again only when what it reads changed.
    pub(crate) fn update_sidebar_here(&mut self) {
        let from = (self.view, self.current.clone(), self.folder_current.clone(), self.entries.generation(), self.expanded.clone());
        if self.here_from.as_ref() == Some(&from) { return; }
        self.sidebar_here = self.here_row();
        self.here_from = Some(from);
    }

    /// 在侧栏中显示: the open page's row, its folders unfolded, the sidebar shown and
    /// scrolled to it (after the next layout, which places the rows that just appeared).
    pub(crate) fn reveal_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = match self.view {
            crate::shell::View::Doc => self.current.as_deref().map(|c| self.row_of(c)),
            crate::shell::View::Folder => self.folder_current.clone(),
            _ => None,
        };
        let Some(id) = id else { return };
        if self.focus_mode.on() { self.leave_focus(window, cx); }
        self.set_sidebar(true, cx);
        self.reveal_in_tree(&id);
        // Two frames: the first lays out the unfolded rows, the second has measured them.
        let this = cx.entity().downgrade();
        window.on_next_frame(move |window, _| window.on_next_frame(move |_, cx| {
            let _ = this.update(cx, |w, cx| {
                if let Some(i) = w.tree_rows().iter().position(|(r, _)| *r == id) { w.tree_reveal(i); cx.notify(); }
            });
        }));
        cx.notify();
    }

    /// Hand the open document its child pages (for 子页面列表 blocks).
    pub(crate) fn sync_sub_pages(&mut self, cx: &mut Context<Self>) {
        let (Some(id), Some(ed)) = (self.current.clone(), self.editor.clone()) else { return };
        let pages = Tree::new(&self.entries)
            .children(self.entries.iter().find(|e| e.id == id).and_then(|e| e.meta.parent.as_deref()))
            .iter()
            .filter(|e| e.id != id)
            .map(|e| SubPage { id: e.id.clone(), title: e.title.clone(), icon: e.icon.clone() })
            .collect();
        ed.update(cx, |e, cx| e.set_sub_pages(pages, cx));
        self.sync_links(cx);
    }

    /// A new page under `parent`, opened: in a folder (the folder's "+" →
    /// 文档), or 新建子文档 under a document or a document with children (#357),
    /// which puts a document without children in a folder of its name first.
    pub fn new_child(&mut self, parent: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.entries.iter().find(|e| e.id == parent) else { return };
        let plain_folder = e.meta.folder.is_some() && e.note.is_none();
        if !plain_folder && !self.takes_children(parent) { return; }
        // 锁定: nothing added to a locked folder, no child under a locked page (it would move into a folder)
        if self.refuse_locked(parent, cx) { return cx.notify() }
        let p = parent.to_string();
        if !self.save_before(cx, move |w, window, cx| w.new_child(&p, window, cx)) {
            return;
        }
        let file_before = self.store.track_file_changes();
        let made = if plain_folder { self.store.create().and_then(|(id, _)| self.store.set_parent(&id, Some(parent)).map(|_| id)) }
            else { self.store.create_child(parent, &crate::model::Document::default()) };
        match made {
            Ok(id) => {
                self.entries.set(self.store.list());
                self.sort();
                if let Some(folder) = self.entries.iter().find(|e| e.id == id).and_then(|e| e.meta.parent.clone()) {
                    self.expanded.insert(folder.clone());
                    self.reveal_in_tree(&folder);
                }
                self.open(&id, window, cx);
                if let Some(ed) = &self.editor { let f = ed.read(cx).focus.clone(); window.focus(&f, cx); }
            }
            Err(e) => self.status = crate::shell::SaveStatus::Failed(crate::localized_format!("新建失败：{}", "Could not create document: {}", crate::l10n::diagnostic(&e.to_string()))),
        }
        self.remember_files(file_before, if plain_folder { crate::l10n::tr("新建文档", "New document") } else { crate::l10n::tr("新建子文档", "New subdocument") });
        cx.notify();
    }

    pub(crate) fn open_move(&mut self, ids: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.row_menu = None;
        let ids: Vec<String> = ids.iter().map(|id| self.row_of(id)).collect();
        // 锁定: stays where it is
        if ids.iter().any(|id| self.refuse_locked(id, cx)) { self.doc_menu = false; return cx.notify() }
        let search = cx.new(|cx| {
            let mut f = TextField::new("搜索目标位置", cx);
            f.placeholder_color = Theme::text_placeholder();
            f
        });
        let subs = vec![cx.subscribe_in(&search, window, |w, _, ev: &TextFieldEvent, window, cx| {
            if let TextFieldEvent::Cancel = ev {
                w.close_move(window, cx);
            }
            cx.notify();
        })];
        window.focus(&search.focus_handle(cx), cx);
        // the top-level folder the pages are from starts open, as its tree was under 我的文档
        let expanded = self.move_source(&ids).map(|k| crate::shared_store::top_row(&k)).into_iter().collect();
        self.move_dlg = Some(MoveDialog { ids, target: None, expanded, search, scroll: ScrollHandle::new(), _subs: subs });
        cx.notify();
    }

    pub(crate) fn close_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.move_dlg = None;
        // The keys back to the window, not the page: ⌘Z right away undoes the move (`capture_file_history`).
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// 移动到: hang each page under `target` (`None`: top level), skipping
    /// moves into its own subtree.
    /// Shown at once and written off the window's thread, as a drop in the
    /// sidebar is (`tree_writes.rs`): moving a folder rewrites the links across
    /// its edge. One that fails goes back where it was, with a toast saying why.
    pub(crate) fn move_docs(&mut self, ids: &[String], target: Option<String>, cx: &mut Context<Self>) {
        use crate::tree_writes::{PendingMove, TreeWrite};
        let ids: Vec<String> = ids.iter().map(|id| self.row_of(id)).collect();
        if ids.iter().any(|id| self.refuse_locked(id, cx)) || self.refuse_locked_folder(target.as_deref(), cx) { return cx.notify() }
        let tree = Tree::new(&self.entries);
        // 上层优先: what a moved folder holds goes with it, not out of it.
        let picked = tree.outermost(&ids);
        let ids: Vec<String> = picked.iter().filter(|id| !target.as_ref().is_some_and(|t| tree.subtree(id).contains(t))).cloned().collect();
        if ids.is_empty() {
            // The dialog hides the picked folders; this is its safety net.
            if !picked.is_empty() { self.show_toast_kind(crate::ui::ToastKind::Error, crate::l10n::tr("请选所选文件夹以外的位置", "Pick a place outside the selected folders"), cx); }
            return;
        }
        let file_before = self.entries.to_vec();
        let mut moves: Vec<PendingMove> = ids.iter().map(|id| PendingMove { id: id.clone(), parent: target.clone(), before: None, history: 0, joined: ids.len() > 1 }).collect();
        for m in &moves { self.apply_tree_move(m); }
        // One step of the file history for all of them.
        let history = self.remember_tree_move(file_before, crate::l10n::tr("移动", "Move"));
        for mut m in moves.drain(..) { m.history = history; self.queue_tree_write(TreeWrite::Move(m), cx); }
        if let Some(t) = &target {
            self.expanded.insert(t.clone());
            self.reveal_in_tree(&t.clone());
        }
        self.sync_sub_pages(cx);
        self.sort();
        self.show_toast(crate::l10n::text("移动成功"), cx);
        cx.notify();
    }

    /// 手动排序 for several rows at once (a drag of the checked rows, 移到最前 / 移到最后): `ids` under
    /// `parent`, before `before` (`None`: last), in the list's order, as one step of the history.
    /// A folder goes with what it holds and never into itself; top-level folders stay put.
    pub(crate) fn place_docs(&mut self, ids: &[String], parent: Option<String>, before: Option<String>, label: &'static str, cx: &mut Context<Self>) {
        use crate::tree_writes::{PendingMove, TreeWrite};
        let tree = Tree::new(&self.entries);
        let order: Vec<String> = tree.rows(|_| true).into_iter().map(|(e, _)| e.id.clone()).collect();
        let mut ids: Vec<String> = tree.outermost(ids).into_iter()
            .filter(|id| crate::shared_store::top_of_row(id).is_none() && !parent.as_ref().is_some_and(|p| tree.subtree(id).contains(p))).collect();
        ids.sort_by_key(|id| order.iter().position(|x| x == id).unwrap_or(usize::MAX));
        let before = before.filter(|b| !ids.contains(b));
        if ids.is_empty() { return }
        // 锁定: nothing moves out of or into a locked folder, nor is a locked page moved
        if ids.iter().any(|id| self.refuse_locked(id, cx)) || self.refuse_locked_folder(parent.as_deref(), cx) { return cx.notify() }
        let file_before = self.entries.to_vec();
        let mut moves: Vec<PendingMove> = ids.iter().map(|id| PendingMove { id: id.clone(), parent: parent.clone(), before: before.clone(), history: 0, joined: ids.len() > 1 }).collect();
        // each against the rows as the one before left them
        for m in &moves { self.apply_tree_move(m); self.sort(); }
        let history = self.remember_tree_move(file_before, label);
        for mut m in moves.drain(..) { m.history = history; self.queue_tree_write(TreeWrite::Move(m), cx); }
        if let Some(p) = &parent { self.expanded.insert(p.clone()); }
        self.sync_sub_pages(cx);
        cx.notify();
    }

    /// 移到最前 / 移到最后 on the checked rows: each to the top or the bottom among its siblings, keeping
    /// their order. Under an automatic order nothing moves and a toast says why, as a drag's does.
    pub(crate) fn batch_to_end(&mut self, last: bool, cx: &mut Context<Self>) {
        if self.folder_page.order().field != crate::folder_page::PageSort::Manual {
            self.show_toast_with(crate::design::Toast::new(crate::ui::ToastKind::Info, crate::l10n::tr("当前按自动顺序排列", "Pages are sorted automatically"))
                .description(crate::l10n::tr("在文件夹页的「显示」里选「手动排序」后可以拖动", "Choose Manual order in a folder's View menu to drag them")), cx);
            return;
        }
        let Some(sel) = self.batch.clone() else { return };
        let tree = Tree::new(&self.entries);
        let ids = tree.outermost(&sel);
        let rows: Vec<(String, Option<String>)> = tree.rows(|_| true).into_iter().map(|(e, _)| (e.id.clone(), e.meta.parent.clone())).collect();
        let mut parents: Vec<Option<String>> = vec![];
        for (id, p) in &rows { if ids.contains(id) && !parents.contains(p) { parents.push(p.clone()); } }
        let label = if last { crate::l10n::tr("移到最后", "Move to Bottom") } else { crate::l10n::tr("移到最前", "Move to Top") };
        for parent in parents {
            let group: Vec<String> = rows.iter().filter(|(id, p)| *p == parent && ids.contains(id)).map(|(id, _)| id.clone()).collect();
            let before = if last { None } else { rows.iter().find(|(id, p)| *p == parent && !ids.contains(id)).map(|(id, _)| id.clone()) };
            if !last && before.is_none() { continue }
            self.place_docs(&group, parent, before, label, cx);
        }
        self.row_menu = None;
        cx.notify();
    }

    /// The top-level folder the pages `ids` are all in; `None` when they are in several.
    pub(crate) fn move_source(&self, ids: &[String]) -> Option<String> { one_top(ids.iter().map(|id| self.store.top_of(id))) }

    /// The 移动到 dialog: where the pages are from on the left, the top-level folders' trees
    /// on the right (no 我的文档 above them: each top-level folder is a place of its own).
    /// Quiet selection fills, a 30pt search field, the modal buttons.
    pub(crate) fn render_move_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dlg = self.move_dlg.as_ref()?;
        let tree = Tree::new(&self.entries);
        let from = self.move_source(&dlg.ids).map(|k| self.folder_name(&k));
        let hidden: HashSet<String> = dlg.ids.iter().flat_map(|id| tree.subtree(id)).collect();
        let q = dlg.search.read(cx).query().trim().to_lowercase();
        let border = crate::design::color::border();

        let search = Field::new("move-search")
            .sized(FieldSize::Sm)
            .mt(px(12.))
            .mx(px(8.))
            .mb(px(10.))
            .child(crate::design::icon("search", 16., crate::design::color::muted_foreground()))
            .child(div().flex_1().min_w_0().flex().child(dlg.search.clone()));
        // The location column reads like a sidebar: a grey surface and
        // a quiet pill for the selected location.
        let left = div()
            .w(px(240.))
            .flex_none()
            .flex()
            .flex_col()
            .bg(Theme::bg_overlay())
            .rounded_l(px(9.))
            .child(search)
            .children(from.clone().map(|name|
                div()
                    .mx(px(8.))
                    .h(px(30.))
                    .pl(px(10.))
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(9.))
                    .bg(Theme::fill_hover_strong())
                    .child(icon("folder", 15., Theme::icon()))
                    .child(div().ml(px(8.)).text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 7.)).child(ui_text(name)))));

        let row = |key: String, selected: bool| {
            div()
                .id(SharedString::from(key))
                .h(px(30.))
                .mb(px(2.))
                .pr(px(5.))
                .flex()
                .items_center()
                .rounded(px(ROW_RADIUS))
                .cursor_default()
                .when(selected, |d| d.bg(Theme::fill_hover_strong()))
                .when(!selected, |d| d.hover(|s| s.bg(Theme::fill_hover())))
        };
        let title = |t: String| div().ml(px(9.)).flex_1().min_w_0().text_size(px(theme::ui_font())).line_height(px(theme::ui_font() + 7.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(ui_text(t));
        let page_icon = |e: &Entry| match &e.icon {
            _ if e.meta.folder.is_some() && e.note.is_none() => icon("folder", 16., Theme::icon()).into_any_element(),
            Some(em) => div().size(px(16.)).flex_none().flex().items_center().justify_center().text_size(px(14.)).child(em.clone()).into_any_element(),
            None => icon(crate::search::file_glyph(&e.meta), 16., Theme::icon()).into_any_element(),
        };
        // rows 8 from the side: while the tree scrolls it makes room for the shared scrollbar's lane
        let mut list = crate::design::scroll::make_room(div().id("move-tree").flex_1().min_w_0().px(px(8.)).py(px(12.)).overflow_y_scroll().track_scroll(&dlg.scroll), "move-tree", 8.);
        if q.is_empty() {
            // The top-level folders' rows (`top_row`) are the tree's first level.
            for (e, depth) in tree.rows(|id| dlg.expanded.contains(id)) {
                if hidden.contains(&e.id) || e.meta.folder.is_none() {
                    continue;
                }
                let kids = tree.children(Some(&e.id)).iter().any(|c| !hidden.contains(&c.id));
                let open = dlg.expanded.contains(&e.id);
                let (pick, toggle) = (e.id.clone(), e.id.clone());
                list = list.child(
                    row(format!("move-{}", e.id), dlg.target.as_ref().is_some_and(|t| t.as_deref() == Some(e.id.as_str())))
                        .pl(px(16. + 20. * depth as f32))
                        .child(
                            div()
                                .id(SharedString::from(format!("move-arrow-{}", e.id)))
                                .size(px(20.))
                                .p(px(5.))
                                .mr(px(8.))
                                .flex_none()
                                .rounded(px(5.))
                                .when(kids, |d| {
                                    d.cursor_control().hover(|s| s.bg(Theme::fill_hover_strong()))
                                        .child(icon("tree-triangle", 10., Theme::icon_muted()).when(open, |s| s.with_transformation(Transformation::rotate(radians(std::f32::consts::FRAC_PI_2)))))
                                        .on_click(cx.listener(move |w, _, _, cx| {
                                            cx.stop_propagation();
                                            if let Some(d) = w.move_dlg.as_mut()
                                                && !d.expanded.remove(&toggle) {
                                                    d.expanded.insert(toggle.clone());
                                                }
                                            cx.notify();
                                        }))
                                }),
                        )
                        .child(page_icon(e))
                        .child(title(display_title(&e.title)))
                        .relative().children(crate::devtools::anchor_probe(format!("move:{}", display_title(&e.title))))
                        .on_click(cx.listener(move |w, _, _, cx| {
                            if let Some(d) = w.move_dlg.as_mut() {
                                d.target = Some(Some(pick.clone()));
                            }
                            cx.notify();
                        })),
                );
            }
        } else {
            let hits: Vec<&Entry> = self.entries.iter().filter(|e| e.meta.folder.is_some() && !hidden.contains(&e.id) && { let t = display_title(&e.title); t.to_lowercase().contains(&q) || fdl_core::spell::matches(&t, &q) }).collect();
            if hits.is_empty() {
                list = list.child(div().pt(px(80.)).flex().justify_center().text_size(px(theme::ui_font())).text_color(Theme::text_caption()).child(crate::l10n::text("无搜索结果")));
            }
            for e in hits {
                let pick = e.id.clone();
                list = list.child(
                    row(format!("move-hit-{}", e.id), dlg.target.as_ref().is_some_and(|t| t.as_deref() == Some(e.id.as_str())))
                        .pl(px(16.))
                        .child(page_icon(e))
                        .child(title(display_title(&e.title)))
                        .relative().children(crate::devtools::anchor_probe(format!("move:{}", display_title(&e.title))))
                        .on_click(cx.listener(move |w, _, _, cx| {
                            if let Some(d) = w.move_dlg.as_mut() {
                                d.target = Some(Some(pick.clone()));
                            }
                            cx.notify();
                        })),
                );
            }
        }

        let ready = dlg.target.is_some();
        // 确定 waits for a target.
        let ok = Button::primary("move-ok").label(crate::l10n::text("确定")).disabled(!ready).relative().children(crate::devtools::anchor_probe("move-ok"));
        let dialog = Dialog::new("move-dialog")
            .relative()
            .w(px(828.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .title(match &from { Some(name) => crate::localized_format!("从「{}」移动到", "Move from {} to", name), None => crate::l10n::text("移动到…").to_string() })
            .closable(cx.listener(|w, _, window, cx| w.close_move(window, cx)))
            .child(
                div()
                    .h(px(512.))
                    .flex()
                    .border_1()
                    .border_color(border)
                    .rounded(px(crate::design::geo().button_r))
                    .overflow_hidden()
                    .child(left)
                    .child(Separator::new().vertical())
                    .child(list.child(crate::design::scroll::bar("move-tree", &dlg.scroll, crate::design::geo().button_r))),
            )
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(Button::outline("move-cancel").label(crate::l10n::text("取消")).on_click(cx.listener(|w, _, window, cx| w.close_move(window, cx))))
                    .child(ok.on_click(cx.listener(|w, _, window, cx| {
                        let Some(d) = w.move_dlg.as_ref() else { return };
                        let Some(target) = d.target.clone() else { return };
                        let ids = d.ids.clone();
                        w.batch = None;
                        w.move_docs(&ids, target, cx);
                        w.close_move(window, cx);
                    }))),
            );
        Some(
            deferred(
                scrim()
                    .id("move-mask")
                    .on_mouse_down(MouseButton::Left, cx.listener(|w, _, window, cx| w.close_move(window, cx)))
                    .child(dialog),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}
