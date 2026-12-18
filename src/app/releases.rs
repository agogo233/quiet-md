//! The window's side of `releases` (its `impl Workspace`): moved here from src/releases.rs,
//! which keeps the feature's own types and logic.
use crate::releases::{PLACED, SHOWN, TOGGLED};
use gpui::prelude::FluentBuilder;
use gpui::*;
use crate::app::Workspace;
use crate::design::{color, Badge, Button, ButtonSize, Card, Pointer, Separator};
use crate::l10n::tr;
use crate::theme;
use crate::releases::{OVERDRAW, VERSION, all, next_shown, page_slice, place, rich};

impl Workspace {
    /// 设置 › 更新日志: the notes of every version, newest first.
    pub(crate) fn changelog_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let releases = all();
        let size = theme::ui_font();
        let mut card = Card::new("changelog").w_full().overflow_hidden();
        let total = releases.len();
        let (n, has_more) = page_slice(total, SHOWN.with(|s| s.get()));
        // Only the releases in and near the view are built; the rest stand as their last measured
        // height (the page redraws every frame it scrolls, and laying out every version's notes made
        // it stutter). One not measured yet, or whose shape changed, is built and measured.
        let lang = crate::l10n::lang();
        let scroll = &self.settings_scroll;
        let (from, to) = { let top = -f32::from(scroll.offset().y); (top - OVERDRAW, top + f32::from(scroll.bounds().size.height) + OVERDRAW) };
        for (i, r) in releases[..n].iter().enumerate() {
            let v = r.version.to_string();
            let open = (i == 0) != TOGGLED.with(|t| t.borrow().contains(&v));
            let away = PLACED.with(|p| p.borrow().get(r.version).copied()).filter(|p| p.shape.open == open && p.shape.lang == lang && p.shape.size == size && (p.top + p.height < from || p.top > to));
            if let Some(p) = away {
                card = card.child(div().w_full().h(px(p.height)).relative().child(place(r.version, open, lang, size, true, scroll)));
                if i + 1 < n { card = card.child(Separator::new()); }
                continue;
            }
            let toggle = { let v = v.clone(); cx.listener(move |_, _: &ClickEvent, _, cx| { TOGGLED.with(|t| { let mut t = t.borrow_mut(); if !t.remove(&v) { t.insert(v.clone()); } }); cx.notify() }) };
            let head = div().id(SharedString::from(format!("release-{v}"))).w_full().flex().items_center().gap(px(8.)).cursor_control().on_click(toggle)
                .child(crate::ui::icon(if open { "chevron-down" } else { "chevron-right" }, 14., color::muted_foreground()))
                .child(div().text_size(px(size + 1.)).line_height(px(size + 7.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(v.clone()))
                .when(!r.date.is_empty(), |d| d.child(div().text_size(px(size)).text_color(color::muted_foreground()).child(r.date)))
                .when(r.version == VERSION, |d| d.child(Badge::outline(tr("当前版本", "Current")).text_color(color::muted_foreground())));
            let body = open.then(|| {
                div().pl(px(22.)).pt(px(8.)).flex().flex_col().gap(px(6.)).text_size(px(size)).line_height(px(size + 8.)).text_color(color::foreground())
                    .children(r.intro.iter().map(|p| div().text_color(color::muted_foreground()).child(rich(p))))
                    .children(r.items.iter().map(|it| div().flex().flex_col().gap(px(4.))
                        .child(div().flex().gap(px(8.)).child(div().flex_none().text_color(color::muted_foreground()).child("•")).child(div().flex_1().min_w_0().child(rich(it.text))))
                        .children(it.sub.iter().map(|s| div().pl(px(16.)).flex().gap(px(8.)).child(div().flex_none().text_color(color::muted_foreground()).child("–")).child(div().flex_1().min_w_0().text_color(color::muted_foreground()).child(rich(s)))))))
                    .children(r.outro.iter().map(|p| div().text_color(color::muted_foreground()).child(rich(p))))
            });
            card = card.child(div().w_full().px(px(16.)).py(px(12.)).flex().flex_col().relative().child(head).children(body).child(place(r.version, open, lang, size, false, scroll)));
            if i + 1 < n { card = card.child(Separator::new()); }
        }
        let g = crate::design::geo();
        div().w_full().flex().flex_col().gap(px(g.section_gap))
            .child(div().w_full().flex().flex_col().gap(px(g.label_gap))
                .child(crate::settings::caption(tr("所有版本", "All versions")))
                .child(card)
                .when(has_more, |d| d.child(div().w_full().pt(px(4.)).flex().justify_center()
                    .child(Button::outline("changelog-older").sized(ButtonSize::Sm).label(tr("更早的版本", "Older versions"))
                        .relative().children(crate::devtools::anchor_probe("changelog-older"))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            SHOWN.with(|s| s.set(next_shown(s.get(), total)));
                            cx.notify();
                        }))))))
            .into_any_element()
    }
}
