//! A phone's navigation, as `UINavigationController` keeps it: a top-level
//! folder's page at the root, a folder's page and a document pushed on top. A pushed page has
//! 「‹ 上一级」 at its top left, named after the page it goes back to, and a
//! swipe from the screen's leading edge takes it back, the page following
//! the finger and the gesture cancellable halfway (the platform decides,
//! `BackGestureEvent`). The pages under it are the ones visited; a page
//! reached some other way (launch, the drawer, search) goes back to the
//! level above it: its folder, up to its top-level folder, which is a root (there
//! is no page above the top-level folders; iOS's `Place::Home` is only the page
//! held while no folder is on the device yet).

 
use std::time::Duration;
use web_time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub enum Place { Folder(String), Doc(String), Home }

/// The pages visited under the one shown, and a back swipe under way.
#[derive(Default)]
pub struct PhoneNav {
    pub(crate) stack: Vec<Place>,
    pub(crate) seen: Option<Place>,
    /// The page shown next is the one gone back to, not a new one.
    pub(crate) popping: bool,
    /// The finger's progress across the screen, 0 to 1.
    pub(crate) swipe: Option<f32>,
    /// After the finger lifts: the page settling, back (`true`) or in place.
    pub(crate) settle: Option<(Instant, f32, bool)>,
    /// The page drawn under a swipe (`render_back_layer`): its own 「‹」 is its own way back.
    pub(crate) under: Option<Place>,
}

/// UINavigationController's transition: about a third of a second, easing out.
pub(crate) const SETTLE: Duration = Duration::from_millis(300);
/// How far the page underneath starts to the left, as a share of the width.
pub(crate) const PARALLAX: f32 = 0.3;
