//! The window's side of `editor::vim` (its `impl Workspace`): moved here from src/editor/vim.rs,
//! which keeps the feature's own types and logic.
use crate::l10n::tr;
use gpui::*;

impl crate::app::Workspace {
    /// ⌘⇧J: flips 设置's Vim 编辑模式 (preferences.json) and says what it did.
    pub fn toggle_vim(&mut self, cx: &mut Context<Self>) {
        let on = !crate::prefs::vim();
        self.set_pref(|p| p.vim = on, cx);
        self.show_toast(if on { tr("Vim 编辑模式已打开", "Vim mode on") } else { tr("Vim 编辑模式已关闭", "Vim mode off") }, cx);
    }
}
