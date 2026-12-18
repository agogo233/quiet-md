//! 所有待办: every unchecked 任务 in every note, by document — the last modified first — in a
//! dialog; 未办 / 已办 / 全部 above. A row opens its note at that block (`Workspace::open_at`,
//! which reopens by block position, so Markdown's changing block ids do not matter).

use crate::app::Workspace;
use crate::design::{Dialog, Segment, Segmented, color, scrim};
use crate::l10n::{display_title, tr};
use crate::ui::icon;
use gpui::{prelude::FluentBuilder, *};
use std::collections::HashSet;

/// What the dialog lists, read as it opened.
pub struct TasksPage {
    pub name: String,
    pub docs: Vec<DocTodos>,
    /// 0 未办, 1 已办, 2 全部.
    pub filter: usize,
    pub scroll: ScrollHandle,
}

pub struct DocTodos { pub id: String, pub title: String, pub todos: Vec<Row> }

pub struct Row { pub ordinal: usize, pub done: bool, pub text: String }

fn shown(r: &Row, filter: usize) -> bool { match filter { 0 => !r.done, 1 => r.done, _ => true } }

impl Workspace {
    /// 所有待办 of the folder `scope` (a row id; `None`: everything open).
    pub(crate) fn open_tasks_page(&mut self, scope: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.row_menu = None;
        self.doc_menu = false;
        self.flush(cx);
        // The open note first, with unsaved checks: dedup below keeps the first of each id.
        let live = self.current.clone().zip(self.editor.as_ref().map(|e| e.read(cx).core.doc.clone()));
        let mut found: Vec<(String, Vec<(usize, bool, String)>)> = vec![];
        if let Some((id, d)) = &live {
            let todos = d.todos();
            if !todos.is_empty() { found.push((id.clone(), todos)); }
        }
        self.store.each(|s| found.extend(s.todo_docs()));
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.dedup_by(|a, b| a.0 == b.0);
        let name = match &scope {
            Some(f) => {
                let under: HashSet<String> = match crate::shared_store::top_of_row(f) {
                    Some(k) => self.entries.iter().filter(|e| e.top == k).map(|e| e.id.clone()).collect(),
                    None => crate::tree::Tree::new(&self.entries).subtree(f).into_iter().collect(),
                };
                found.retain(|(id, _)| under.contains(id));
                self.entries.iter().find(|e| &e.id == f).map(|e| display_title(&e.title)).unwrap_or_else(|| self.folder_name(crate::shared_store::top_of_row(f).unwrap_or(f)))
            }
            None => String::new(),
        };
        let mut docs: Vec<DocTodos> = found.into_iter().filter_map(|(id, todos)| {
            let rows: Vec<Row> = todos.into_iter().map(|(ordinal, done, text)| Row { ordinal, done, text: text.replace('\n', " ") }).collect();
            if rows.is_empty() { return None }
            let title = self.entries.iter().find(|e| e.id == id).map(|e| display_title(&e.title)).unwrap_or_else(|| id.clone());
            Some(DocTodos { id, title, todos: rows })
        }).collect();
        let modified = |id: &str| self.entries.iter().find(|e| e.id == id).map(|e| e.meta.modified).unwrap_or(0);
        docs.sort_by(|a, b| modified(&b.id).cmp(&modified(&a.id)));
        self.tasks_page = Some(TasksPage { name, docs, filter: 0, scroll: ScrollHandle::new() });
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn close_tasks_page(&mut self, cx: &mut Context<Self>) { self.tasks_page = None; cx.notify(); }

    /// A row picked: its note opened at that block.
    fn pick_task(&mut self, doc: &str, ordinal: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tasks_page = None;
        self.open_at(doc, ordinal, crate::shell::OpenIn::default(), window, cx);
        if self.current.as_deref() == Some(doc) && let Some(ed) = self.editor.clone() {
            let f = ed.read(cx).focus.clone();
            window.focus(&f, cx);
        }
        cx.notify();
    }

    pub(crate) fn render_tasks_page(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.tasks_page.as_ref()?;
        let vh = f32::from(window.viewport_size().height);
        let count = |f: usize| p.docs.iter().map(|d| d.todos.iter().filter(|r| shown(r, f)).count()).sum::<usize>();
        let labels = [tr("未办", "Open"), tr("已办", "Done"), tr("全部", "All")];
        let mut tabs = Segmented::new().named("tp-filter");
        for (i, l) in labels.iter().enumerate() {
            tabs = tabs.child(Segment::new(("tp-filter", i), format!("{l} {}", count(i))).selected(p.filter == i)
                .on_click(cx.listener(move |w, _, _, cx| { if let Some(p) = &mut w.tasks_page { p.filter = i; p.scroll.set_offset(point(px(0.), px(0.))); } cx.notify() })));
        }
        let title = if p.name.is_empty() { tr("所有待办", "All to-dos").to_string() } else { format!("{} · {}", tr("所有待办", "All to-dos"), p.name) };
        let head = div().flex_none().px(px(24.)).pt(px(20.)).pb(px(12.)).flex().flex_col().gap(px(12.))
            .child(div().pr(px(40.)).text_size(px(16.)).line_height(px(22.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground())
                .overflow_hidden().text_ellipsis().whitespace_nowrap().child(title))
            .child(tabs.w(px(300.)));
        let mut list = div().id("tp-list").flex_1().min_h_0().px(px(12.)).pb(px(12.)).flex().flex_col().overflow_y_scroll().track_scroll(&p.scroll);
        let mut any = false;
        for d in &p.docs {
            let rows: Vec<&Row> = d.todos.iter().filter(|r| shown(r, p.filter)).collect();
            if rows.is_empty() { continue }
            any = true;
            list = list.child(div().flex_none().mt(px(8.)).px(px(12.)).h(px(32.)).flex().items_center().gap(px(8.))
                .child(crate::search::doc_icon())
                .child(div().min_w_0().flex_1().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).overflow_hidden().text_ellipsis().whitespace_nowrap().child(d.title.clone()))
                .child(div().flex_none().text_size(px(12.)).text_color(color::muted_foreground()).child(rows.len().to_string())));
            for r in rows { list = list.child(self.task_row(&d.id, r, cx)); }
        }
        if !any {
            list = list.child(div().flex_none().mt(px(48.)).flex().justify_center().text_size(px(13.)).text_color(color::muted_foreground())
                .child(match p.filter { 0 => tr("没有未办的事项", "No open to-dos"), 1 => tr("没有已办的事项", "No completed to-dos"), _ => tr("还没有待办", "No to-dos yet") }));
        }
        let ws = cx.entity().downgrade();
        let modal = Dialog::new("tasks-page")
            .keys(&self.dialog_focus, move |_, cx| { let _ = ws.update(cx, |w, cx| w.close_tasks_page(cx)); }, None::<fn(&mut Window, &mut App)>)
            .w(px(640.))
            .h(px(640f32.min(vh - 120.).max(240.)))
            .p_0()
            .gap_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .closable(cx.listener(|w, _, _, cx| w.close_tasks_page(cx)))
            .child(head)
            .child(div().flex_1().min_h_0().relative().flex().flex_col().child(list).child(crate::design::scroll::bar("tp-list", &p.scroll, 0.)));
        Some(deferred(scrim().id("tasks-page-mask").on_mouse_down(MouseButton::Left, cx.listener(|w, _, _, cx| w.close_tasks_page(cx))).child(modal)).with_priority(3).into_any_element())
    }

    fn task_row(&self, doc: &str, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let (doc_id, ord) = (doc.to_string(), r.ordinal);
        div().id(SharedString::from(format!("tp-{doc}-{}", r.ordinal))).flex_none().mx(px(4.)).px(px(12.)).py(px(10.)).rounded(px(crate::design::R)).flex().flex_col().gap(px(6.))
            .cursor_pointer().hover(|s| s.bg(color::accent()))
            .on_click(cx.listener(move |w, _, window, cx| w.pick_task(&doc_id, ord, window, cx)))
            .child(div().flex().items_center().gap(px(8.))
                .child(div().flex_none().size(px(16.)).rounded(px(4.)).border(px(1.)).border_color(if r.done { color::primary() } else { color::border() }).flex().items_center().justify_center()
                    .when(r.done, |d| d.child(icon("todo-check", 12., color::primary()))))
                .child(div().min_w_0().flex_1().text_size(px(13.)).line_height(px(20.)).text_color(color::foreground())
                    .when(r.done, |d| d.line_through()).child(r.text.clone())))
            .into_any_element()
    }
}
