//! 复制路径 / 复制相对路径 (#549), as VS Code's Copy Path / Copy Relative Path:
//! the file or folder on disk, for an AI tool (or the `quiet` CLI, which takes
//! both) to open directly. A document is its own file (`.xml`, `.md`, `.excalidraw`,
//! `.sqlite`…); a folder with a 正文 (#357) is shown as that document, so it is
//! the 正文's file too; any other folder is the folder; a top-level folder's row
//! is the top-level folder. Relative: from the top-level folder holding it.
use gpui::*;
use std::path::Path;

actions!(workspace, [CopyPath, CopyRelativePath]);

/// ⌥⇧⌘C / ⌥⇧⌘R (bound in `app`): ⌥⌘C is 代码块 in documents and 复制样式 on boards.
/// On PCs Shift+Alt+C / Shift+Alt+R, as VS Code's Windows Copy Path (`shortcuts::pc_binding`;
/// never Ctrl+Alt, which Windows reads as AltGr).
pub const KEYS: [&str; 2] = ["cmd-alt-shift-c", "cmd-alt-shift-r"];

/// `p` as the system writes it: backslashes on Windows.
pub fn shown(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) { s.replace('/', "\\") } else { s.into_owned() }
}
