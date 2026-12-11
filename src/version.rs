//! 版本比较: 发行说明与更新日志排谁在前。`a` 比 `b` 新 (点号数字; 缺位当 0;
//! `-rc.1` 后缀先于它所通向的正式版, 同一次发布的两个候选不互相取代)。

/// `a` is a later version than `b` (dotted numbers; a missing part is 0; a
/// `-rc.1` suffix comes before the release it leads up to, and two candidates
/// of the same release do not replace each other).
pub(crate) fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Option<(Vec<u64>, bool)> {
        let (numbers, suffix) = v.split_once('-').unwrap_or((v, ""));
        let numbers = numbers.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u64>>>()?;
        Some((numbers, suffix.is_empty()))
    };
    let (Some((mut a, a_released)), Some((mut b, b_released))) = (parts(a), parts(b)) else { return false };
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    (a, a_released) > (b, b_released)
}
