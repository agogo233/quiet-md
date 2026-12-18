//! Editing a document: `editor::Core` takes every change to its structure (checkpoint, a Core
//! method, then changed), finding and replacing.

pub use crate::editor::core::{Core, Pos, Selection};
pub use crate::editor;
