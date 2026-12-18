//! 模板 (#603) in the window: 新建 › 从模板新建 (the templates of the top-level folder the new
//! page goes to, then 打开模板文件夹), and 存为模板 in a page's and a row's menus. A templates
//! folder is an ordinary folder at the top of a top-level folder, named 模板 / Templates
//! (`fdl_core::template`), so templates are edited, synced and kept as any page is; what
//! placeholders a template may hold and how a copy fills them is the core's.

use crate::l10n::tr;

/// What a templates folder is called when Quiet makes one: one of `template::FOLDER_NAMES`.
pub(crate) fn folder_name() -> &'static str { tr("模板", "Templates") }

/// Weekdays in Chinese for a Chinese interface.
pub(crate) fn zh() -> bool { matches!(crate::l10n::lang(), crate::l10n::Lang::Zh | crate::l10n::Lang::ZhTw) }
