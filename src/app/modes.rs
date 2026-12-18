//! The window's side of `modes` (its `impl Workspace`): moved here from src/modes.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use crate::design::{MenuItem, Popover};
use crate::ui::ToastKind;
use gpui::prelude::FluentBuilder;
use gpui::*;
use crate::modes::{DRAWER_W, MARKDOWN, STANDARD, caps, row, rows, section, seq, vim_rows};

impl Workspace {
    /// The open document is in 阅读模式.
    pub fn reading(&self) -> bool {
        self.current.as_ref().and_then(|id| self.entries.iter().find(|e| &e.id == id)).is_some_and(|e| e.meta.reading || e.meta.html())
    }

    pub fn set_mode(&mut self, reading: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.mode_menu = false;
        cx.notify();
        let Some(id) = self.current.clone() else { return };
        // An HTML page is only read (#438).
        if !reading && self.entries.iter().any(|e| e.id == id && e.meta.html()) { self.show_toast_kind(ToastKind::Info, crate::l10n::tr("HTML 文件只能阅读", "HTML files are read-only"), cx); return }
        // 锁定: read-only until unlocked (lock_ui.rs)
        if !reading && self.refuse_locked(&id, cx) { return }
        if self.reading() == reading {
            return;
        }
        // The snapshot reading mode keeps must be what is on disk.
        if !self.save_before(cx, move |w, window, cx| w.set_mode(reading, window, cx)) {
            return;
        }
        if let Some(e) = self.entries.edit().iter_mut().find(|e| e.id == id) {
            e.meta.reading = reading;
        }
        let _ = self.store.update_meta(&id, |m| m.reading = reading);
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| { let locked = e.locked; e.set_read_only(reading || locked, cx) });
            { let f = ed.read(cx).focus.clone(); window.focus(&f, cx); }
        }
        self.show_toast_kind(ToastKind::Info, if reading { crate::l10n::text("已切换为阅读模式") } else { crate::l10n::text("已切换为编辑模式") }, cx);
    }

    pub fn set_info_row(&mut self, info: crate::store::InfoRow) {
        let Some(id) = self.current.clone() else { return };
        if let Some(e) = self.entries.edit().iter_mut().find(|e| e.id == id) {
            e.meta.info = info;
        }
        let _ = self.store.update_meta(&id, |m| m.info = info);
    }

    /// The mode menu: a native menu with two-line rows (name over a
    /// description); hovering paints the accent, the current mode carries a check.
    pub(crate) fn render_mode_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.mode_menu || self.current.is_none() {
            return None;
        }
        let at = self.mode_btn_bounds.get()?;
        let reading = self.reading();
        let item = |id: &'static str, ic: &'static str, title: &'static str, desc: &'static str, selected: bool, to_reading: bool| {
            MenuItem::new(id).icon(ic).label(crate::l10n::label(title)).description(crate::l10n::label(desc)).checked(selected)
                .on_click(cx.listener(move |w, _, window, cx| w.set_mode(to_reading, window, cx)))
        };
        let btn = self.mode_btn_bounds.clone();
        let menu = Popover::new("doc-mode-menu")
            .menu()
            .w(px(crate::design::menu_w::MD))
            .on_mouse_down_out(cx.listener(move |w, ev: &MouseDownEvent, _, cx| {
                // The button toggles the menu itself.
                if btn.get().is_none_or(|b| !b.contains(&ev.position)) {
                    w.mode_menu = false;
                    cx.notify();
                }
            }))
            .keyboard(crate::app::docmenu::on_ws(cx, |w, cx| { w.mode_menu = false; cx.notify(); }))
            .child(item("mode-edit", "pen-line", crate::l10n::text("编辑"), crate::l10n::text("可编辑文档"), !reading, false))
            .child(item("mode-read", "eye-open", crate::l10n::text("阅读"), crate::l10n::text("仅查看或评论文档"), reading, true));
        let (pos, corner) = crate::design::hang(at, crate::design::Align::Start, None);
        Some(deferred(anchored().anchor(corner).position(pos).snap_to_window_with_margin(crate::design::menu::margin()).child(menu.fit(crate::design::room(pos, corner)))).with_priority(2).into_any_element())
    }

    /// The 快捷键 drawer to the right of the page, below the top bar: shadcn's `Sheet` (side
    /// right) — `background`, a `border` on its open side, the title in `font-semibold` beside a
    /// ghost ✕, then the keys in labelled groups split by a `Separator`.
    pub(crate) fn render_shortcuts(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.shortcuts {
            return None;
        }
        let g = crate::design::geo();
        Some(
            div()
                .id("shortcuts")
                .flex_none()
                .w(px(DRAWER_W))
                .h_full()
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(crate::design::color::border())
                .bg(crate::design::color::background())
                .child(
                    div()
                        .flex_none()
                        .h(px(52.))
                        .pl(px(16.))
                        .pr(px(10.))
                        .flex()
                        .items_center()
                        .child(div().flex_1().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::foreground()).child(crate::l10n::tr("快捷键", "Keyboard shortcuts")))
                        .child(crate::design::Button::ghost("shortcuts-close").sized(crate::design::ButtonSize::Sm).icon("x").on_click(cx.listener(|w, _, _, cx| {
                            w.shortcuts = false;
                            cx.notify();
                        }))),
                )
                .child(
                    div()
                        .id("shortcuts-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&crate::design::scroll::handle("shortcuts-body"))
                        .pt(px(4.))
                        .px(px(16.))
                        .pb(px(24.))
                        .child(section(crate::l10n::text("键盘快捷键")))
                        .children(crate::shortcuts::rows(cx).into_iter().map(|(_, title, key)| row(title, None, caps(&key))))
                        .children(rows(STANDARD))
                        // a link, a row, a card or a result: where it opens (tabs.rs `OpenIn`)
                        .child(row(crate::l10n::tr("在后台标签页中打开", "Open in background tab"), None, seq(crate::shortcuts::keys(crate::l10n::tr("⌘ + 点击 / 中键点击", "⌘ + Click / Middle-click")))))
                        .child(row(crate::l10n::tr("在新标签页中打开搜索结果", "Open search result in new tab"), None, seq(crate::shortcuts::keys("⌘ + Enter"))))
                        .child(crate::design::Separator::new().my(px(16.)))
                        .child(section("Markdown"))
                        .child(
                            div()
                                .pb(px(8.))
                                .text_size(px(g.text_xs))
                                .line_height(px(crate::design::text::XS_LINE + 2.))
                                .text_color(crate::design::color::muted_foreground())
                                .child(crate::l10n::text("Markdown 是一种快速输入带格式文本的方式，让你书写文档时行云流水，一气呵成，例如输入#空格，即可输入一级标题。")),
                        )
                        .children(rows(MARKDOWN))
                        .when(crate::prefs::vim(), |d| d.child(crate::design::Separator::new().my(px(16.))).child(section(crate::l10n::tr("Vim 编辑模式", "Vim mode"))).children(vim_rows()))
                        // the shared scrollbar, down to the window's corner (the rows keep 16 from the side: room enough)
                        .child(crate::design::scroll::bar_corners("shortcuts-body", &crate::design::scroll::handle("shortcuts-body"), 0., crate::design::scroll::WINDOW_R)),
                )
                .into_any_element(),
        )
    }

}
