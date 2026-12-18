//! The files of a library folder as sync and the local history see them: which are synced
//! ([`synced`]: documents, pictures and attachments, the shared parts of `.quiet/`), what stands for
//! an empty folder ([`FOLDER_MARK`]) or an iCloud placeholder ([`placeholder`]), and the listing
//! itself ([`list`]). Below the sync engine (`remote::engine`), which carries them to a remote.

use crate::vfs::{self, KindExt};
use std::path::Path;

/// The file an iCloud placeholder stands for: `.<name>.icloud` is `<name>`, its contents left in
/// iCloud ("Optimize Mac Storage", macOS 13 and earlier; later ones keep the name and fetch on read).
/// Never uploaded itself, and never taken as its file gone ([`scan`]).
pub fn placeholder(path: &str) -> Option<String> {
    let (dir, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
    let real = name.strip_prefix('.')?.strip_suffix(".icloud").filter(|r| !r.is_empty())?;
    Some(if dir.is_empty() { real.to_string() } else { format!("{dir}/{real}") })
}

/// Whether `path` (relative to the library, with `/`) is a file Quiet
/// manages and so goes to the remote (D10): what a folder lists or a page shows,
/// by the app's one list of file types (`crate::shown`: documents, and the pictures
/// and PDFs pages show wherever they are, an Obsidian vault's `attachments/` as much
/// as `.assets/`), `.assets/` but its thumbnails, and the shared parts of `.quiet/`
/// (format, per-device metadata, trash, themes). Never the history (D3), locks,
/// temporary files, system litter, folders that never hold notes (`node_modules` …,
/// `shown::skips_name`) or anything in a folder of another app (`.git/`, `.obsidian/` …)
/// but an Obsidian vault's `.obsidian/app.json`: where the vault keeps attachments, and
/// what makes `![[…]]` look for them across the whole vault on the other device too.
pub fn synced(path: &str) -> bool {
    if placeholder(path).is_some() { return false }
    if let Some(dir) = marked_folder(path) { return !dir.split('/').any(|p| p.starts_with('.') || crate::shown::skips_name(p)) }
    let parts: Vec<&str> = path.split('/').collect();
    let name = parts[parts.len() - 1];
    if matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") || [".lock", ".tmp", ".sqlite-journal"].iter().any(|s| name.ends_with(s)) { return false }
    match parts[..] {
        [".gitignore"] => true,
        [".quiet", "format.json"] => true,
        // FORMAT 5's whole file per device; FORMAT 6's shards in a folder per
        // device. Not a conversion's `<id>.tmp/` or the `<id>.json.single` it keeps.
        [".quiet", "meta", file] => file.ends_with(".json"),
        [".quiet", "meta", dev, file] => !dev.ends_with(".tmp") && file.ends_with(".json"),
        // Markdown pages' 评论, a folder per device (comments.md 3).
        [".quiet", "comments", dev, file] => !dev.ends_with(".tmp") && file.ends_with(".json"),
        // FORMAT 5's shared trash index and the copy FORMAT 6 keeps of it are this computer's.
        [".quiet", "trash", "index.json" | "index.json.v5"] => false,
        [".quiet", "trash" | "themes", _, ..] => true,
        [".quiet", ..] => false,
        [".assets", "thumbs", ..] => false,
        [".assets", _, ..] => true,
        [.., ".obsidian", "app.json"] => !parts[..parts.len() - 2].iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)),
        _ => !parts.iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)) && (is_document(name) || crate::shown::is_attachment(name)),
    }
}

/// An empty folder goes to the remote as this file in it (`<folder>/.quiet-folder`, empty), so the
/// folder is there on every device: git and the cloud keep files, not folders. On disk there is
/// no such file ([`Dir`] lists one for each empty folder, writing it makes the folder, removing it
/// takes the folder away if it is still empty); builds before it skip the name (a dot), leaving
/// the remote's as it is.
pub const FOLDER_MARK: &str = ".quiet-folder";

/// The folder `path` marks ([`FOLDER_MARK`]), if it is one's mark.
pub fn marked_folder(path: &str) -> Option<&str> { path.strip_suffix(FOLDER_MARK)?.strip_suffix('/').filter(|d| !d.is_empty()) }

/// What a folder may hold and still be empty: what the system leaves (Finder's, Explorer's).
pub(crate) fn litter(name: &str) -> bool { matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") }

/// A folder nothing under which is synced, so a scan need not go in.
pub(crate) fn skipped_dir(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    match parts[..] {
        [".quiet", "meta", dev, ..] if dev.ends_with(".tmp") => true,
        [".quiet"] | [".assets"] | [".quiet", "meta" | "trash" | "themes" | "comments", ..] => false,
        [".assets", "thumbs", ..] => true,
        [".assets", ..] => false,
        // An Obsidian vault's settings, for its `app.json` alone.
        [.., ".obsidian"] => parts[..parts.len() - 1].iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)),
        _ => parts.iter().any(|p| p.starts_with('.') || crate::shown::skips_name(p)),
    }
}

/// A document a folder lists (`shown::LIBRARY_FILES`, `.markdown` and `.mdown` too).
pub(crate) fn is_document(name: &str) -> bool { crate::shown::kind_of_name(name).is_some() }

/// A file in the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub path: String,
    pub size: u64,
    /// Last modified, in nanoseconds since 1970; 0 when unknown.
    pub modified: u128,
}

/// Every file of the folder at `root` that sync may take (it lists more; [`synced`] picks), and a
/// [`FOLDER_MARK`] for each empty folder; an error names the folder that could not be read.
pub fn list(root: &Path) -> Result<Vec<Local>, String> {
    fn local(dir: &Path, e: std::io::Error) -> String { format!("{}: {e}", dir.display()) }
    fn walk(root: &Path, rel: &str, out: &mut Vec<Local>) -> Result<(), String> {
        let dir = if rel.is_empty() { root.to_path_buf() } else { root.join(rel) };
        let mut empty = !rel.is_empty();
        for e in vfs::read_dir(&dir).map_err(|e| local(&dir, e))? {
            let e = e.map_err(|e| local(&dir, e))?;
            if !e.file_name().to_str().is_some_and(litter) { empty = false }
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            let path = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            let kind = e.file_type().map_err(|e| local(&dir, e))?;
            // A link the user made to a document's file (`store::links`) goes as that file; one
            // to a folder, to nothing or to a file the library doesn't list is left.
            if kind.is_symlink() {
                // Not in `.quiet`, `.assets` and the like: a link there is not one the user made.
                let user = !path.split('/').any(|p| p.starts_with('.'));
                if user && crate::store::DocKind::of_name(&path).is_some() && let Ok(m) = vfs::metadata(e.path()) && m.is_file() {
                    let modified = m.modified().ok().and_then(|t| t.duration_since(web_time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                    out.push(Local { path, size: m.len(), modified });
                }
                continue
            }
            if kind.fs_is_dir() {
                if !skipped_dir(&path) { walk(root, &path, out)? }
            } else if let Ok(m) = e.metadata() {
                let modified = m.modified().ok().and_then(|t| t.duration_since(web_time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                out.push(Local { path, size: m.len(), modified });
            }
        }
        // An empty folder: its mark, read every time (it is nothing to read).
        if empty { out.push(Local { path: format!("{rel}/{FOLDER_MARK}"), size: 0, modified: 0 }) }
        Ok(())
    }
    let mut out = vec![];
    walk(root, "", &mut out)?;
    Ok(out)
}
