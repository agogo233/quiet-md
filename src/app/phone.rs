//! The window's side of `phone` (its `impl Workspace`): moved here from src/phone.rs,
//! which keeps the feature's own types and logic.
use crate::app::Workspace; use crate::shell::RowMenu;
use crate::design::{MenuItem, MenuSeparator, color};
use crate::l10n::{display_title, tr};
use crate::store::Entry;
use crate::theme::{self, Theme};
use crate::ui::{icon, list_line, ui_text};
use gpui::{prelude::FluentBuilder, *};
use std::rc::Rc;
use web_time::Instant;
use crate::phone::{ACTION_W, Action, BAR_H, DRAWER_ACTION_W, DrawerPull, FAB, FLING, FULL, Held, SEARCH_H, SETTLE, Swipe, TITLE_H, ease, row_h, settle, sheet_tick, stays_open};
use crate::platform::{Haptic, haptic, system, text};

impl Workspace {
    pub(crate) fn phone(&self, window: &Window) -> bool { theme::compact(f32::from(window.viewport_size().width)) }

    /// The swipe actions a row has, leftmost first (a folder pins as a page does). A top-level
    /// folder's row and a file outside the library keep to their own menus.
    fn phone_actions(&self, e: &Entry) -> &'static [Action] {
        if crate::shared_store::top_of_row(&e.id).is_some() || e.meta.local() { &[] }
        else { &[Action::Pin, Action::Delete] }
    }

    fn phone_scroll_handle(&self) -> ScrollHandle { self.phone.scroll.clone() }

    /// A phone's cards scroll in its column: a carried card scrolls that (`folder_card.rs`).
    pub(crate) fn phone_grid_scroll(&self) -> Option<ScrollHandle> { self.phone.paged.then(|| self.phone.scroll.clone()) }

    fn row_at(&self, at: Point<Pixels>) -> Option<String> {
        self.phone.rows.borrow().iter().find(|(_, b)| b.contains(&at)).map(|(id, _)| id.clone())
    }

    fn close_swipe(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.phone.swipe.as_mut() && s.settle.is_none_or(|(_, _, to)| to != 0.) {
            s.drag = false;
            s.settle = Some((Instant::now(), s.x, 0.));
            cx.notify();
        }
    }

    /// How far the drawer is out, of its width `w`: following a finger or settling, else all or nothing.
    pub(crate) fn drawer_out(&self, w: f32) -> f32 {
        match &self.phone.drawer { Some(d) => d.x.min(w), None => if self.sidebar_open { w } else { 0. } }
    }

    /// ☰ and the scrim: the drawer slides out or back rather than appearing.
    pub(crate) fn slide_drawer(&mut self, open: bool, window: &Window, cx: &mut Context<Self>) {
        let w = self.sidebar_w(window);
        let from = self.drawer_out(w);
        self.sidebar_open = true;
        self.phone.drawer = Some(DrawerPull { x: from, w, drag: false, vel: 0., last: Instant::now(), settle: Some((Instant::now(), from, if open { w } else { 0. })) });
        cx.notify();
    }

    /// A touch pan that pulls the drawer: out from a top-level folder's page (`page`: the pan
    /// started on its content, clear of the system's edge gestures), back over the open drawer.
    /// Only a pan clearly sideways, so the column's scroll and a row's press and carry keep theirs.
    /// Returns whether the pan was the drawer's.
    fn drawer_pan(&mut self, ev: &ScrollEvent, page: bool, window: &Window, cx: &mut Context<Self>) -> bool {
        if ev.source != ScrollSource::Touch || !self.drawer(window) { return false }
        let d = ev.delta.pixel_delta(px(20.));
        let (dx, dy) = (f32::from(d.x), f32::from(d.y));
        match ev.touch_phase {
            TouchPhase::Started => {
                if self.phone.drawer.as_ref().is_some_and(|d| d.settle.is_none()) || dx.abs() <= 2. * dy.abs() { return false }
                if self.phone.swipe.is_some() || self.phone.held.is_some() || self.batch.is_some() || self.rename.is_some() { return false }
                let w = self.sidebar_w(window);
                let from = self.drawer_out(w);
                let opening = page && !self.sidebar_open && dx > 0.;
                // over the open drawer only the drawer's listener, after its rows', takes a pan back
                let closing = !page && self.sidebar_open && dx < 0.;
                if !opening && !closing { return false }
                self.sidebar_open = true;
                self.phone.drawer = Some(DrawerPull { x: (from + dx).clamp(0., w), w, drag: true, vel: 0., last: Instant::now(), settle: None });
                cx.notify();
                true
            }
            TouchPhase::Moved => {
                let Some(p) = self.phone.drawer.as_mut().filter(|p| p.drag) else { return false };
                let dt = p.last.elapsed().as_secs_f32().max(0.004);
                p.vel = 0.6 * (dx / dt) + 0.4 * p.vel;
                p.last = Instant::now();
                p.x = (p.x + dx).clamp(0., p.w);
                cx.notify();
                true
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(p) = self.phone.drawer.as_mut().filter(|p| p.drag) else { return false };
                p.drag = false;
                // a finger that stopped before lifting flung nothing
                let vel = if p.last.elapsed().as_secs_f32() > 0.1 { 0. } else { p.vel };
                let open = if vel > FLING { true } else if vel < -FLING { false } else { p.x > p.w / 2. };
                p.settle = Some((Instant::now(), p.x, if open { p.w } else { 0. }));
                cx.notify();
                true
            }
        }
    }

    /// The listener for those pans: on a top-level folder's page (`page`), the content
    /// under the bar; over the open drawer, all of it but rows swiped for their actions.
    pub(crate) fn drawer_gesture(&self, page: bool, cx: &mut Context<Self>) -> AnyElement {
        let ws = cx.entity();
        canvas(|b, _, _| b, move |_, b, window, _| {
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture { return }
                if ev.touch_phase == TouchPhase::Started {
                    if !b.contains(&ev.position) { return }
                    // Android's gesture navigation keeps the screen's edges for its back swipe
                    let edge = window.insets().gestures;
                    if page && (f32::from(ev.position.x) < f32::from(edge.left) || f32::from(ev.position.x) > f32::from(b.right() - edge.right)) { return }
                }
                if ws.update(cx, |w, cx| w.drawer_pan(ev, page, window, cx)) { cx.stop_propagation(); }
            });
        }).absolute().inset_0().into_any_element()
    }

    /// A touch pan over the list, before the column scrolls: a sideways one pulls
    /// the row under it over its actions. Returns whether it was the row's.
    /// `row`: the row the pan started on and its width (None: not on a row); `drawer`: the sidebar's rows.
    fn phone_pan(&mut self, ev: &ScrollEvent, row: Option<(String, f32)>, drawer: bool, cx: &mut Context<Self>) -> bool {
        if ev.source != ScrollSource::Touch { return false }
        let d = ev.delta.pixel_delta(px(20.));
        let (dx, dy) = (f32::from(d.x), f32::from(d.y));
        match ev.touch_phase {
            TouchPhase::Started => {
                self.phone.snap = None;
                // A pan anywhere else puts an open row back.
                if self.phone.swipe.as_ref().is_some_and(|s| Some(&s.id) != row.as_ref().map(|r| &r.0)) { self.close_swipe(cx); }
                if dx.abs() <= dy.abs() { return false }
                let Some((id, width)) = row else { return false };
                if self.batch.is_some() || self.rename.is_some() || !self.entries.iter().any(|e| e.id == id && !self.phone_actions(e).is_empty()) { return false }
                let from = self.phone.swipe.as_ref().filter(|s| s.id == id).map_or(0., |s| s.x);
                // Opening only: a row at rest does not follow a finger going right.
                if from == 0. && dx > 0. { return false }
                // Let go past `full` it deletes: most of the way across, and clear of the open actions.
                let n = self.entries.iter().find(|e| e.id == id).map_or(0, |e| self.phone_actions(e).len()) as f32;
                let full = (width * FULL).max(n * if drawer { DRAWER_ACTION_W } else { ACTION_W } + 48.);
                // A quick flick may be this one step and the lifting: its speed is taken from it (about two frames).
                self.phone.swipe = Some(Swipe { id, x: (from - dx).clamp(0., width), drag: true, settle: None, drawer, width, full, vel: dx / 0.03, last: Instant::now() });
                cx.notify();
                true
            }
            TouchPhase::Moved => {
                let Some(s) = self.phone.swipe.as_mut().filter(|s| s.drag && s.drawer == drawer) else { return self.phone.swipe.as_ref().is_some_and(|s| s.drawer == drawer) && dx.abs() > dy.abs() };
                let was = s.x;
                let dt = s.last.elapsed().as_secs_f32().max(0.004);
                s.vel = 0.6 * (dx / dt) + 0.4 * s.vel;
                s.last = Instant::now();
                s.x = (s.x - dx).clamp(0., s.width);
                // Past this the release deletes: a tick as the finger crosses it, either way.
                let full = s.full;
                if (was > full) != (s.x > full) { haptic(Haptic::Light); }
                cx.notify();
                true
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(s) = self.phone.swipe.as_mut().filter(|s| s.drag && s.drawer == drawer) else { return false };
                s.drag = false;
                // The finger's last step comes with its lifting; one that stopped first flung nothing.
                s.x = (s.x - dx).clamp(0., s.width);
                let vel = if s.last.elapsed().as_secs_f32() > 0.1 { 0. } else { s.vel };
                let (id, full) = (s.id.clone(), s.full);
                let actions = self.entries.iter().find(|e| e.id == id).map(|e| self.phone_actions(e)).unwrap_or(&[]);
                let open = actions.len() as f32 * if drawer { DRAWER_ACTION_W } else { ACTION_W };
                let s = self.phone.swipe.as_mut().unwrap();
                // Pulled most of the way across: the last action (删除), as a full swipe does on iOS.
                if s.x > full && actions.last() == Some(&Action::Delete) {
                    s.settle = Some((Instant::now(), s.x, 0.));
                    self.phone_act(&id, Action::Delete, cx);
                } else {
                    s.settle = Some((Instant::now(), s.x, if stays_open(s.x, vel, open) { open } else { 0. }));
                }
                cx.notify();
                true
            }
        }
    }

    fn phone_act(&mut self, id: &str, a: Action, cx: &mut Context<Self>) {
        self.close_swipe(cx);
        let doc = self.note_or(id);
        match a {
            Action::Pin => self.toggle_pin(&doc, cx),
            Action::Delete => self.ask_delete(id, cx),
        }
    }

    /// A long press on a row: it lifts over its menu; moving on, the finger carries it. Returns whether the press was a row's.
    fn phone_hold(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        if self.batch.is_some() { return false }
        let Some(id) = self.row_at(at) else { return false };
        let Some(e) = self.entries.iter().find(|e| e.id == id).cloned() else { return false };
        self.close_swipe(cx);
        haptic(Haptic::Medium);
        // Rows with menus of their own (a top-level folder, a file outside the library): that menu, at the finger.
        if crate::shared_store::top_of_row(&e.id).is_some() || e.meta.local() {
            self.row_menu = Some(RowMenu { id, pos: at, corner: Anchor::TopLeft, sub: false, batch: false, from: None });
        } else {
            // The finger moving on carries the row, as a card's (`folder_card.rs`).
            self.phone.held = Some(Held { id, since: Instant::now(), press: Some(at), card: true });
        }
        cx.notify();
        true
    }

    /// A long press on a drawer row: its menu, as on a list's row. The finger still
    /// down and moving carries the row instead (`held_moved`).
    pub(crate) fn hold_drawer_row(&mut self, id: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.close_swipe(cx);
        haptic(Haptic::Medium);
        self.row_menu = None;
        self.phone.held = Some(Held { id: id.to_string(), since: Instant::now(), press: Some(at), card: false });
        cx.notify();
    }

    /// The same for a document's card on a phone's page.
    /// `at`: where the finger is, to carry the card when it moves on (None: the menu only).
    pub(crate) fn hold_card(&mut self, id: &str, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        haptic(Haptic::Medium);
        self.row_menu = None;
        self.phone.held = Some(Held { id: id.to_string(), since: Instant::now(), press: at, card: true });
        cx.notify();
    }

    /// A phone's page was drawn last frame: its cards' long presses are menus first.
    pub(crate) fn phone_paged(&self) -> bool { self.phone.paged }

    /// The rest of a long press that opened a menu with the finger still down.
    fn held_follow(&mut self, ev: &LongPressEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.phone.held.as_ref().is_some_and(|h| h.card) { return self.on_row_long_press(ev, window, cx) }
        if let Ok(id) = self.held_moved(ev, cx) { self.lift_card(&id, ev.position, cx); }
    }

    /// A phone's cards, two to a row. Only the rows in or beside the window are built; the
    /// rest keep their room.
    fn phone_cards(&mut self, entries: &[Entry], y: f32, view_h: f32, window: &mut Window, cx: &mut Context<Self>) -> (Div, f32) {
        const COLS: usize = 2;
        let vw = f32::from(window.viewport_size().width);
        let mixed = entries.iter().any(|e| e.meta.folder.is_some() && e.note.is_none());
        let gap = if mixed { 20. } else { 14. };
        let col_w = (vw - 32. - gap * (COLS - 1) as f32) / COLS as f32;
        let doc_h = (col_w * 1.2).round();
        // a folder's card is a document's size, its tab inside it (`folder_page.rs`)
        let card_h = doc_h;
        let row_h = card_h + gap;
        let rows = entries.len().div_ceil(COLS);
        let first = (((y - SEARCH_H - TITLE_H - 8.) / row_h).floor() as isize - 1).max(0) as usize;
        let last = (first + (view_h / row_h).ceil() as usize + 2).min(rows);
        self.folder_page.thumb_deferred.set(true);
        let mut grid = div().relative().flex_none().pt(px(8.)).px(px(16.)).child(div().h(px(first as f32 * row_h)));
        for row in first..last {
            let mut line = div().h(px(row_h)).pb(px(gap)).flex().gap(px(gap));
            for e in &entries[row * COLS..((row + 1) * COLS).min(entries.len())] {
                let cell = div().relative().w(px(col_w)).h(px(card_h)).flex_none();
                line = line.child(if e.meta.folder.is_some() && e.note.is_none() {
                    // its long press: the menu, then the finger moving on carries it (`folder_card.rs`)
                    cell.child(self.render_folder_card(e, col_w, card_h, window, cx))
                } else {
                    cell.child(self.render_doc_card(e, doc_h, cx))
                });
            }
            grid = grid.child(line);
        }
        self.folder_page.thumb_deferred.set(false);
        (grid.child(div().h(px((rows - last) as f32 * row_h))), 8. + rows as f32 * row_h)
    }

    /// The rest of that long press. `Some(id)`: the finger has moved off, the menu is gone
    /// and the row is to be picked up; otherwise whether the press is still the menu's.
    pub(crate) fn held_moved(&mut self, ev: &LongPressEvent, cx: &mut Context<Self>) -> Result<String, bool> {
        let Some(h) = self.phone.held.as_mut() else { return Err(false) };
        let Some(at) = h.press else { return Err(false) };
        match ev.phase {
            TouchPhase::Moved => {
                let d = ev.position - at;
                if f32::from(d.x).hypot(f32::from(d.y)) < 10. { return Err(true) }
                let id = self.phone.held.take().unwrap().id;
                cx.notify();
                Ok(id)
            }
            TouchPhase::Started => Err(true),
            // Let go where it was pressed: the menu stays.
            TouchPhase::Ended | TouchPhase::Cancelled => { h.press = None; Err(true) }
        }
    }

    /// A drawer row's sideways pan (the row's own listener: the tree has no one column of rows).
    pub(crate) fn drawer_row_swipe(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let (id, ws) = (id.to_string(), cx.entity());
        canvas(|b, window, _| (window.insert_hitbox(b, HitboxBehavior::Normal), b), move |_, (hitbox, b), window, _| {
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture { return }
                let on = hitbox.is_hovered(window);
                let taken = ws.update(cx, |w, cx| match ev.touch_phase {
                    TouchPhase::Started if on => w.phone_pan(ev, Some((id.clone(), f32::from(b.size.width))), true, cx),
                    TouchPhase::Started => false,
                    _ if w.phone.swipe.as_ref().is_some_and(|s| s.drawer && s.id == id) => w.phone_pan(ev, None, true, cx),
                    _ => false,
                });
                if taken { cx.stop_propagation(); }
            });
        }).absolute().inset_0().into_any_element()
    }

    /// How far a row is pulled over its actions.
    /// `drawer`: the drawer's row of `id`, else the list's (the two show the same page).
    pub(crate) fn swiped(&self, id: &str, drawer: bool) -> f32 { self.phone.swipe.as_ref().filter(|s| s.id == id && s.drawer == drawer).map_or(0., |s| s.x) }

    /// Each frame: a let-go row settles; the drawer's goes with the drawer.
    pub(crate) fn phone_tick(&mut self, window: &mut Window) {
        sheet_tick();
        self.phone.paged = false;
        if let Some(d) = self.phone.drawer.as_mut() && let Some(a) = d.settle {
            let (x, moving) = settle(a);
            d.x = x;
            if moving { window.request_animation_frame(); } else {
                if a.2 == 0. { self.sidebar_open = false; }
                self.phone.drawer = None;
            }
        }
        // The drawer's row goes with the drawer; a list's, when the drawer comes over it.
        if self.phone.swipe.as_ref().is_some_and(|s| s.drawer != self.sidebar_open) { self.phone.swipe = None; }
        let Some(s) = self.phone.swipe.as_mut() else { return };
        if let Some(a) = s.settle {
            let (x, moving) = settle(a);
            s.x = x;
            if moving { window.request_animation_frame(); } else { s.settle = None; if x == 0. { self.phone.swipe = None; } }
        }
    }

    /// The actions behind a pulled row: `x` wide at its right end.
    pub(crate) fn swipe_strip(&self, e: &Entry, x: f32, cx: &mut Context<Self>) -> Div {
        let actions = self.phone_actions(e);
        let full = self.phone.swipe.as_ref().map_or(f32::MAX, |s| s.full);
        let full = x > full && actions.last() == Some(&Action::Delete);
        let mut strip = div().absolute().top_0().bottom_0().right_0().w(px(x)).flex().overflow_hidden();
        for a in actions {
            let (glyph, label, bg) = match a {
                Action::Pin => (if e.meta.pinned { "pin-off" } else { "pin" }, if e.meta.pinned { tr("取消置顶", "Unpin") } else { tr("置顶", "Pin") }, Theme::pinned()),
                Action::Delete => ("bin", tr("删除", "Delete"), Theme::danger()),
            };
            let (id, a) = (e.id.clone(), *a);
            // A full swipe: 删除 alone, across the row.
            if full && a != Action::Delete { continue }
            strip = strip.child(div().id(SharedString::from(format!("phone-act-{label}-{}", e.id))).flex_1().min_w_0().h_full().overflow_hidden().bg(bg).occlude()
                .flex().flex_col().items_center().justify_center().gap(px(3.))
                // glyphs alone (the label names it for scripts)
                .child(icon(glyph, 22., white()).flex_none())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |w, _, _, cx| { cx.stop_propagation(); w.phone_act(&id, a, cx) })));
        }
        strip
    }

    /// The listeners a list hangs on its column: sideways pans and long presses, taken before the rows see them.
    fn phone_gestures(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ws = cx.entity();
        canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), move |_, hitbox, window, _| {
            let (w1, h1) = (ws.clone(), hitbox.clone());
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture { return }
                if ev.touch_phase == TouchPhase::Started && !h1.is_hovered(window) { return }
                let vw = f32::from(window.viewport_size().width);
                if w1.update(cx, |w, cx| { let row = w.row_at(ev.position).map(|id| (id, vw)); w.phone_pan(ev, row, false, cx) }) { cx.stop_propagation(); }
            });
            window.on_mouse_event(move |ev: &LongPressEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || ev.phase != TouchPhase::Started || !hitbox.is_hovered(window) { return }
                if ws.update(cx, |w, cx| w.phone_hold(ev.position, cx)) { window.prevent_default(); cx.stop_propagation(); }
            });
        }).absolute().inset_0()
    }

    fn phone_row(&self, e: &Entry, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let folder = e.meta.folder.is_some() && e.note.is_none();
        let x = self.swiped(&e.id, false);
        // The title alone on the row's left; what tells rows apart (a folder's count, a page's date)
        // at its right end, small and faint, before a folder's › (#643; the group's 「列表辅助信息影响阅读」).
        let aux = if folder {
            let n = self.entries.iter().filter(|c| c.meta.parent.as_deref() == Some(e.id.as_str())).count();
            crate::localized_count!(n, "{} 项", "{} item", "{} items", n)
        } else { crate::ui::format_visit(if e.meta.modified > 0 { e.meta.modified } else { e.meta.created }) };
        let (id, rec, key) = (e.id.clone(), self.phone.rows.clone(), e.id.clone());
        // Carried away: its place an empty row, as on a folder page's list.
        if self.card_dragging(&e.id) {
            return div().relative().h(px(row_h())).flex_none().bg(Theme::fill_hover()).child(self.record_card(&e.id))
                .child(canvas(move |b, _, _| { rec.borrow_mut().insert(key.clone(), b); }, |_, _, _, _| {}).absolute().inset_0()).into_any_element();
        }
        let over = self.card_drop_over(&e.id);
        let open = self.phone.swipe.is_some();
        // Pulled, the row gives up its right end to the actions, its date or count moving left with it.
        let face = div().id(SharedString::from(format!("phone-row-{}", e.id))).relative().mr(px(x)).h(px(row_h())).pl(px(16.)).flex().items_center()
            .bg(if over { Theme::sidebar_drop() } else { Theme::bg_body() }).active(|s| s.bg(Theme::fill_hover()))
            .child(crate::folder_page::entry_icon(e))
            .child(div().flex_1().min_w_0().h_full().pr(px(12.)).flex().items_center().when(!last, |d| d.border_b_1().border_color(list_line()))
                .child(div().flex_1().min_w_0().text_size(px(text(17.))).line_height(px(text(22.))).text_color(Theme::text()).truncate().child(ui_text(display_title(&e.title))))
                .when(e.meta.pinned, |d| d.child(icon("pin-filled", 14., Theme::pinned()).ml(px(8.)).flex_none()))
                .child(div().ml(px(8.)).flex_none().text_size(px(text(13.))).line_height(px(text(18.))).text_color(Theme::text_placeholder()).child(aux))
                .when(folder, |d| d.child(icon("chevron-right", 16., color::muted_foreground()).ml(px(6.)).flex_none())))
            // An open row's tap closes it; otherwise it opens the page.
            .on_click(cx.listener(move |w, _, window, cx| if open { w.close_swipe(cx) } else { w.open(&id, window, cx) }));
        let mut row = div().relative().h(px(row_h())).flex_none().overflow_hidden()
            .child(canvas(move |b, _, _| { rec.borrow_mut().insert(key.clone(), b); }, |_, _, _, _| {}).absolute().inset_0())
            // a carried card or row is aimed at this (and flies back here)
            .child(self.record_card(&e.id));
        if x > 0. { row = row.child(self.swipe_strip(e, x, cx)); }
        row.child(face).into_any_element()
    }

    /// The bar: `lead` at the left, the title centred once the large one has scrolled
    /// under it (`shown` 0 to 1), `trail` at the right.
    fn phone_bar(&self, lead: AnyElement, title: String, shown: f32, trail: Vec<AnyElement>, window: &Window) -> Div {
        let vw = f32::from(window.viewport_size().width);
        div().relative().h(px(BAR_H)).flex_none().flex().items_center().pl(px(crate::sidebar::TOUCH_BUTTON_X)).pr(px(crate::ui::header_right_inset()))
            .child(div().absolute().top_0().bottom_0().left(px(96.)).w(px(vw - 192.)).flex().items_center().justify_center().opacity(shown)
                .child(div().truncate().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(Theme::text()).child(ui_text(title))))
            .child(lead).child(div().flex_1()).children(trail)
            // The hairline under the bar once the list runs beneath it.
            .child(div().absolute().left_0().right_0().bottom_0().h(px(0.5)).bg(list_line()).opacity(shown))
    }

    /// A folder's page: the bar, then the column (search, large title, cards or rows) and 新建.
    pub(crate) fn render_phone_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let insets = window.insets();
        let (top, bottom) = (f32::from(insets.safe_area.top), f32::from(insets.safe_area.bottom));
        let vh = f32::from(window.viewport_size().height);
        let fid = self.folder_current.clone().unwrap_or_default();
        let title = self.entries.iter().find(|e| e.id == fid).map(|e| display_title(&e.title)).unwrap_or_else(|| tr("文件夹", "Folder").to_string());
        let entries = self.level_entries(Some(&fid));
        // A top-level folder's page puts its pinned pages first, wherever in it they live, in the
        // drawer's 置顶 order (#645: they showed only in the drawer).
        let entries: Rc<Vec<Entry>> = if self.at_root(&crate::phone_nav::Place::Folder(fid.clone())) {
            let pins: Vec<Entry> = fdl_core::pins::sorted(self.entries.iter()).into_iter()
                .filter(|e| e.id != fid && (e.meta.parent.as_deref() == Some(fid.as_str()) || self.ancestors(&e.id).iter().any(|a| a.id == fid))).cloned().collect();
            if pins.is_empty() { entries } else {
                let first: std::collections::HashSet<String> = pins.iter().map(|e| e.id.clone()).collect();
                Rc::new(pins.into_iter().chain(entries.iter().filter(|e| !first.contains(&e.id)).cloned()).collect())
            }
        } else { entries };
        let scroll = self.phone_scroll_handle();
        // A page newly shown starts under its search field, as a pushed list does on iOS.
        if self.phone.shown.as_ref() != Some(&fid) {
            self.phone.shown = Some(fid.clone());
            scroll.set_offset(point(px(0.), px(-SEARCH_H)));
            self.phone.snap = None;
            self.phone.swipe = None;
        }
        if let Some(a) = self.phone.snap {
            let (y, moving) = settle(a);
            scroll.set_offset(point(px(0.), px(-y)));
            if moving { window.request_animation_frame(); } else { self.phone.snap = None; }
        }
        let y = -f32::from(scroll.offset().y);
        // The bar takes the title over as the large one's baseline passes under it.
        let shown = ((y - SEARCH_H - 28.) / 10.).clamp(0., 1.);
        self.phone.rows.borrow_mut().clear();
        let snap_scroll = scroll.clone();
        let mut column = div().id("phone-page-rows").relative().flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll)
            // The bar's title and the field's snap follow the column.
            .on_scroll(cx.listener(move |w, ev: &ScrollEvent, _, cx| {
                if ev.source == ScrollSource::Touch && matches!(ev.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    // Left half-open, the search field settles open or shut.
                    let y = -f32::from(snap_scroll.offset().y);
                    if y > 0. && y < SEARCH_H { w.phone.snap = Some((Instant::now(), y, if y < SEARCH_H / 2. { 0. } else { SEARCH_H })); }
                }
                cx.notify();
            }))
            .child(div().h(px(SEARCH_H)).flex_none().px(px(16.))
                .child(div().id("phone-search").h(px(36.)).px(px(8.)).flex().items_center().gap(px(6.)).rounded(px(crate::design::R)).bg(color::muted()).active(|s| s.opacity(0.6))
                    .child(icon("search", 17., color::muted_foreground()).flex_none())
                    .child(div().text_size(px(17.)).text_color(color::muted_foreground()).child(tr("搜索", "Search")))
                    .on_click(cx.listener(|w, _, window, cx| w.open_search(window, cx)))))
            .child(div().h(px(TITLE_H)).flex_none().px(px(16.)).text_size(px(34.)).line_height(px(41.)).font_weight(FontWeight::BOLD).text_color(color::foreground()).truncate()
                .child(ui_text(title.clone())));
        // Its folder still coming down (a first download): skeleton cards after what is here, not 还是空的.
        let downloading = self.first_downloading(&fid, cx);
        if entries.is_empty() && !downloading {
            column = column.child(div().h(px(vh - top - BAR_H - SEARCH_H - TITLE_H - 80.)).flex().child(crate::trash::empty_state("illus/empty-list.svg", tr("这个文件夹还是空的", "This folder is empty"))));
        }
        let n = entries.len();
        self.phone.paged = true;
        let (rows, rows_h) = if self.phone_list() {
            let mut rows = div().relative().flex_none().child(self.phone_gestures(cx));
            for (i, e) in entries.iter().enumerate() { rows = rows.child(self.phone_row(e, i + 1 == n, cx)); }
            (rows, n as f32 * row_h())
        } else { self.phone_cards(&entries, y, vh - top - BAR_H, window, cx) };
        // The previews those cards asked for are built between frames.
        self.pump_thumbs(cx);
        // as `phone_cards` lays its cards out: two columns, their gap
        let (rows, rows_h) = if downloading {
            let vw = f32::from(window.viewport_size().width);
            let col_w = (vw - 32. - 20.) / 2.;
            let card_h = (col_w * 1.2).round();
            let count = if n == 0 { 6 } else { 2 };
            let skel = self.skeleton_cards(count, n, 2, col_w, card_h, 20., window);
            (div().flex_none().child(rows).child(div().pt(px(if n == 0 { 8. } else { 0. })).px(px(16.)).child(skel)), rows_h + (count / 2) as f32 * (card_h + 20.) + 8.)
        } else { (rows, rows_h) };
        // Tall enough to scroll the search field away however short the list; clear of 新建 and the home indicator.
        let fill = (vh - top - BAR_H - TITLE_H - rows_h).max(FAB + 32. + bottom);
        column = column.child(rows).child(div().h(px(fill)).flex_none());
        // A top-level folder's page is the root: the drawer's button where 「‹」 would be.
        let lead = match self.back_button(cx) {
            Some(back) if !self.at_root(&crate::phone_nav::Place::Folder(fid.clone())) => back,
            _ => crate::design::Button::ghost("open-sidebar").icon(crate::sidebar::toggle_glyph(false))
                .on_click(cx.listener(|w, _, window, cx| w.slide_drawer(true, window, cx))).into_any_element(),
        };
        let trail = self.phone_bar_buttons(&fid, cx);
        // A top-level folder's page: a pan right anywhere under the bar pulls the drawer out.
        let pull = self.at_root(&crate::phone_nav::Place::Folder(fid.clone())).then(|| self.drawer_gesture(true, cx));
        let parent = Some(fid);
        let fab = div().id("phone-new").absolute().right(px(20.)).bottom(px(bottom.max(12.) + 12.)).size(px(FAB)).rounded_full()
            .bg(color::primary()).shadow(crate::design::shadow::popover()).flex().items_center().justify_center().active(|s| s.opacity(0.7))
            .child(icon("plus", 26., color::primary_foreground()))
            .child(self.folder_page.track("phone-new"))
            // One tap: what to make (文档, Markdown, 数据表, 画板, 文件夹, then 导入), as a folder's "+" asks on the desktop.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |w, ev: &ClickEvent, window, cx| {
                haptic(Haptic::Light);
                let pos = w.folder_page.anchor("phone-new").map_or(ev.position(), |b| point(b.right(), b.top() - px(8.)));
                w.set_create_menu(if w.create_menu.is_some() { None } else { Some((parent.clone(), pos, "phone-new".into())) }, window, cx);
            }));
        div().relative().flex_1().min_w_0().h_full().flex().flex_col()
            .child(self.phone_bar(lead, title, shown, trail, window))
            // first, so its listener hears a pan before the rows' and the column's do
            .child(div().relative().flex_1().min_h_0().flex().flex_col().children(pull).child(column))
            // Under the open drawer 新建 would straddle its edge, and under a dialog's scrim it sat by
            // the card's edge as if part of it: it goes until they close.
            .when(!self.sidebar_open && !self.scrim_open(), |d| d.child(fab))
            .into_any_element()
    }

    /// The bar's right end, a folder page header's without its "+" (新建 is under the thumb):
    /// 显示 (view and sort), 搜索, and the folder's "…" (批量管理 first).
    fn phone_bar_buttons(&self, folder: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use crate::folder_page::header::TB_MORE;
        let view_open = self.folder_page.view_menu;
        let display = crate::design::Button::ghost("page-view").icon(if self.phone_list() { "view-list" } else { "view-grid" }).relative().selected(view_open)
            .child(self.folder_page.track("page-view"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |w, _, _, cx| { cx.stop_propagation(); w.folder_page.view_menu = !view_open; cx.notify(); }));
        let search = crate::design::Button::ghost("tb-search").icon("search")
            .on_click(cx.listener(|w, _, window, cx| w.open_search(window, cx)));
        let (id, open) = (folder.to_string(), self.row_menu.as_ref().is_some_and(|m| m.from.as_deref() == Some(TB_MORE)));
        let more = crate::design::Button::ghost("tb-more").icon("ellipsis").relative().selected(open).child(self.folder_page.track("tb-more"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |w, _, _, cx| {
                cx.stop_propagation();
                let Some(b) = w.folder_page.anchor("tb-more") else { return };
                let (pos, corner) = crate::design::hang(b, crate::design::Align::End, None);
                w.row_menu = (!open).then(|| RowMenu { id: id.clone(), pos, corner, sub: false, batch: false, from: Some(TB_MORE.into()) });
                cx.notify();
            }));
        vec![display.into_any_element(), search.into_any_element(), more.into_any_element()]
    }

    /// A dialog over the page (its scrim): 恢复码, 登录, 确认, 移动, 导出, 导入, 文档信息, 头像, 搜索.
    fn scrim_open(&self) -> bool {
        self.e2ee_recover.is_some() || self.email_login.is_some() || self.confirm.is_some() || self.move_dlg.is_some()
            || self.export_md.is_some() || self.import_apps.is_some() || self.doc_info.is_some() || self.avatar_crop.is_some() || self.search_open
    }

    /// The long-pressed row over a dimmed page: the page's first screen in
    /// miniature (a folder: its row), and its menu underneath.
    pub(crate) fn render_phone_held(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let held = self.phone.held.as_ref()?;
        // A drawer row's press, the finger still down: its movement is the row's (`sidebar_drag.rs`).
        let follow = held.press.is_some().then(|| { let ws = cx.entity(); canvas(|_, _, _| {}, move |_, _, window, _| {
            window.on_mouse_event(move |ev: &LongPressEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && ev.phase != TouchPhase::Started { ws.update(cx, |w, cx| w.held_follow(ev, window, cx)); }
            });
        }).absolute().size_0() });
        let Some(e) = self.entries.iter().find(|e| e.id == held.id).cloned() else { self.phone.held = None; return None };
        let t = if system().reduce_motion { 1. } else { (held.since.elapsed().as_secs_f32() / SETTLE.as_secs_f32()).min(1.) };
        if t < 1. { window.request_animation_frame(); }
        let a = ease(t);
        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        let insets = window.insets();
        let (top, bottom) = (f32::from(insets.safe_area.top), f32::from(insets.safe_area.bottom));
        let folder = e.meta.folder.is_some() && e.note.is_none();
        let doc = self.note_or(&e.id);
        let pinned = self.entries.iter().find(|x| x.id == doc).is_some_and(|x| x.meta.pinned);
        let item = |id: &'static str, glyph: &'static str, label: &'static str| MenuItem::new(id).icon(glyph).label(label);
        let done = |f: fn(&mut Workspace, &str, &mut Window, &mut Context<Workspace>), id: &str| {
            let id = id.to_string();
            cx.listener(move |w: &mut Workspace, _: &ClickEvent, window, cx| { w.phone.held = None; f(w, &id, window, cx); cx.notify(); })
        };
        let mut rows: Vec<AnyElement> = vec![];
        rows.push(item("ph-pin", if pinned { "pin-off" } else { "pin" }, if pinned { crate::l10n::text("从“置顶”移除") } else { crate::l10n::text("添加到“置顶”") })
            .on_click(done(|w, id, _, cx| w.toggle_pin(id, cx), &doc)).into_any_element());
        rows.push(self.lock_row("ph-lock", &e.id, cx).into_any_element());
        rows.push(MenuSeparator::new().into_any_element());
        if !folder {
            rows.push(item("ph-copy", "copy", crate::l10n::text("创建副本")).on_click(done(|w, id, window, cx| w.duplicate_doc(id, window, cx), &doc)).into_any_element());
        }
        if self.can_save_as_template(&e.id) {
            rows.push(item("ph-template", "template", crate::l10n::tr("存为模板", "Save as Template")).on_click(done(|w, id, _, cx| w.save_as_template(id, cx), &e.id)).into_any_element());
        }
        rows.push(item("ph-move", "folder-input", crate::l10n::text("移动到")).on_click(done(|w, id, window, cx| w.open_move(vec![id.to_string()], window, cx), &e.id)).into_any_element());
        rows.push(item("ph-rename", "pen-line", crate::l10n::text("重命名")).on_click(done(|w, id, window, cx| w.start_rename(id, window, cx), &e.id)).into_any_element());
        // 文件夹级排序, as a folder's row menu has it
        if folder { rows.push(item("ph-sort", "sort-down", crate::l10n::text("排序")).on_click(done(|w, id, _, cx| w.open_folder_sort(id, cx), &e.id)).into_any_element()); }
        rows.push(MenuSeparator::new().into_any_element());
        rows.push(item("ph-del", "bin", crate::l10n::text("删除")).destructive(true).on_click(done(|w, id, _, cx| w.ask_delete(id, cx), &e.id)).into_any_element());
        let menu_h = rows.len() as f32 * crate::design::T.tool_h + 16.;
        let menu = div().id("phone-held-menu").w(px(250.)).py(px(6.)).px(px(6.)).rounded(px(14.)).bg(color::popover()).shadow(crate::design::shadow::popover()).occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).children(rows);
        // The preview takes what the menu leaves, up to a card 5:6 at most of the width.
        let room = vh - top - bottom - menu_h - 12. - 32.;
        let open = e.id.clone();
        let preview = if folder {
            let n = self.entries.iter().filter(|c| c.meta.parent.as_deref() == Some(e.id.as_str())).count();
            div().id("phone-held-preview").w(px(vw - 32.)).h(px(row_h() + 12.)).px(px(16.)).flex().items_center().rounded(px(14.)).bg(Theme::bg_body()).shadow(crate::design::shadow::popover())
                .child(crate::folder_page::entry_icon(&e))
                .child(div().flex_1().min_w_0()
                    .child(div().text_size(px(text(17.))).line_height(px(text(22.))).text_color(Theme::text()).truncate().child(ui_text(display_title(&e.title))))
                    .child(div().text_size(px(text(13.))).line_height(px(text(18.))).text_color(Theme::text_caption()).child(crate::localized_count!(n, "{} 项", "{} item", "{} items", n))))
        } else {
            let w = (vw - 96.).min(300.);
            let h = (w * 1.2).min(room).max(120.);
            div().id("phone-held-preview").w(px(w)).h(px(h)).rounded(px(18.)).overflow_hidden().bg(Theme::bg_body()).shadow(crate::design::shadow::popover())
                .child(self.thumb_page(&e, 18.))
        }.occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |w, _, window, cx| { w.phone.held = None; w.open(&open, window, cx); }));
        Some(deferred(anchored().position(point(px(0.), px(0.))).child(
            div().id("phone-held").relative().w(px(vw)).h(px(vh)).pt(px(top + 16.)).pb(px(bottom + 16.)).px(px(16.)).flex().flex_col().justify_center().gap(px(12.)).opacity(a)
                .child(div().id("phone-held-scrim").absolute().inset_0().bg(black().opacity(0.28)).occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|w, _, _, cx| { cx.stop_propagation(); w.phone.held = None; cx.notify(); })))
                .children(follow).child(preview).child(menu))).with_priority(2).into_any_element())
    }

    pub(crate) fn phone_pages(&self, window: &Window) -> bool {
        self.phone(window) && self.batch.is_none()
    }
}

impl Workspace {
    /// A tap on the status bar: the list or the document goes back to its top.
    pub(crate) fn scroll_to_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.view {
            crate::shell::View::Doc => if let Some(e) = self.editor.clone() { e.update(cx, |e, cx| { e.list.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) }); cx.notify(); }) },
            crate::shell::View::Folder if self.phone_pages(window) => {
                let scroll = self.phone_scroll_handle();
                let y = -f32::from(scroll.offset().y);
                // To the large title; from there, on to the search field.
                self.phone.snap = Some((Instant::now(), y, if y > SEARCH_H { SEARCH_H } else { 0. }));
            }
            _ => {}
        }
        cx.notify();
    }
}
