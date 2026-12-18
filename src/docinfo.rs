//! 文档信息 dialog: cut down to what a local file has (概览 times and
//! 文档统计). 访问记录 / 操作记录 / 隐私设置 and the
//! owner / interaction stats are cloud-only.


#[derive(Clone, Debug, PartialEq)]
pub struct DocInfo {
    pub created: u64,
    pub modified: u64,
    pub words: usize,
    pub chars: usize,
    pub size: u64,
    /// Where the file is, and whether it was opened on its own (本机文件) rather than inside a folder.
    pub path: Option<std::path::PathBuf>,
    pub local: bool,
    /// The top-level folder it lives in (none for a file opened on its own).
    pub place: String,
}

/// 字数, 字符数 and the text they run over: `fdl_core::doc_stats`, which `quiet info` counts with too.
pub use fdl_core::doc_stats::{char_count, doc_text, word_count};

pub fn format_size(n: u64) -> String {
    const K: f64 = 1024.;
    let f = n as f64;
    if f < K {
        format!("{n} B")
    } else if f < K * K {
        format!("{:.2} KB", f / K)
    } else if f < K * K * K {
        format!("{:.2} MB", f / K / K)
    } else {
        format!("{:.2} GB", f / K / K / K)
    }
}

#[cfg(test)]
mod tests {
    use super::format_size;

    #[test]
    fn sizes_read_as_the_finder_says() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1_898_000), "1.81 MB");
    }
}
