//! 打字机模式: the caret's line stays in the middle of the page while one
//! writes, as in iA Writer, Typora and Scrivener (docs/design/typewriter.md).
//! A switch in the "…" menu and ⌘⇧T (Ctrl+Shift+T), remembered for every
//! document. The scrolling itself is the editor's caret reveal
//! (`Editor::apply_reveal`); this holds the switch.
//!
//! 段落聚焦 is its own switch beside it (⌘⇧F, Ctrl+Shift+F), off by default: the paragraph being
//! written (every one a selection spans) stays clear and the others fade
//! (`Editor::item_opacity`), as iA Writer's and Typora's focus do.
use gpui::*;

actions!(workspace, [ToggleTypewriter, ToggleParagraphFocus]);

/// The "…" menu row's glyph: a line held between two arrows.
pub const ICON: &str = "valign-middle";

/// ⌃⌘T, Bear's and Scrivener's (⇧⌘T is 重新打开关闭的标签页, as in browsers); Alt+Shift+T elsewhere,
/// where Ctrl+T is 新建标签页 and Ctrl+Alt reads as AltGr (#290).
const KEYS: &str = if cfg!(target_os = "macos") { "ctrl-cmd-t" } else { "alt-shift-t" };
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(KEYS, ToggleTypewriter, None), KeyBinding::new("cmd-shift-f", ToggleParagraphFocus, None)]);
}
