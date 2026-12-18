//! 锁定 in the window (the library's side is `store::Locked`): 锁定 / 解锁 in the 「…」 menus of a
//! page, a folder and a top-level folder; the open page read-only while locked, with a lock by
//! its title that unlocks it in one click; and 已锁定, with a way to unlock, for a change it
//! refuses (editing, renaming, moving, deleting, adding to a locked folder). A page locked
//! through its folder says so and unlocks the folder.

use crate::store::{Locked, LockedBy};

/// What a refused change says, in the interface's language: the library's `Locked`, or `None`
/// for any other error.
pub(crate) fn message(e: &anyhow::Error) -> Option<String> {
    let l = e.chain().find_map(|e| e.downcast_ref::<Locked>())?;
    Some(match l.by {
        LockedBy::Own => crate::localized_format!("「{}」已锁定，解锁后才能修改", "“{}” is locked. Unlock it to make changes.", l.title),
        LockedBy::Folder(_) | LockedBy::Top => crate::localized_format!("「{}」所在的文件夹「{}」已锁定，解锁后才能修改", "“{}” is in the locked folder “{}”. Unlock the folder to make changes.", l.title, l.folder),
    })
}
