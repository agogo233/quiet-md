//! 联网时的 `curl` 怎么跑: HTTPS only, redirects too, unless `testing` (a test
//! server may be plain http); the proxy from the environment, as curl reads it,
//! else the one Settings › Network & Privacy or the system names (a PAC script's
//! too, `remote::proxy`). Shared by font downloads (`font_downloads`) and
//! whatever else fetches a file with curl.

use std::process::{Command, Stdio};

/// `curl` as every download runs it (fonts too: `font_downloads`): HTTPS only,
/// redirects too, unless `testing` (a test server may be plain http); the proxy
/// from the environment, as curl reads it, else the one Settings › Network &
/// Privacy or the system names (a PAC script's too, `remote::proxy`).
pub(crate) fn curl_command(testing: bool) -> Command { curl_via(testing, curl_proxy().as_ref()) }

fn curl_via(testing: bool, proxy: Option<&CurlProxy>) -> Command {
    let proto = if testing { "=https,http" } else { "=https" };
    let mut c = command("curl");
    c.args(["-fsSL", "--proto", proto, "--proto-redir", proto, "--connect-timeout", "15"]);
    if let Some(p) = proxy { c.arg("-x").arg(&p.url).arg("--noproxy").arg(&p.bypass); }
    c
}

/// A proxy for curl's `-x` and the hosts that skip it (`--noproxy`).
#[cfg_attr(any(target_family = "wasm", target_os = "ios"), allow(dead_code))]
struct CurlProxy { url: String, bypass: String }

/// None when the environment names a proxy (curl takes that one itself) or there is none.
fn curl_proxy() -> Option<CurlProxy> {
    #[cfg(any(target_family = "wasm", target_os = "ios"))]
    { None }
    #[cfg(not(any(target_family = "wasm", target_os = "ios")))]
    {
        use fdl_core::remote::proxy;
        let r = proxy::route();
        if r.from == proxy::Source::Env { return None }
        r.proxies.first().map(|url| CurlProxy { url: url.clone(), bypass: r.bypass.clone() })
    }
}

/// A command that opens no console window on Windows.
fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(target_os = "windows")]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c
}
