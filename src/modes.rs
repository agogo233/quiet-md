//! The header's 编辑 / 阅读 mode switch, the 快捷键 drawer (⌘ + /) and the
//! "?" help button at the bottom right of the page that opens it.

use gpui::*;

actions!(workspace, [EditMode, ReadMode, ToggleShortcuts]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-alt-e", EditMode, None),
        KeyBinding::new("ctrl-alt-v", ReadMode, None),
        KeyBinding::new("cmd-/", ToggleShortcuts, None),
        KeyBinding::new("cmd-alt-n", crate::shell::NewDoc, None),
    ]);
}

/// The mode button: 85×32, 16px left of "…" (whose right edge is
/// `MENU_RIGHT` from the window's).
pub(crate) const DRAWER_W: f32 = 314.;

/// 快捷键 rows: icon, description, keys; `None` separates groups.
type Row = Option<(&'static str, &'static str, &'static str)>;

pub(crate) const STANDARD: &[Row] = &[
    // 复制, 剪切, 粘贴 and 全选 are the live rows above (with the user's keys), not repeated here.
    Some(("keyboard", "阅读模式切回编辑", "E")), Some(("keyboard", "逐字扩选", "⇧← / ⇧→")), Some(("keyboard", "逐行扩选", "⇧↑ / ⇧↓")),
    Some(("keyboard", "选到行首 / 行尾", "⌘⇧← / ⌘⇧→")), Some(("keyboard", "选到文档开头 / 结尾", "⌘⇧↑ / ⌘⇧↓")),
];
pub(crate) const MARKDOWN: &[Row] = &[
    Some(("heading-1", "一级标题", "# 空格")),
    Some(("heading-2", "二级标题", "## 空格")),
    Some(("heading-3", "三级标题", "### 空格")),
    Some(("list-ordered", "有序列表", "1. 空格")),
    Some(("list", "无序列表", "- 空格 或 * 空格")),
    Some(("list-todo", "任务列表", "[] 空格")),
    Some(("indent-increase", "增加缩进", "Tab")),
    Some(("indent-decrease", "减少缩进", "Shift + Tab")),
    Some(("quote", "引用", "> 空格")),
    Some(("code", "代码", "`代码`")),
    Some(("braces", "代码块", "``` 空格 或 ``` 代码语言 空格")),
    None,
    Some(("bold", "加粗", "**文字** 空格")),
    Some(("italic", "斜体", "*文字* 空格")),
    Some(("underline", "下划线", "~文字~ 空格")),
    Some(("strikethrough", "删除线", "~~文字~~ 空格")),
    Some(("sigma", "公式", "$$文字$$")),
    Some(("divider", "分隔线", "--- 或 ***")),
];

/// Vim 编辑模式's keys (shown while it is on): (中文, English, keys); `None` separates groups.
/// ⌃ reads as Ctrl off the Mac (`shortcuts::keys`).
const VIM: &[Option<(&str, &str, &str)>] = &[
    Some(("回到普通模式", "Back to Normal mode", "Esc / ⌃[")),
    Some(("在光标前 / 行首插入", "Insert before caret / at line start", "i / I")),
    Some(("在光标后 / 行尾插入", "Append after caret / at line end", "a / A")),
    Some(("在下方 / 上方新起一行", "Open a line below / above", "o / O")),
    Some(("可视 / 整行可视", "Visual / Visual line", "v / V")),
    None,
    Some(("左 / 下 / 上 / 右", "Left / down / up / right", "h / j / k / l")),
    Some(("下一词 / 词尾 / 上一词", "Next word / word end / previous word", "w / e / b")),
    Some(("行首 / 第一个字 / 行尾", "Line start / first character / line end", "0 / ^ / $")),
    Some(("文档开头 / 结尾", "Document start / end", "gg / G")),
    Some(("上一个 / 下一个标题", "Previous / next heading", "[h / ]h")),
    Some(("上一段 / 下一段", "Previous / next paragraph", "{ / }")),
    Some(("向下 / 向上半页", "Half a page down / up", "⌃D / ⌃U")),
    Some(("在行内找字符", "Find a character in the line", "f / F / t / T")),
    Some(("Flash 跳转", "Flash jump", "s")),
    Some(("查找 / 下一个 / 上一个", "Find / next / previous", "/ / n / N")),
    None,
    Some(("删除 / 整行 / 到行尾", "Delete / line / to line end", "d / dd / D")),
    Some(("修改 / 整行 / 到行尾", "Change / line / to line end", "c / cc / C")),
    Some(("复制 / 整行 / 粘贴", "Yank / line / paste", "y / yy / p / P")),
    Some(("缩进 / 减少缩进", "Indent / outdent", ">> / <<")),
    Some(("撤销 / 重做 / 重复", "Undo / redo / repeat", "u / ⌃R / .")),
    Some(("切换大小写 / 合并行", "Toggle case / join lines", "~ / J")),
    Some(("文本对象", "Text objects", "iw / aw / i\" / i(")),
    None,
    Some(("后退 / 前进", "Back / forward", "⌃O / ⌃I")),
    Some(("搜索文档", "Search documents", "Space b")),
    Some(("目录 / 侧栏 / 快捷键", "Outline / sidebar / shortcuts", "Space o / Space e / Space ?")),
];

pub(crate) fn vim_rows() -> Vec<AnyElement> {
    VIM.iter().map(|r| match r {
        None => div().h(px(12.)).into_any_element(),
        Some((zh, en, keys)) => row(crate::l10n::tr(zh, en), None, seq(crate::shortcuts::keys(keys))),
    }).collect()
}

pub(crate) fn rows(list: &[Row]) -> Vec<AnyElement> {
    list.iter()
        .map(|r| match r {
            None => div().h(px(12.)).into_any_element(),
            Some((ic, desc, keys)) => row(crate::l10n::text(desc), (*ic != "keyboard").then_some(*ic), seq(crate::shortcuts::keys(crate::l10n::text(keys)))),
        })
        .collect()
}

/// One line: shadcn's small `Item` without its frame — an optional muted glyph, the action in
/// `text-sm`, its keys on the right.
pub(crate) fn row(title: impl Into<SharedString>, glyph: Option<&'static str>, keys: AnyElement) -> AnyElement {
    let g = crate::design::geo();
    div().min_h(px(32.)).py(px(4.)).flex().items_center().gap(px(g.menu_gap))
        .children(glyph.map(|ic| div().flex_none().child(crate::design::icon(ic, 16., crate::design::color::muted_foreground()))))
        .child(div().flex_1().min_w_0().text_size(px(g.text)).line_height(px(crate::design::text::SM_LINE)).text_color(crate::design::color::foreground()).child(title.into()))
        .child(div().flex_none().max_w(px(150.)).flex().flex_wrap().justify_end().items_center().gap(px(4.)).child(keys))
        .into_any_element()
}

/// A sequence (`# 空格`, `- 空格 或 * 空格`, `⌘C / ⌘X / ⌘V`): each way to type it a `Kbd`, the
/// language's "or" (as the translated string has it) or the / between. The 键盘快捷键 rows
/// go without the keyboard glyph, as the ones above them.
pub(crate) fn seq(keys: &'static str) -> AnyElement {
    const OR: &[&str] = &[" / ", " 或 ", " or ", " o ", " ou ", " または ", " 또는 ", " veya ", " أو "];
    let sep = OR.iter().find(|o| keys.contains(**o)).copied();
    let parts: Vec<&str> = match sep { Some(o) => keys.split(o).collect(), None => vec![keys] };
    let mut d = div().flex().flex_wrap().justify_end().items_center().gap(px(4.));
    for (i, k) in parts.into_iter().enumerate() {
        if i > 0 { d = d.child(div().text_size(px(crate::design::geo().text_xs)).text_color(crate::design::color::muted_foreground()).child(sep.unwrap_or("").trim())); }
        d = d.child(crate::design::Kbd::new(k));
    }
    d.into_any_element()
}

pub(crate) fn caps(key: &str) -> AnyElement {
    if key.is_empty() { return div().text_size(px(crate::design::geo().text_xs)).text_color(crate::design::color::muted_foreground()).child(crate::shortcuts::pretty(key)).into_any_element() }
    crate::design::KbdGroup::new(crate::shortcuts::strokes(key)).into_any_element()
}

/// A section's heading: a group label (`text-xs`, `muted-foreground`, medium), as a menu's.
pub(crate) fn section(title: &'static str) -> Div {
    let g = crate::design::geo();
    div().pb(px(4.)).text_size(px(g.text_xs)).line_height(px(crate::design::text::XS_LINE)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::muted_foreground()).child(title)
}
