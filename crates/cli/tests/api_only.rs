//! The command line, and the web build's sync beside it, reach the core only through its door,
//! `fdl_core::api` (docs/ARCHITECTURE.md).

#[test]
fn the_cli_and_web_sync_use_only_the_core_api() {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests/api_only.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for (i, line) in text.lines().enumerate() {
                    let mut rest = line;
                    while let Some(at) = rest.find("fdl_core::") {
                        rest = &rest[at + "fdl_core::".len()..];
                        if !rest.starts_with("api::") { out.push(format!("{}:{}: {}", p.display(), i + 1, line.trim())) }
                    }
                }
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut past = vec![];
    for d in ["src", "tests", "../web-sync/src"] { walk(&root.join(d), &mut past) }
    assert!(past.is_empty(), "past fdl_core::api:\n{}", past.join("\n"));
}
