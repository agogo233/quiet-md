//! 图片与附件 (#586): what a top-level folder's asset folder holds — the pictures pasted, dropped or
//! picked into its documents and the files attached to them — in a dialog, as 所有评论 is: 全部 /
//! 图片 / 附件 / 未被引用 above, then a grid of cards, newest first, each with its picture or kind,
//! its size and the documents using it (a click opens the first). 未被引用 is the unused-asset sweep's
//! answer (#237: the 回收站 and the history count as using a file), and 移出未被引用的文件 hands those
//! to its confirm. The files stay where they are (the folder stays self-contained); this is a way to
//! see them, not a place they move to.

use fdl_core::asset_users::AssetFile;
use gpui::*;
use std::collections::HashSet;
use std::path::PathBuf;

/// Cards drawn at first, and added by each 显示更多: a folder of thousands of screenshots opens quickly.
pub(crate) const PAGE: usize = 120;
pub(crate) const CARD: f32 = 132.;

pub struct AssetsPage {
    pub key: String,
    pub root: PathBuf,
    pub name: String,
    pub files: Vec<Item>,
    /// The sweep's answer once it is in: the names nothing uses, or why it couldn't tell.
    pub unused: Option<Result<HashSet<String>, String>>,
    /// 0 全部, 1 图片, 2 附件, 3 未被引用.
    pub filter: usize,
    pub shown: usize,
    pub scroll: ScrollHandle,
}

pub struct Item {
    pub file: AssetFile,
    pub picture: bool,
    /// The documents using it: their ids (to open) and titles.
    pub users: Vec<(Option<String>, String)>,
}

impl AssetsPage {
    pub(crate) fn keep(&self, it: &Item, f: usize) -> bool {
        match f {
            1 => it.picture,
            2 => !it.picture,
            3 => matches!(&self.unused, Some(Ok(u)) if u.contains(&it.file.name)),
            _ => true,
        }
    }
}

/// The name shown: an attachment's own, not its `files/<id>/`; a pasted picture's uuid as it is.
pub(crate) fn shown_name(name: &str) -> &str { name.rsplit('/').next().unwrap_or(name) }
