//! A library on disk: documents and folders (`store`), top-level folders, pins, what a folder shows,
//! where pictures and attachments go, history versions, who wrote what, the guides.

pub use crate::doc_kind::DocKind;
pub use crate::store::{Entry, Store};
pub use crate::{doc_kind, doc_stats, guides, library_paths, links, pins, shown, store, top_folders, versions, writers};
