//! Cloud sync on a phone or tablet (iOS, Android): nothing works without it, as in the web client. Signed
//! out, [`Workspace::render_sign_in`] fills the screen (the app's mark, one sentence, a button per
//! provider, [`PROVIDERS`]: Sign in with Apple first, in Apple's black (white in dark mode), then Google); signed in, the app opens on a
//! top-level folder's page, as on the desktop: there is no page above them, the sidebar (the phone's
//! drawer) switches between them. Every folder of the account comes down by itself
//! (`desktop::join_all`); while one does, its page shows skeleton cards and its sidebar row shimmers.
//! With no folder on the device yet, [`Workspace::render_cloud_home`] holds that page's place. The account sits where the desktop's would, at the foot of the
//! sidebar (the phone's drawer): avatar and name, opening 设置 › 同步 (space, sign out, delete).
//!
//! The words follow docs/design/cloud-sync.md §0.3.

use super::*;
use crate::design::icon;

/// A way to sign in, shown as one button on the sign-in page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider { Apple, Google, Email }

/// The providers offered, in order: Sign in with Apple first (App Review 4.8 asks for it beside
/// any other account sign-in; its sheet in `ios_apple`, its token to the service's `/v1/auth/apple`).
#[cfg(not(target_os = "android"))]
pub const PROVIDERS: &[Provider] = &[Provider::Apple, Provider::Google, Provider::Email];
/// Android: Google first (the system's account sheet); Apple after it, through the browser, for an
/// account made on an iPhone.
#[cfg(target_os = "android")]
pub const PROVIDERS: &[Provider] = &[Provider::Google, Provider::Apple, Provider::Email];

impl Provider {
    pub(crate) fn label(self) -> &'static str {
        match self { Provider::Apple => tr("通过 Apple 登录", "Sign in with Apple"), Provider::Google => tr("用 Google 登录", "Sign in with Google"), Provider::Email => tr("用邮箱登录", "Sign in with Email") }
    }
    pub(crate) fn id(self) -> &'static str { match self { Provider::Apple => "sign-in-apple", Provider::Google => "sign-in-google", Provider::Email => "sign-in-email" } }
    /// Its mark, in its own colours (the providers' branding asks for them): Apple's logo in the button's text colour.
    pub(crate) fn mark(self, fg: Hsla) -> AnyElement {
        match self {
            Provider::Apple => svg().path("branding/apple-logo.svg").size(px(20.)).flex_none().text_color(fg).into_any_element(),
            Provider::Google => img("branding/google-g.svg").size(px(20.)).flex_none().into_any_element(),
            Provider::Email => icon("mail", 20., fg).flex_none().into_any_element(),
        }
    }
    /// Apple's button is black on a light page and white on a dark one (its guidelines); Google's is the page's.
    pub(crate) fn colors(self) -> Option<(Hsla, Hsla)> {
        match self { Provider::Apple => Some(if crate::theme::dark() { (white(), black()) } else { (black(), white()) }), Provider::Google | Provider::Email => None }
    }
    pub(crate) fn start(self, cx: &mut App) {
        match self {
            Provider::Apple => Cloud::sign_in_apple(cx),
            Provider::Google => Cloud::sign_in(cx),
            // opened by the page itself (`Workspace::open_email_login`)
            Provider::Email => {}
        }
    }
}

thread_local! {
    pub(crate) static HOME_SCROLL: ScrollHandle = ScrollHandle::new();
    /// The skeletons' light runs from here.
    pub(crate) static SHIMMER: web_time::Instant = web_time::Instant::now();
}

/// The skeletons' light, 0 to 1, `k` steps behind the first one's (the light sweeps in reading order).
pub(crate) fn shimmer(k: f32) -> f32 {
    let t = SHIMMER.with(|s| s.elapsed().as_secs_f32());
    0.5 + 0.5 * (std::f32::consts::TAU * (t * 0.6 - k * 0.12)).cos()
}
