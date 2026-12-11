//! 日志: a top-level folder named 日志 / Journal (in any of the interface's languages)
//! holds a folder's daily pages. 今日日志 finds today's page in it or makes one from a
//! 日报 template; `{{date}}` in a template's title fills to the same date as `today_title`,
//! so the next 今日日志 opens that page again.

/// What a top-level journal folder may be called, matched without case.
pub const FOLDER_NAMES: &[&str] = &["日志", "日记", "日誌", "日記", "Journal", "Journals", "ジャーナル", "저널", "Nhật ký"];

pub fn is_folder_name(name: &str) -> bool {
    let n = name.trim();
    let known = |s: &str| FOLDER_NAMES.iter().any(|f| f.eq_ignore_ascii_case(s) || f.to_lowercase() == s.to_lowercase());
    if known(n) { return true }
    // a clash's number (`日志 2` / `Journal (2)`) keeps the folder ours, made once
    let Some((base, tail)) = n.rsplit_once(' ') else { return false };
    let tail = tail.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(tail);
    !tail.starts_with('0') && tail.parse::<u32>().is_ok_and(|k| k >= 2) && known(base)
}

/// Whether a template is a daily-report template, by its name (case-insensitive).
/// `{{date}}` and other placeholders are left in a template's title, so match inside it.
pub fn is_template_name(name: &str) -> bool {
    let n = name.to_lowercase();
    ["日志", "日报", "日记", "journal", "daily"].iter().any(|k| n.contains(k))
}

/// The name used when a journal folder is made for the first time.
pub fn folder_name(zh: bool) -> &'static str { if zh { "日志" } else { "Journal" } }

/// Local date as `YYYY-MM-DD`.
pub fn today_date(now: u64) -> String { crate::time::expand_date("YYYY-MM-DD", now) }

/// Today's page title, e.g. `2026-12-11 工作日报` / `2026-12-11 Daily log`.
pub fn today_title(now: u64, zh: bool) -> String {
    format!("{} {}", today_date(now), if zh { "工作日报" } else { "Daily log" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> u64 { (crate::time::local_to_unix(2026, 12, 11, 9, 5) + 7) as u64 }

    #[test]
    fn folders_are_known_by_name_in_any_language() {
        for n in ["日志", "日记", " journal ", "JOURNALS", "ジャーナル", "日誌"] { assert!(is_folder_name(n), "{n}"); }
        // a clash's number keeps the folder ours
        for n in ["日志 2", "Journal (3)", "日誌 (12)"] { assert!(is_folder_name(n), "{n}"); }
        assert!(!is_folder_name("Notes"));
    }

    #[test]
    fn a_daily_template_is_known_by_name() {
        for n in ["{{date}} 工作日报", "Daily {{date}}", "日志模板", "my journal"] { assert!(is_template_name(n), "{n}"); }
        assert!(!is_template_name("会议纪要"));
    }

    #[test]
    fn todays_date_and_title() {
        assert_eq!(folder_name(true), "日志");
        assert_eq!(folder_name(false), "Journal");
        assert_eq!(today_date(at()), "2026-12-11");
        assert_eq!(today_title(at(), true), "2026-12-11 工作日报");
        assert_eq!(today_title(at(), false), "2026-12-11 Daily log");
    }
}
