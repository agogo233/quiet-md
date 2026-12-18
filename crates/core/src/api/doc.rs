//! A document as data: blocks and rich text (`model`), properties, block references, comments and
//! the changes a page records; line diffs of text.

pub use crate::model::{Block, BlockId, BlockKind, Document, RichText};
pub use crate::{block_ref, changes, comments, diff, emoji, model, props};
