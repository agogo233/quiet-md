//! A phone's folder pages, laid out as an iOS list app lays them out (备忘录,
//! 文件): one 44pt bar (the drawer's button or 「‹」, then 显示 · 搜索 · … as a
//! folder page's header has them) over one scrolling column — a search field
//! that hides under the bar until the list is pulled down, a large title that
//! the bar takes over once it scrolls away, then the cards or rows. A row
//! swipes left for 置顶 / 删除, a long press lifts it over a menu with the
//! page's preview, and 新建 floats at the bottom right, under the thumb.
//!
//! Only `theme::compact` panes come here; every other window draws folder
//! pages as before (`folders.rs`, `folder_page.rs`).

 
use gpui::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use web_time::Instant;

/// The bar's height (UINavigationBar's).
pub(crate) const BAR_H: f32 = 44.;
/// The search field's slot at the top of the column: 36pt and 8 under it.
pub(crate) const SEARCH_H: f32 = 44.;
/// The large title's slot: 34pt bold on a 41pt line, 8 under it.
pub(crate) const TITLE_H: f32 = 49.;
/// A list row: one line, as a single-line UITableView cell or Material list item (48pt at the default size).
const ROW_H: f32 = 48.;
/// A row at the reader's Dynamic Type size: its line grows, its padding does not.
pub(crate) fn row_h() -> f32 { ROW_H - 22. + text(22.) }
/// One swipe action's width: a glyph alone, as iOS Mail's (the row's icon and date stay in sight).
pub(crate) const ACTION_W: f32 = 60.;
/// The same in the drawer, whose rows are shorter.
pub(crate) const DRAWER_ACTION_W: f32 = 52.;
/// A row pulled past this share of its width deletes when let go.
pub(crate) const FULL: f32 = 0.6;
/// A settling swipe, the search field snapping, a menu fading in.
pub(crate) const SETTLE: Duration = Duration::from_millis(220);
pub(crate) const FAB: f32 = 56.;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Action { Pin, Delete }

/// A row pulled left over its actions.
pub(crate) struct Swipe {
    pub(crate) id: String,
    /// How far the row is pulled, in points.
    pub(crate) x: f32,
    /// The finger is on it.
    pub(crate) drag: bool,
    /// After the finger lifts: (since, from, to).
    pub(crate) settle: Option<(Instant, f32, f32)>,
    /// The row is the drawer's (it goes with the drawer), and its width there.
    pub(crate) drawer: bool,
    pub(crate) width: f32,
    /// Let go past this, the row is deleted.
    pub(crate) full: f32,
    /// Points a second across, rightward positive, smoothed; and when it was last moved.
    pub(crate) vel: f32,
    pub(crate) last: Instant,
}

/// A long-pressed row, lifted over its menu.
pub(crate) struct Held {
    pub(crate) id: String,
    pub(crate) since: Instant,
    /// A drawer row's, a card's or a list row's press, the finger still down: moving it carries
    /// the drawer row (`sidebar_drag.rs`) or the card or row (`folder_card.rs`) instead.
    pub(crate) press: Option<Point<Pixels>>,
    pub(crate) card: bool,
}

#[derive(Default)]
pub struct Phone {
    pub(crate) scroll: ScrollHandle,
    /// The page the column last showed: a new one starts with its search field tucked away.
    pub(crate) shown: Option<String>,
    /// The search field snapping open or shut once the finger lifts: (since, from, to).
    pub(crate) snap: Option<(Instant, f32, f32)>,
    pub(crate) swipe: Option<Swipe>,
    pub(crate) held: Option<Held>,
    /// Each row's bounds, by entry, as last painted.
    pub(crate) rows: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    /// A phone's page was drawn in the last frame.
    pub(crate) paged: bool,
    /// The drawer following a finger, or settling after one let go or ☰ was tapped.
    pub(crate) drawer: Option<DrawerPull>,
}

/// The drawer part-way out: `x` of its width `w` showing (0 shut).
pub(crate) struct DrawerPull {
    pub(crate) x: f32,
    pub(crate) w: f32,
    pub(crate) drag: bool,
    /// Points a second across, rightward positive, smoothed; and when it was last moved.
    pub(crate) vel: f32,
    pub(crate) last: Instant,
    /// Let go: (since, from, to); at 0 it shuts.
    pub(crate) settle: Option<(Instant, f32, f32)>,
}

/// A let-go drawer faster than this (pt/s) goes the way it was flung, however far out.
pub(crate) const FLING: f32 = 400.;

