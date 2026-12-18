//! Signing in with a code sent by email, in the app (the web client has app.quiet.md's own pages):
//! the address, 发送验证码, then the six digits, which sign in as soon as all six are there (typed,
//! pasted with the rest of the email's words, or full-width from a Chinese input method; the field
//! keeps only digits). A wrong code says so and empties the field; a spent one asks for a new code,
//! 重新发送 waits out the minute the service asks for. On the desktop and in Settings › Sync it is a
//! dialog ([`Workspace::render_email_login`]); on iOS's sign-in page the same fields stand in for the
//! buttons ([`Workspace::email_login_inline`]). `link`: the address is added to the account signed
//! in (登录方式) instead of signing in.

use super::*;
use crate::input::TextField;
use web_time::Instant;

pub struct EmailLogin {
    pub link: bool,
    pub email: Entity<TextField>,
    pub code: Entity<TextField>,
    /// The code was sent to this address: the second step.
    pub sent_to: Option<String>,
    /// When 重新发送 may be pressed.
    pub resend_at: Instant,
    pub busy: bool,
    pub error: Option<String>,
}

/// Why it didn't go, in the person's words (`Cloud::email_send` / `email_verify`'s errors).
pub(crate) fn error_text(e: &str) -> String {
    match e {
        "bad_email" => tr("这不像是一个邮箱地址，请检查一下。", "That doesn’t look like an email address. Please check it.").to_string(),
        "wrong" => tr("验证码不对，请对照邮件再输一次。", "That code isn’t right. Check the email and try again.").to_string(),
        "expired" => tr("验证码已过期或已经用过，请重新发送。", "That code has expired or was already used. Send a new one.").to_string(),
        "rate_limited" => tr("发送得太频繁了，请稍后再试。", "Too many codes asked for just now. Please try again later.").to_string(),
        "unavailable" => tr("现在发不了邮件，请稍后再试。", "The email can’t be sent right now. Please try again later.").to_string(),
        e if e == fdl_core::remote::cloud::api::CLOSED_BETA => tr("Quiet 云同步正在封闭测试，这个邮箱还不在测试名单里。", "Quiet sync is in a closed beta, and this email isn’t on the list yet.").to_string(),
        e => crate::localized_format!("没能登录：{}", "Couldn’t sign in: {}", e),
    }
}
