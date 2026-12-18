//! The window's side of `docinfo` (its `impl Workspace`): moved here from src/docinfo.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use crate::ui::{format_date, format_relative};
use gpui::{prelude::FluentBuilder, *};
use crate::docinfo::{DocInfo, format_size};
use crate::docinfo::{char_count, doc_text, word_count};

impl Workspace {
    pub fn open_doc_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush(cx);
        let (Some(id), Some(ed)) = (self.current.clone(), self.editor.clone()) else { return };
        let Some(meta) = self.entries.iter().find(|e| e.id == id).map(|e| e.meta.clone()) else { return };
        let doc = &ed.read(cx).core.doc;
        let text = doc_text(doc);
        self.doc_info = Some(DocInfo {
            // as the row under the title says it (front matter first)
            created: fdl_core::doc_stats::created(meta.created, doc.props.as_deref()),
            modified: meta.modified,
            words: word_count(&text),
            chars: char_count(&text),
            size: self.store.size_of(&id, doc),
            path: self.store.file_path(&id).or_else(|| self.store.local_path(&id)),
            local: meta.local(),
            place: self.entries.iter().find(|e| e.id == id).map(|e| self.folder_name(&e.top)).unwrap_or_default(),
        });
        self.doc_menu = false;
        self.doc_sub = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// A `Dialog` laid out edge to edge: the title with a close button, the
    /// one selected nav item and soft tiles.
    /// A phone's (#637: it ran off the screen): the window's width less 16 a side, no nav column,
    /// tiles a row each, as tall as it needs up to the window and scrolling past that.
    pub(crate) fn render_doc_info(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let info = self.doc_info.clone()?;
        let vp = window.viewport_size();
        let narrow = crate::theme::compact(f32::from(vp.width));
        let insets = window.insets();
        let room_h = f32::from(vp.height - insets.safe_area.top - insets.safe_area.bottom) - 32.;
        let section = |title: &'static str| {
            div().text_size(px(13.)).line_height(px(20.)).font_weight(FontWeight::MEDIUM).text_color(crate::design::color::foreground()).child(title)
        };
        let tile = |label: &'static str, value: String, big: bool| {
            div()
                .map(|d| if narrow { d.w_full() } else { d.w(px(278.)) })
                .h(px(if big { 44. } else { 40. }))
                .pl(px(16.))
                .flex()
                .items_center()
                .gap(px(16.))
                .rounded(px(crate::design::R))
                .bg(crate::design::color::muted())
                .child(div().text_size(px(13.)).line_height(px(20.)).text_color(crate::design::color::muted_foreground()).child(label))
                .child(
                    div()
                        .text_size(px(if big { 19. } else { 13. }))
                        .line_height(px(if big { 26. } else { 20. }))
                        .when(big, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .text_color(crate::design::color::foreground())
                        .child(value),
                )
        };
        let grid = |tiles: Vec<Div>| div().mt(px(12.)).flex().flex_wrap().gap_x(px(12.)).gap_y(px(8.)).children(tiles);
        let close = cx.listener(|w, _, _, cx| {
            w.doc_info = None;
            cx.notify();
        });
        let ws = cx.entity().downgrade();
        let modal = crate::design::Dialog::new("doc-info")
            .keys(&self.dialog_focus, move |_, cx| { let _ = ws.update(cx, |w, cx| { w.doc_info = None; cx.notify(); }); }, None::<fn(&mut Window, &mut App)>)
            .map(|d| if narrow { d.w(vp.width - px(32.)).max_h(px(room_h)) } else { d.w(px(840.)).h(px(562.)) })
            .p_0()
            .gap_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .closable(close)
            .child(
                div()
                    .flex_none()
                    .h(px(72.))
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(crate::design::color::border())
                    .child(div().text_size(px(16.)).line_height(px(20.)).child(crate::l10n::tr("文档信息", "Document information"))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(!narrow, |d| d.child(
                        div().flex_none().w(px(224.)).h_full().pt(px(12.)).px(px(12.)).border_r_1().border_color(crate::design::color::border()).child(
                            // The one nav item, selected.
                            crate::design::Button::ghost("doc-info-nav").sized(crate::design::ButtonSize::Sm).w_full().justify_start().icon("list").label(crate::l10n::text("信息与数据")).selected(true),
                        ),
                    ))
                    .child(
                        div()
                            .id("doc-info-body")
                            .flex_1()
                            .min_w_0()
                            .when(narrow, |d| d.overflow_y_scroll())
                            .p(px(if narrow { 16. } else { 24. }))
                            .flex()
                            .flex_col()
                            .child(section(crate::l10n::text("概览")))
                            .child(grid(vec![
                                tile(crate::l10n::text("创建时间"), format_date(info.created), false),
                                tile(crate::l10n::text("最近修改"), format_relative(info.modified), false),
                            ]))
                            .child(div().mt(px(24.)).child(section(crate::l10n::text("文档统计"))))
                            .child(grid(vec![
                                tile(crate::l10n::text("总字数"), info.words.to_string(), true),
                                tile(crate::l10n::text("总字符数"), info.chars.to_string(), true),
                                tile(crate::l10n::text("大小"), format_size(info.size), true),
                            ]))
                            // 存储位置: the file itself, edited where it is — what 打开 means, and what 导入 copied into.
                            .child(div().mt(px(24.)).child(section(crate::l10n::tr("存储位置", "Location"))))
                            .when_some(info.path.clone(), |d, path| d.child(div().mt(px(12.)).map(|d| if narrow { d.w_full() } else { d.w(px(568.)) }).px(px(16.)).py(px(10.)).rounded(px(crate::design::R)).bg(crate::design::color::muted())
                                .flex().items_center().gap(px(12.))
                                .child(div().flex_1().min_w_0().flex().flex_col()
                                    .child(div().text_size(px(13.)).line_height(px(20.)).text_color(crate::design::color::foreground()).overflow_hidden().whitespace_nowrap().text_ellipsis().child(crate::ui::tilde(&path)))
                                    .child(div().text_size(px(12.)).line_height(px(18.)).text_color(crate::design::color::muted_foreground())
                                        .child(if info.local { crate::l10n::tr("单独打开的文件：在原位置编辑，改动直接写回这个文件", "Opened on its own: edited where it is, changes go straight back to this file").to_string() }
                                            else { crate::localized_format!("在「{}」文件夹里：改动直接写入这个文件", "In the “{}” folder: changes go straight into this file", info.place) })))
                                .when(crate::local_folders::can_reveal(), |d| d.child(crate::design::Button::outline("doc-info-reveal").sized(crate::design::ButtonSize::Sm).label(crate::local_folders::show_in_files())
                                    .on_click(move |_, _, cx| cx.reveal_path(&path)))))),
                    ),
            );
        Some(
            deferred(
                crate::design::scrim()
                    .id("doc-info-mask")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|w, _, _, cx| {
                            w.doc_info = None;
                            cx.notify();
                        }),
                    )
                    .child(modal),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}
