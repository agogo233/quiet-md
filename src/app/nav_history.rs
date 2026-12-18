//! The window's side of `nav_history` (its `impl Workspace`): moved here from src/nav_history.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace;
use gpui::*;
use crate::nav_history::{GoBack, GoForward, GoUp, Dir, LAYERS, MAX, NavHistory};

impl NavHistory {
    /// `id` is on screen now: after a 后退 / 前进 to it, that step; else a new
    /// page, which drops what was ahead.
    pub fn visit(&mut self, id: &str) {
        match self.going.take().filter(|(_, to)| to == id) {
            Some((dir, _)) => {
                let (from, to) = match dir { Dir::Back => (&mut self.back, &mut self.forward), Dir::Forward => (&mut self.forward, &mut self.back) };
                while from.pop().is_some_and(|x| x != id) {}
                to.extend(self.at.take());
            }
            None if self.at.as_deref() == Some(id) => {}
            None => {
                #[cfg(target_family = "wasm")]
                if self.at.is_some() { web::push() }
                self.back.extend(self.at.take());
                if self.back.len() > MAX { self.back.remove(0); }
                self.forward.clear();
            }
        }
        self.at = Some(id.to_string());
    }

    /// The document 后退 / 前进 opens: the nearest one `exists` still knows
    /// (the ones gone since are dropped). It counts once `visit` sees it open.
    pub fn target(&mut self, dir: Dir, exists: impl Fn(&str) -> bool) -> Option<String> {
        let at = self.at.clone();
        let list = match dir { Dir::Back => &mut self.back, Dir::Forward => &mut self.forward };
        while list.last().is_some_and(|x| !exists(x) || Some(x) == at.as_ref()) { list.pop(); }
        let to = list.last().cloned()?;
        self.going = Some((dir, to.clone()));
        Some(to)
    }

    #[cfg(test)]
    pub fn can_go(&self, dir: Dir) -> bool {
        !match dir { Dir::Back => &self.back, Dir::Forward => &self.forward }.is_empty()
    }
}

/// ⌘[ / ⌘] (Ctrl+[ / Ctrl+] on Windows and Linux, where Alt+← / Alt+→ work
/// too, kept as written by `shortcuts::pc_binding`). In a board ⌘[ / ⌘] stay
/// 下移一层 / 上移一层: its context is deeper.
/// 上层文件夹: ⌘↑ as in the Finder, Alt+↑ as in Explorer (#641). Typing in a page, ⌘↑ stays the
/// editor's 移到文首 (its context is deeper); the 前往 menu's item works there too.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-[", GoBack, None), KeyBinding::new("cmd-]", GoForward, None)]);
    #[cfg(target_family = "wasm")]
    { web::listen(cx); crate::web_parts::init(cx); }
    if crate::shortcuts::mac() { cx.bind_keys([KeyBinding::new("cmd-up", GoUp, None)]); }
    else { cx.bind_keys([KeyBinding::new("alt-left", GoBack, None), KeyBinding::new("alt-right", GoForward, None), KeyBinding::new("alt-up", GoUp, None)]); }
}

impl Workspace {
    /// A dialog is open, or a layer holds the keyboard: 后退 / 前进 (keys, menu or mouse) leave the
    /// page behind it alone.
    pub(crate) fn layer_open(&self, window: &Window) -> bool {
        self.search_open || self.move_dlg.is_some() || self.confirm.is_some() || self.dialog_focus.is_open()
            || window.context_stack().iter().any(|c| LAYERS.iter().any(|l| c.contains(l)))
    }

    /// 后退 / 前进: a document gone from the library (or now a folder) is skipped. On the web the
    /// browser takes the step and its `popstate` comes back here (`go_now`), so the two stay in step.
    pub(crate) fn go(&mut self, dir: Dir, window: &mut Window, cx: &mut Context<Self>) {
        if self.layer_open(window) { return }
        #[cfg(target_family = "wasm")]
        if web::step(dir) { return }
        self.go_now(dir, window, cx);
    }

