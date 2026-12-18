//! 文件夹表 (`显示 › 表格`): a folder page as a 数据表 of its pages, a column per property
//! (`fdl_core::table::folder`). The table is the 数据表's own view over a `BaseState` whose rows
//! are the folder's pages; what only the library can do (a new page, a rename, the trash) comes
//! back here as `FolderEvent::Ops` and goes the way the sidebar's own gestures go.

use crate::table::TableView;
use gpui::*;
use std::collections::HashMap;
use std::path::PathBuf;

/// The folder tables open, by folder page.
#[derive(Default)]
pub(crate) struct FolderTables(pub(crate) std::cell::RefCell<HashMap<String, Open>>);

pub(crate) struct Open {
    pub(crate) dir: PathBuf,
    pub(crate) view: Entity<TableView>,
    /// Rows deleted, their pages in the 回收站 by id: an undo that puts a row back brings its page back.
    pub(crate) trashed: HashMap<u64, String>,
    pub(crate) _subs: Vec<Subscription>,
}
