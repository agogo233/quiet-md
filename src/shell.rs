//! The window's shared words: what the main pane shows, the save state, a row's menu, a drop to
//! import, and the commands (GPUI actions) a feature sends the window instead of calling it. At the
//! bottom of the app, beside `l10n` and `prefs`: the features use these, `app` acts on them.
use gpui::{actions, Anchor, Pixels, Point};

actions!(workspace, [NewDoc, OpenFile, OpenFolder, ImportDoc, ImportFolder, ImportFromApps, ToggleSidebar, RevealInSidebar, FocusSearch, FindInDoc, ReplaceInDoc, OpenSettings, OpenAbout, CloseWindow, Quit,
    HideApp, HideOthers, ShowAll, Minimize, Zoom, ToggleFullScreen, ToggleDarkMode]);
// A confirmation dialog's keys, in its own key context: ↩ is the action button, Esc 取消.
actions!(confirm, [ConfirmOk, ConfirmCancel]);

#[derive(Clone, Debug, PartialEq)]
pub enum SaveStatus {
    /// Freshly opened, nothing saved this session: show the modification time.
    Idle,
    Saved,
    Saving,
    Failed(String),
}

/// Right-click / "…" menu on a sidebar row.
#[derive(Clone, Debug)]
pub struct RowMenu {
    pub id: String,
    pub pos: Point<Pixels>,
    /// Which corner of the menu sits at `pos`.
    pub corner: Anchor,
    /// 下载 submenu open.
    pub sub: bool,
    /// The 批量操作 menu for the checked rows.
    pub batch: bool,
    /// The "…" button it hangs from (`design::hang`), by its bounds' slot; None: a right-click, at the pointer.
    pub from: Option<String>,
}

/// What the main pane shows: the open document, a folder's page, 回收站 or 设置.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Doc,
    /// No page picked (a start, what was open went away): the default folder's page
    /// (`Workspace::default_folder`), or the empty state when no folder is open.
    Default,
    Folder,
    Trash,
    Settings,
}

/// What a sidebar drop would import: files and folders from the Finder.
#[derive(Clone, Debug)]
pub enum DropImport { Files(Vec<std::path::PathBuf>) }

/// Where a page asked for goes (`Workspace::open_in`): a plain click's, a held key's, a menu item's.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OpenIn {
    /// The tab in front; a pinned one keeps its page, and this one opens in a new tab beside it
    /// (Obsidian's way).
    #[default]
    Here,
    /// 在新标签页中打开: a new tab, brought forward.
    Tab,
    /// ⌘-click (Ctrl-click on Windows and Linux) or a middle click: a new tab left behind, as a
    /// browser does.
    Behind,
    /// 在右侧打开: a new pane to the right.
    Side,
    /// 在新窗口中打开.
    Window,
}

impl OpenIn {
    /// A click with these keys held: ⌘ (Ctrl on Windows and Linux), a tab behind.
    pub fn click(m: &gpui::Modifiers, cx: &gpui::App) -> Self { Self::held(m.secondary(cx)) }
    pub fn held(secondary: bool) -> Self { if secondary { OpenIn::Behind } else { OpenIn::Here } }
}
