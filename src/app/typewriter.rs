//! The window's side of `typewriter` (its `impl Workspace`): moved here from src/typewriter.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use gpui::*;

impl Workspace {
    /// The "…" menu's switch and ⌘⇧T; the shortcut says what it did, the
    /// menu shows it on its switch.
    pub fn set_typewriter(&mut self, on: bool, toast: bool, cx: &mut Context<Self>) {
        self.set_pref(|p| p.typewriter = on, cx);
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| e.typewriter_changed(cx));
        }
        if toast {
            self.show_toast(if on { crate::l10n::tr("打字机模式已打开", "Typewriter mode on") } else { crate::l10n::tr("打字机模式已关闭", "Typewriter mode off") }, cx);
        }
        cx.notify();
    }

    /// The "…" menu's 段落聚焦 switch and ⌘⇧F; the shortcut says what it did.
    pub fn set_paragraph_focus(&mut self, on: bool, toast: bool, cx: &mut Context<Self>) {
        self.set_pref(|p| p.paragraph_focus = on, cx);
        if toast {
            self.show_toast(if on { crate::l10n::tr("段落聚焦已打开", "Paragraph focus on") } else { crate::l10n::tr("段落聚焦已关闭", "Paragraph focus off") }, cx);
        }
        if let Some(ed) = &self.editor {
            ed.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }
}
