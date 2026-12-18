//! 所有评论 (comments.md 6): every thread in a folder, or a top-level folder, by document — the
//! last touched first — in a dialog; 未解决 / 已解决 / 全部 above. A row opens its document with the
//! thread picked in the column (`Editor::show_comment`).

use fdl_core::comments;
use gpui::*;

/// What the dialog lists, read as it opened.
pub struct CommentsPage {
    pub name: String,
    pub docs: Vec<DocThreads>,
    /// 0 未解决, 1 已解决, 2 全部.
    pub filter: usize,
    pub scroll: ScrollHandle,
}

pub struct DocThreads { pub id: String, pub title: String, pub threads: Vec<Row> }

pub struct Row {
    pub id: String,
    /// What the anchor covers now, else the last words it covered.
    pub quote: String,
    pub whole: bool,
    pub detached: bool,
    pub solved: bool,
    pub author: String,
    pub text: String,
    pub replies: usize,
    pub touched: u64,
}

/// A document's threads as rows, the last touched first.
pub fn rows(doc: &fdl_core::model::Document) -> Vec<Row> {
    let texts = comments::anchor_texts(doc);
    let gone = comments::detached(doc);
    let mut out: Vec<Row> = doc.comments.iter().map(|t| Row {
        id: t.id.clone(),
        quote: texts.get(&t.id).cloned().unwrap_or_else(|| t.quote.clone()).replace('\n', " "),
        whole: t.whole,
        detached: gone.contains(&t.id),
        solved: t.solved.is_some(),
        author: t.author().to_string(),
        text: t.replies.first().map(|r| r.text.text.replace('\n', " ")).unwrap_or_default(),
        replies: t.replies.len().saturating_sub(1),
        touched: t.touched(),
    }).collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.touched));
    out
}

pub(crate) fn shown(r: &Row, filter: usize) -> bool { match filter { 0 => !r.solved, 1 => r.solved, _ => true } }
