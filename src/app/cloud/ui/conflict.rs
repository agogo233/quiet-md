//! The window's side of `cloud::ui::conflict` (its `impl Workspace`): moved here from src/cloud/ui/conflict.rs,
//! which keeps the feature's own types and logic.
use crate::cloud::Cloud;
use crate::app::Workspace;
use gpui::*;
use std::path::PathBuf;
use crate::cloud::Keep;
use fdl_core::remote::cloud::conflict::Conflict;
use crate::cloud::ui::conflict::{bars, outside_name};

impl Workspace {
    /// Bring the open document's conflict bars up to date: when another document opens, or the
    /// folder's count of records changes.
    pub(crate) fn sync_conflicts(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self.editor.clone() else { self.conflicts_for = None; return };
        let Some(id) = self.current.clone() else { return };
        let count = self.conflict_count(&id, cx);
        let now = Some((id.clone(), count));
        if self.conflicts_for == now { return }
        self.conflicts_for = now;
        let records = self.conflict_records(&id, count);
        ed.update(cx, |e, cx| e.set_cloud_bars(bars(&records), cx));
    }

    /// Every top-level folder holding `id`'s file, with its path there: the one it was opened from and
    /// any it is inside of too (Quiet Notes holds Quiet Notes/Han Meimei, added on its own), whose
    /// records name it by another path.
    fn conflict_roots(&self, id: &str) -> Vec<(String, String)> {
        let Some(file) = self.store.file_path(id) else { return vec![] };
        self.store.top_keys_dirs().into_iter().filter_map(|(k, dir)| file.strip_prefix(&dir).ok().map(|r| (k, r.to_string_lossy().replace('\\', "/")))).collect()
    }

    /// How many records the folders holding `id`'s file have: the bars are read again when it moves.
    fn conflict_count(&self, id: &str, cx: &App) -> usize {
        self.conflict_roots(id).iter().map(|(k, _)| Cloud::folder(k, cx).map_or(0, |f| f.conflicts)).sum()
    }

    /// `id`'s conflict records: the sync's (of every folder holding it with any) and this computer's
    /// from saves that merged a change made outside.
    fn conflict_records(&self, id: &str, count: usize) -> Vec<(PathBuf, Conflict)> {
        let mut records = vec![];
        for (key, rel) in self.conflict_roots(id) {
            if count > 0 { for r in Cloud::conflicts(&key, &rel) { if !records.iter().any(|(f, _)| *f == r.0) { records.push(r) } } }
            // A save that merged a change made outside keeps its records in this computer's data, synced or
            // not (`Store::save_editor_since`).
            for r in fdl_core::remote::cloud::conflict::load(&fdl_core::app_dirs::local_data_dir(), &key, &rel) {
                if !records.iter().any(|(f, _)| *f == r.0) { records.push(r) }
            }
        }
        records
    }

    /// A save merged the editor's text with a change made outside (`Store::save_editor_since`):
    /// every view of the page takes the merge as one undo step, the bars come up for the places
    /// both changed, and a toast says whose change came in.
    pub(crate) fn take_outside_merge(&mut self, id: &str, cx: &mut Context<Self>) {
        let Ok(Some(m)) = self.store.with(Some(id), |s| Ok(s.take_outside_merge(id))) else { return };
        let install = |w: &mut Self, cx: &mut Context<Self>| if let Some(ed) = &w.editor { ed.update(cx, |e, cx| e.receive_external(&m.doc, cx)); };
        install(self, cx);
        // the same page in another pane or tab, here or in another window (tabs.rs), takes it too
        let mut parked = self.parked_editors(id);
        for peer in Self::other_workspaces(cx) {
            parked.extend(peer.read(cx).parked_editors(id));
            if peer.read(cx).current.as_deref().is_some_and(|c| self.store.same_file(c, id)) { peer.update(cx, install); }
        }
        for ed in parked { ed.update(cx, |e, cx| e.receive_external(&m.doc, cx)); }
        self.refresh_conflict_bars(id, cx);
        let by = outside_name(&m.by);
        let t = if m.conflicts == 0 { crate::localized_format!("已合并{}的改动", "Merged the change from {}", by) }
            else { crate::localized_format!("已合并{}的改动，有 {} 处两边都改了", "Merged the change from {}; {} places changed on both sides", by, m.conflicts) };
        self.show_toast_kind(crate::ui::ToastKind::Info, &t, cx);
    }

    /// Every page showing `id` takes its bars afresh: this tab, the tabs and panes behind (a
    /// document open in two panes has the bars in both) and the other windows.
    pub(crate) fn refresh_conflict_bars(&mut self, id: &str, cx: &mut Context<Self>) {
        self.conflicts_for = None;
        self.sync_conflicts(cx);
        let count = self.conflict_count(id, cx);
        let records = self.conflict_records(id, count);
        let mut parked = self.parked_editors(id);
        for peer in Self::other_workspaces(cx) {
            parked.extend(peer.read(cx).parked_editors(id));
            if peer.read(cx).current.as_deref().is_some_and(|c| self.store.same_file(c, id)) { peer.update(cx, |w, cx| { w.conflicts_for = None; w.sync_conflicts(cx) }) }
        }
        for ed in parked { ed.update(cx, |e, cx| e.set_cloud_bars(bars(&records), cx)) }
    }

    /// A pick on a bar: what is typed is written first, then the runtime applies the pick to the file.
    pub(crate) fn resolve_conflict(&mut self, record: PathBuf, keep: Keep, cx: &mut Context<Self>) {
        if !self.flush(cx) { self.confirm = Some(crate::app::Confirm::SaveFailed); cx.notify(); return }
        // A save's merge with a change made outside settles here, on this computer.
        if self.resolve_local_conflict(&record, keep) { if let Some(id) = self.current.clone() { self.refresh_conflict_bars(&id, cx) } cx.notify(); return }
        Cloud::resolve(&record, keep, cx);
        self.conflicts_for = None;
        cx.notify();
    }

    /// A record of a save's merge with a change made outside (`Store::save_editor_since`), in this
    /// computer's data rather than the sync's: the pick goes to the file here, the record goes, and
    /// the page takes the file in as any outside change. False: not one of those (the sync's own).
    fn resolve_local_conflict(&mut self, record: &std::path::Path, keep: Keep) -> bool {
        use fdl_core::remote::cloud::conflict::{self, Pick};
        if !record.starts_with(fdl_core::app_dirs::local_data_dir().join("roots")) { return false }
        // `<data>/roots/<key>/conflicts/<id>/<time>.json`
        let Some(key) = record.ancestors().nth(3).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()) else { return false };
        let Some(dir) = self.store.top_keys_dirs().into_iter().find(|(k, _)| *k == key).map(|(_, d)| d) else { return false };
        let Ok(c) = std::fs::read(record).map_err(anyhow::Error::from).and_then(|b| Ok(serde_json::from_slice::<Conflict>(&b)?)) else { return false };
        // the sync's and Feishu's own records may sit in the same data: those go to their runtime
        if !c.outside { return false }
        let pick = match keep { Keep::Mine => Pick::Mine, Keep::Theirs => Pick::Theirs, Keep::Both => Pick::Both };
        use fdl_core::remote::engine::Folder;
        let folder = fdl_core::remote::engine::Dir(dir);
        let current = folder.read(&c.path).unwrap_or_default();
        if let Some(bytes) = conflict::apply(&current, &c, pick) && let Err(e) = folder.write(&c.path, &bytes) {
            crate::logging::write(&format!("conflict: writing {}: {e:#}", c.path));
            return true
        }
        let _ = conflict::resolve(record);
        true
    }
}
