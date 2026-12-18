//! What is left of end-to-end encryption in the interface (cloud-e2ee-removal.md; the user, 2026-12-18): the
//! dialog that takes the recovery code, which a folder still encrypted that no device here can open offers in its
//! 需要处理 row (输入恢复码…, `attention`). With the keys open, the next sync makes the folder plaintext. Goes with the
//! migration (下线条件 there).

use super::*;

/// What a code that didn't open the keys says to the person (the engine's error).
pub(crate) fn stopped_text(e: &str) -> String {
    use crate::l10n::tr;
    let e = e.strip_prefix("encrypted, locked here: ").unwrap_or(e);
    if e.starts_with("recovery: ") || e.contains("recovery code") { tr("恢复码不对，请对照着再输一次。", "That recovery code isn’t right. Check it and try again.").into() }
    // the connection's and the service's own words ("offline: The request timed out.") are for the log
    else if e.starts_with("offline: ") { tr("连不上云端，检查网络后再试。", "Couldn’t reach the cloud. Check your connection and try again.").into() }
    else if e.starts_with("not signed in or not allowed: ") { tr("登录已失效，重新登录后再试。", "Your sign-in has expired. Sign in again and try once more.").into() }
    else { log::warn!("e2ee: recovery stopped: {e}"); tr("没有完成，请再试一次。", "It didn’t finish. Try again.").into() }
}

pub struct Form { pub(crate) a: Entity<crate::input::TextField>, pub(crate) busy: bool, pub(crate) error: Option<String> }
