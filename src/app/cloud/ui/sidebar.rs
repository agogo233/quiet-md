//! The window's side of `cloud::ui::sidebar` (its `impl Workspace`): moved here from src/cloud/ui/sidebar.rs,
//! which keeps the feature's own types and logic.
use crate::cloud::ui::sidebar::SYNCING;
use crate::cloud::Cloud;
use crate::app::Workspace;
use fdl_core::remote::cloud::status::*;
use gpui::*;
use crate::cloud::ui::sidebar::{SETTLE, cloud, explain, mark};

impl Workspace {
    /// The open explanation (`cloud_pop`), hung under the dot.
    pub(crate) fn render_cloud_pop(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (key, pos) = self.cloud_pop.clone()?;
        let s = Cloud::status(cx);
        let f = s.folders.iter().find(|f| f.key == key && matches!(f.state, SyncState::Attention(_)))?.clone();
        let quota = s.usage.map(|u| u.quota);
        let on = self.cloud_on(cx);
        let pop = explain(&f, quota, &on).occlude().on_mouse_down_out(cx.listener(|w, _, _, cx| { w.cloud_pop = None; cx.notify(); }));
        Some(deferred(anchored().position(pos).snap_to_window_with_margin(crate::design::menu::margin()).child(pop)).with_priority(2).into_any_element())
    }

    /// The mark beside top-level folder `key`'s name in the sidebar.
    pub(crate) fn cloud_mark(&self, key: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        // a phone's folder only on this device has no library and still shows the dot
        let f = Cloud::status(cx).folders.iter().find(|f| f.key == key && (f.library.is_some() || matches!(f.state, SyncState::Attention(Reason::LocalOnly)))).cloned()?;
        // a sync shows once it has gone on for SETTLE; a redraw then puts the ring up if it still is
        if matches!(f.state, SyncState::Syncing { .. }) {
            let (fresh, young) = SYNCING.with_borrow_mut(|m| { let fresh = !m.contains_key(key); let at = *m.entry(key.to_string()).or_insert_with(web_time::Instant::now); (fresh, at.elapsed() < SETTLE) });
            if young {
                if fresh { cx.spawn(async move |w, cx| { cx.background_executor().timer(SETTLE).await; let _ = w.update(cx, |_, cx| cx.notify()); }).detach(); }
                return None
            }
        } else { SYNCING.with_borrow_mut(|m| m.remove(key)); }
        let k = f.key.clone();
        let me = cx.entity().downgrade();
        let me2 = me.clone();
        mark(&f, move |pos, _, cx| { let _ = me.update(cx, |w, cx| { w.cloud_pop = if w.cloud_pop.as_ref().is_some_and(|p| p.0 == k) { None } else { Some((k.clone(), pos)) }; cx.notify(); }); },
            move |_, cx| { let _ = me2.update(cx, |w, cx| { w.open_settings(crate::settings::Page::Sync, cx); cx.notify(); }); })
    }

    /// Top-level folder `key` synced and up to date: its hover cloud, at `alpha`.
    pub(crate) fn cloud_hover(&self, key: &str, alpha: f32, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let s = Cloud::status(cx);
        let f = s.folders.iter().find(|f| f.key == key && f.library.is_some() && matches!(f.state, SyncState::Synced { .. }))?;
        Some(cloud(f, alpha))
    }
}