    /// 上层文件夹: a page's folder, a folder's own folder; a top-level folder (or a file opened from
    /// outside) has none above it.
    pub(crate) fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layer_open(window) { return }
        let at = match self.view {
            crate::shell::View::Doc => self.current.clone(),
            crate::shell::View::Folder => self.folder_current.clone(),
            _ => None,
        };
        let Some(up) = at.and_then(|id| self.ancestors(&id).last().map(|e| e.id.clone())) else { return };
        self.open(&up, window, cx);
    }

    pub(crate) fn go_now(&mut self, dir: Dir, window: &mut Window, cx: &mut Context<Self>) {
        if self.layer_open(window) { return }
        let entries = &self.entries;
        let Some(id) = self.nav.target(dir, |id| entries.iter().any(|e| e.id == id && e.meta.folder.is_none())) else { return };
        self.open(&id, window, cx);
    }
}

/// The browser's history on the web: the app's entry is numbered by `history.state.quiet`, one more
/// for each new page (`push`); a `popstate` to a lower number is 后退, to a higher one 前进.
#[cfg(target_family = "wasm")]
mod web {
    use crate::nav_history::Dir;
    use std::cell::Cell;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    thread_local! { static AT: Cell<f64> = const { Cell::new(0.) }; static LISTENING: Cell<bool> = const { Cell::new(false) }; }

    fn history() -> Option<web_sys::History> { web_sys::window()?.history().ok() }
    fn state(n: f64) -> JsValue { let o = js_sys::Object::new(); let _ = js_sys::Reflect::set(&o, &"quiet".into(), &n.into()); o.into() }

    pub fn push() {
        let n = AT.get() + 1.;
        if history().is_some_and(|h| h.push_state(&state(n), "").is_ok()) { AT.set(n) }
    }

    /// The browser takes 后退 / 前进 (true): its back only while the app's entries are behind, or it
    /// would leave the app.
    pub fn step(dir: Dir) -> bool {
        let Some(h) = history() else { return false };
        match dir { Dir::Back if AT.get() > 0. => h.back().is_ok(), Dir::Back => true, Dir::Forward => h.forward().is_ok() }
    }

    /// A phone's browser (`theme::compact`): its back is the native app's (`phone_back`).
    fn phone() -> bool { web_sys::window().and_then(|w| w.inner_width().ok()).and_then(|v| v.as_f64()).is_some_and(|w| crate::theme::compact(w as f32)) }

    pub fn listen(cx: &mut gpui::App) {
        if LISTENING.replace(true) { return }
        let (Some(w), Some(h)) = (web_sys::window(), history()) else { return };
        let _ = h.replace_state(&state(0.), "");
        // On a phone an entry of the app's own is always there to take the first back (Android's
        // button, Safari's edge swipe), so it shuts the drawer or goes up rather than leaving.
        if phone() { push() }
        let app = cx.to_async();
        let on = Closure::<dyn FnMut(web_sys::PopStateEvent)>::new(move |e: web_sys::PopStateEvent| {
            let n = js_sys::Reflect::get(&e.state(), &"quiet".into()).ok().and_then(|v| v.as_f64()).unwrap_or(0.);
            let dir = if n < AT.get() { Dir::Back } else if n > AT.get() { Dir::Forward } else { return };
            AT.set(n);
            if phone() {
                if dir == Dir::Forward { return }
                let mut took = false;
                app.update(|cx| for h in cx.windows().into_iter().filter_map(|w| w.downcast::<crate::app::Workspace>()) {
                    let _ = h.update(cx, |ws, window, cx| took |= ws.phone_back(window, cx));
                });
                // Gone back here: the next back finds the app's entry again. Nothing to go back to
                // at the first entry: the browser leaves, as Android's back leaves an app at its root.
                if took { if AT.get() == 0. { push() } } else if AT.get() == 0. && let Some(h) = history() { let _ = h.back(); }
                return
            }
            app.update(|cx| for h in cx.windows().into_iter().filter_map(|w| w.downcast::<crate::app::Workspace>()) {
                let _ = h.update(cx, |ws, window, cx| ws.go_now(dir, window, cx));
            });
        });
        let _ = w.add_event_listener_with_callback("popstate", on.as_ref().unchecked_ref());
        on.forget();
    }
}