/// A row let go at `x`, moving at `vel` (pt/s, rightward positive): whether it stays open over its
/// actions, `open` wide. A flick goes the way it was flung, however short (a quick one travels
/// 30 or 40 points and used to fall shut); else a third of the way is enough.
pub(crate) fn stays_open(x: f32, vel: f32, open: f32) -> bool {
    if open <= 0. { return false }
    if vel < -ROW_FLING { x > 0. } else if vel > ROW_FLING { false } else { x > open / 3. }
}
/// A let-go row faster than this (pt/s) was flung.
const ROW_FLING: f32 = 200.;

impl Phone {
    /// Puts away the long-press card, a menu row on it having done its work.
    pub(crate) fn drop_held(&mut self) { self.held = None }
}

pub(crate) fn ease(t: f32) -> f32 { 1. - (1. - t).powi(3) }

/// `(value now, still moving)` of a `(since, from, to)` animation.
pub(crate) fn settle((t0, from, to): (Instant, f32, f32)) -> (f32, bool) {
    // Reduce Motion: there at once.
    if system().reduce_motion { return (to, false) }
    let t = (t0.elapsed().as_secs_f32() / SETTLE.as_secs_f32()).min(1.);
    (from + (to - from) * ease(t), t < 1.)
}

/// A phone's bottom sheet (`settings::phone_sheet`), as `UISheetPresentationController`
/// keeps one: it slides up, its grabber drags it between half the screen and all of
/// it (a sheet as tall as its rows has the one size), and pulled down it goes away.
/// One sheet shows at a time, so one state, on the UI thread.
#[derive(Default)]
struct Sheet {
    id: &'static str,
    /// A tall sheet at its full height rather than half.
    full: bool,
    /// How far the finger (or the slide in and out) has it below its resting place; negative: above.
    pull: f32,
    drag: bool,
    settle: Option<(Instant, f32, f32)>,
    /// Sliding out: closed once it has.
    leaving: bool,
    /// Drawn in the window's last frame (`sheet_tick`): a sheet closed by one of its rows is forgotten.
    drawn: bool,
}

thread_local! { static SHEET: RefCell<Sheet> = RefCell::new(Sheet::default()); }

/// What `phone_sheet` draws this frame.
pub(crate) struct SheetFrame { pub full: bool, pub pull: f32, pub gone: bool }

/// Advances sheet `id` by a frame. `keyboard`: up, which takes a tall sheet to its full height.
pub(crate) fn sheet_frame(id: &'static str, keyboard: bool, window: &Window) -> SheetFrame {
    SHEET.with_borrow_mut(|s| {
        // Newly shown: it slides up from the bottom edge.
        if s.id != id { *s = Sheet { id, pull: 360., settle: Some((Instant::now(), 360., 0.)), ..Default::default() }; }
        s.drawn = true;
        if keyboard && !s.full { s.full = true; }
        let mut gone = false;
        if let Some(a) = s.settle {
            let (v, moving) = settle(a);
            s.pull = v;
            if moving { window.request_animation_frame(); } else { s.settle = None; gone = s.leaving; }
        }
        if gone { *s = Sheet::default(); }
        SheetFrame { full: s.full, pull: s.pull, gone }
    })
}

/// Each frame of the window, before its sheets are drawn: one not drawn last frame is gone.
pub(crate) fn sheet_tick() { SHEET.with_borrow_mut(|s| if !std::mem::take(&mut s.drawn) && !s.id.is_empty() { *s = Sheet::default(); }) }

/// No sheet shows any more (closed some other way): the next one slides in afresh.
pub(crate) fn sheet_closed(id: &'static str) { SHEET.with_borrow_mut(|s| if s.id == id { *s = Sheet::default(); }) }

/// A finger panning the sheet's grabber and title. `tall`: it has the two sizes;
/// `half`: how far below the full height the half one rests; `height`: the sheet's own.
/// Returns whether to redraw.
pub(crate) fn sheet_pan(id: &'static str, ev: &ScrollEvent, tall: bool, half: f32, height: f32) -> bool {
    if ev.source != ScrollSource::Touch { return false }
    let dy = f32::from(ev.delta.pixel_delta(px(20.)).y);
    SHEET.with_borrow_mut(|s| {
        if s.id != id || s.leaving { return false }
        match ev.touch_phase {
            TouchPhase::Started => { s.drag = true; s.settle = None; s.pull += dy; }
            TouchPhase::Moved if s.drag => s.pull += dy,
            TouchPhase::Moved => return false,
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if !std::mem::take(&mut s.drag) { return false }
                let now = Instant::now();
                // Where it rests from here: its other size, away, or back.
                if tall && s.full && s.pull > 60. && s.pull < half + 80. {
                    (s.full, s.pull) = (false, s.pull - half);
                    haptic(Haptic::Selection);
                } else if tall && !s.full && s.pull < -40. {
                    (s.full, s.pull) = (true, s.pull + half);
                    haptic(Haptic::Selection);
                } else if s.pull > 80. {
                    s.leaving = true;
                    s.settle = Some((now, s.pull, height));
                    return true;
                }
                s.settle = Some((now, s.pull, 0.));
            }
        }
        // It stretches a little past its top, no more.
        let floor = if tall && !s.full { -half } else { 0. };
        if s.pull < floor { s.pull = floor - (floor - s.pull).min(24.) * 0.5; }
        true
    })
}

/// The Taptic Engine's vocabulary (`UIFeedbackGenerator`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Haptic {
    /// Something landed or crossed a line: a snap, a threshold, a button.
    Light,
    /// Something was picked up: a long press.
    Medium,
    /// A value ticked over: a switch, a detent.
    Selection,
    /// About to destroy something.
    Warning,
}

/// A tap of the Taptic Engine (Android: the vibrator's haptic feedback); nothing on the desktop.
pub fn haptic(kind: Haptic) {
    #[cfg(target_os = "ios")]
    gpui_platform_ios::ios::haptic(match kind {
        Haptic::Light => gpui_platform_ios::ios::Haptic::Light,
        Haptic::Medium => gpui_platform_ios::ios::Haptic::Medium,
        Haptic::Selection => gpui_platform_ios::ios::Haptic::Selection,
        Haptic::Warning => gpui_platform_ios::ios::Haptic::Warning,
    });
    #[cfg(target_os = "android")]
    gpui_android::haptic(match kind {
        Haptic::Light => gpui_android::Haptic::Light,
        Haptic::Medium => gpui_android::Haptic::Medium,
        Haptic::Selection => gpui_android::Haptic::Selection,
        Haptic::Warning => gpui_android::Haptic::Warning,
    });
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    let _ = kind;
}

/// The system settings an iOS app follows: Dynamic Type, Bold Text, Reduce
/// Motion. Read from UIKit at most once a second (they change while the app
/// is in the background); everywhere else they are at their defaults.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct System { pub text_scale: f32, pub bold: bool, pub reduce_motion: bool }

pub fn system() -> System {
    #[cfg(target_os = "ios")]
    {
        thread_local! { static SEEN: std::cell::Cell<Option<(Instant, System)>> = const { std::cell::Cell::new(None) }; }
        if let Some((at, s)) = SEEN.get() && at.elapsed() < Duration::from_secs(1) { return s }
        // Dynamic Type's accessibility sizes go past 3x; a page of text stays usable up to 2x.
        let s = System { text_scale: gpui_platform_ios::ios::text_scale().clamp(0.8, 2.), bold: gpui_platform_ios::ios::bold_text_enabled(), reduce_motion: gpui_platform_ios::ios::reduce_motion_enabled() };
        if SEEN.replace(Some((Instant::now(), s))).is_some_and(|(_, was)| was != s) { crate::themes::touch(); }
        s
    }
    // Android: the system's font size (Settings › Display › Font size), read at most once a second.
    #[cfg(target_os = "android")]
    {
        thread_local! { static SEEN: std::cell::Cell<Option<(Instant, System)>> = const { std::cell::Cell::new(None) }; }
        if let Some((at, s)) = SEEN.get() && at.elapsed() < Duration::from_secs(1) { return s }
        let s = System { text_scale: gpui_android::font_scale().clamp(0.8, 2.), bold: false, reduce_motion: false };
        if SEEN.replace(Some((Instant::now(), s))).is_some_and(|(_, was)| was != s) { crate::themes::touch(); }
        s
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    System { text_scale: 1., bold: false, reduce_motion: false }
}

/// A text size at the reader's Dynamic Type size (whole points).
pub fn text(size: f32) -> f32 {
    let k = system().text_scale;
    if k == 1. { size } else { (size * k).round() }
}

/// Set by a shake of the device (and by devtools' `shake`): the note undoes its last edit.
pub static SHAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set by a tap on the status bar (and by devtools' `statustap`): the page shown scrolls to its top.
pub static TO_TOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::{stays_open, ACTION_W};

    #[test]
    fn a_row_stays_open_after_a_flick_or_a_third_of_the_way() {
        let open = 2. * ACTION_W;
        // dragged slowly and let go
        assert!(stays_open(45., 0., open) && !stays_open(30., 0., open));
        // flicked left: open however short; flicked back: shut however far out
        assert!(stays_open(20., -600., open) && !stays_open(110., 600., open));
        assert!(!stays_open(0., -600., open), "not pulled at all");
        assert!(!stays_open(80., -600., 0.), "a row with no actions");
    }
}
