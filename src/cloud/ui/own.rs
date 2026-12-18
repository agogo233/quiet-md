//! Settings › Sync with a server of one's own (docs/design/cloud-self-host.md §1): 「Quiet 账号 / 自己的
//! 服务器」 at the top; picked and none connected, on a computer one button, 部署到 Cloudflare (the page
//! Quiet fills in opens, the token copied there is taken off the clipboard, a domain asked for only in
//! mainland China, then its steps), with 连接已有的服务器 (a link pasted) a link away; connected, the server — its address, version, storage, region, space — with
//! 添加设备 (a one-time link and its QR code), 更换密钥, 升级服务器 and 断开连接, then the folders as
//! with an account. Drawn from a [`CloudStatus`] alone (the text boxes come from the window).

use super::*;
use crate::design::{Button, ButtonSize, Card, Item, Notice, Separator, alpha, color, geo};
use crate::settings::group;
use super::page::phone_like;
use gpui::prelude::FluentBuilder;

/// This computer's text boxes (`Workspace::own_inputs`); None in the 组件库 panel and where there is no
/// keyboard to type a token with.
pub struct Inputs { pub connect: AnyElement, pub token: AnyElement, pub domain: AnyElement, pub connect_open: bool, pub domain_open: bool }

/// What a paste that is neither a connection link nor a server's address gets.
pub fn not_a_link() -> &'static str {
    tr("没认出这是服务器的连接链接。连接链接长这样：https://quiet-sync.你的名字.workers.dev/pair#qk_…，在已经连上的设备上点「设置 › 同步 › 添加设备」就能拿到一条。", "That doesn’t look like a server’s connection link, which looks like https://quiet-sync.yourname.workers.dev/pair#qk_…. Get one with Settings › Sync › Add Device on a device that’s connected.")
}

/// What the connection link is and where it comes from, said wherever one is asked for.
pub(crate) fn what_link_is() -> &'static str {
    if crate::platform::web_client() { tr("粘贴服务器的连接链接，它长这样：https://….workers.dev/pair#qk_…。在已经连上的设备上点「设置 › 同步 › 添加设备」就能拿到一条；部署完成时 Quiet 也显示过它。只有服务器地址也可以，粘贴进来会告诉你下一步。这个浏览器会直接和你的服务器同步，不经过 quiet.md；部署服务器要在 Quiet 应用里或者用命令行。", "Paste the server’s connection link, which looks like https://….workers.dev/pair#qk_…. Choose Settings › Sync › Add Device on a device that’s connected to get one; Quiet also showed it when the server was deployed. The server’s address alone works too: paste it and you’re told what’s next. This browser then syncs straight with your server, not through quiet.md; deploy a server from the Quiet app or the command line.") }
    else if phone_like() { tr("在已经连上的电脑上打开「设置 › 同步」，点「添加设备」，用相机扫它显示的二维码。也可以把连接链接（https://…/pair#…）粘贴到这里；只有服务器地址也可以，粘贴进来会告诉你下一步。", "On a computer that’s connected, open Settings › Sync, choose Add Device and scan its QR code with the Camera. Or paste the connection link (https://…/pair#…) here; the server’s address alone works too, and you’re told what’s next.") }
    else { tr("粘贴服务器的连接链接，它长这样：https://….workers.dev/pair#qk_…。部署完成时 Quiet 显示过它；在已经连上的设备上点「设置 › 同步 › 添加设备」也能拿到一条新的。只有服务器地址也可以，粘贴进来会告诉你下一步。", "Paste the server’s connection link, which looks like https://….workers.dev/pair#qk_…. Quiet showed it when the server was deployed; Settings › Sync › Add Device on a device that’s connected gives a new one. The server’s address alone works too: paste it and you’re told what’s next.") }
}

/// A server's address with no key (pasted alone, or the one this device lost its connection to): what the
/// key is, and the two ways to it — 添加设备 on a device that's connected (its link pasted in `connect`), or,
/// with none, a new key made with the Cloudflare account it runs on (a computer's app; one click when it
/// kept the token it deployed with: `cloudflare`).
pub fn address_card(base: &str, cloudflare: bool, on: &OnAct, connect: Option<AnyElement>, busy: bool, cancel: bool) -> Card {
    let g = geo();
    let head = |t: &'static str| div().text_size(px(g.text)).line_height(px(g.text * 1.375)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(t);
    let deploys = !phone_like() && !crate::platform::web_client();
    let section = || div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(8.));
    Card::new("sync-own-address").w_full()
        .child(section().pt(px(16.))
            .child(div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(crate::localized_format!("还差 {} 的钥匙", "{}’s key is missing", host(base))))
            .child(muted(tr("这是服务器的地址。连接还要服务器的钥匙，钥匙在一条链接里，长这样：https://…/pair#qk_…（「#」后面就是钥匙）。两种拿法：", "That’s the server’s address. Connecting also takes the server’s key, which comes in a link like https://…/pair#qk_… (the key is what follows the #). Two ways to get one:"))))
        .child(Separator::new())
        .child(section()
            .child(head(tr("有已经连上的设备", "A device that’s connected")))
            .child(muted(if crate::cloud::phones_shown() { tr("在那台设备上打开「设置 › 同步」，点「添加设备」，把它显示的链接粘贴到这里；手机可以直接用相机扫它的二维码。", "On it, open Settings › Sync and choose Add Device, then paste the link it shows here; on a phone, scan its QR code with the Camera.") } else { tr("在那台设备上打开「设置 › 同步」，点「添加设备」，把它显示的链接粘贴到这里。", "On it, open Settings › Sync and choose Add Device, then paste the link it shows here.") }))
            .when_some(connect, |d, c| d.child(div().w_full().flex().items_center().gap(px(8.)).child(div().flex_1().min_w_0().child(c))
                .child(Button::primary("sync-own-connect").sized(ButtonSize::Sm).label(tr("连接", "Connect")).disabled(busy).on_click(send(on, Act::Connect))))))
        .child(Separator::new())
        .child(section()
            .child(head(tr("没有已经连上的设备", "No device connected")))
            .child(muted(if deploys { tr("用这台服务器所在的 Cloudflare 账号生成一把新钥匙，这台电脑随即连上，并显示新的连接链接。旧的钥匙和链接会失效，已经连上的设备不受影响。", "Make a new key with the Cloudflare account the server runs on; this computer connects with it and shows the new connection link. The old key and links stop working; devices already connected stay connected.") }
                else { tr("在电脑上的 Quiet 里粘贴这个地址，选「用 Cloudflare 找回」；电脑连上以后，在电脑上点「添加设备」，再连接这里。", "In Quiet on a computer, paste this address and choose Find with Cloudflare; once it’s connected, choose Add Device there to connect this one.") }))
            .when(deploys, |d| d.child(div().flex().items_center().gap(px(8.))
                .child(Button::outline("sync-own-recover").sized(ButtonSize::Sm).label(if cloudflare { tr("用保存的 Cloudflare 授权找回", "Find with the Saved Cloudflare Access") } else { tr("用 Cloudflare 找回…", "Find with Cloudflare…") }).disabled(busy).on_click(send(on, Act::Recover(base.to_string()))))
                .when(cancel, |d| d.child(Button::ghost("sync-own-address-cancel").sized(ButtonSize::Sm).label(tr("取消", "Cancel")).on_click(send(on, Act::DismissSetup)))))))
}

/// Servers of one's own this device was connected to and isn't now, each with 重新连接.
pub(crate) fn known_group(s: &CloudStatus, on: &OnAct) -> Option<AnyElement> {
    if s.known.is_empty() { return None }
    let rows = s.known.iter().take(3).enumerate().map(|(i, b)| div().w_full().child(Item::new(host(b))
        .description(Some(tr("这台设备以前连接过它。", "This device was connected to it before.").to_string()))
        .child(Button::outline(("sync-own-reconnect", i)).sized(ButtonSize::Sm).label(tr("重新连接", "Reconnect")).on_click(send(on, Act::Reconnect(b.clone()))))).into_any_element()).collect();
    Some(group("sync-own-known", Some(tr("之前连接过的服务器", "Servers connected before")), rows).into_any_element())
}

/// A link from outside, asked about: 「连接到 <host>？」 and 连接.
pub fn offer(link: &str, on: &OnAct) -> Option<Notice> {
    let c = fdl_core::app_url::Connection::parse(link)?;
    Some(Notice::new(tr("只连接你自己部署的、或者信任的人给你的服务器。连接后可以选择哪些文件夹和它同步。", "Only connect to a server you deployed yourself or got from someone you trust. Once connected, you choose which folders sync with it."))
        .title(crate::localized_format!("连接到 {}？", "Connect to {}?", host(&c.base)))
        .action(Button::primary("sync-own-offer-connect").sized(ButtonSize::Sm).label(tr("连接", "Connect")).on_click(send(on, Act::ConnectTo(link.to_string()))))
        .action(Button::outline("sync-own-offer-cancel").sized(ButtonSize::Sm).label(tr("取消", "Cancel")).on_click(send(on, Act::DismissSetup))))
}

pub(crate) fn text_sm(s: impl Into<SharedString>) -> Div { div().text_size(px(geo().text)).line_height(px(geo().text * 1.5)).child(crate::ui::ui_para(s.into())) }
pub(crate) fn muted(s: impl Into<SharedString>) -> Div { text_sm(s).text_color(color::muted_foreground()) }

/// A deploy's step as the person reads it.
pub fn step_text(i: usize) -> &'static str {
    match i {
        0 => tr("正在检查 Cloudflare 账号…", "Checking your Cloudflare account…"),
        1 => tr("正在创建数据库…", "Making the database…"),
        2 => tr("正在准备存储…", "Setting up storage…"),
        3 => tr("正在上传服务器…", "Uploading the server…"),
        4 => tr("正在分配地址…", "Giving it an address…"),
        _ => tr("正在等它启动…", "Waiting for it to start…"),
    }
}

/// What the server is called here: its host (and port, for a local one).
pub fn host(base: &str) -> String { fdl_core::app_url::host(base).replace('_', ":") }

/// Just deployed, or a key made again with Cloudflare: the link to keep, said plainly — it is the server's
/// key, the other devices connect with it — with 复制链接 and 存成文件…; 添加设备 can always make another.
pub fn keep_notice(link: &str, app_link: &str, on: &OnAct) -> Card {
    let g = geo();
    let (copy, save, done) = (link.to_string(), link.to_string(), on.clone());
    Card::new("sync-own-keep").w_full().child(div().w_full().px(px(g.item_px)).py(px(16.)).flex().gap(px(16.))
        .when(crate::cloud::phones_shown(), |d| d.child(qr(app_link, 3.)))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(8.))
            .child(div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(tr("存好这条连接链接", "Keep this connection link")))
            .child(muted(if crate::cloud::phones_shown() { tr("它是服务器的钥匙：手机、别的电脑和网页版连接这台服务器都要用它。存到密码管理器，或者存成文件放在安全的地方，别发给别人。以后也可以在已经连上的设备上点「添加设备」，拿一条一次性的新链接。", "It’s the server’s key: phones, other computers and the web app connect to this server with it. Keep it in a password manager, or save it to a file somewhere safe, and don’t share it. A device that’s connected can always make a one-time link with Add Device.") }
                else { tr("它是服务器的钥匙：别的电脑和网页版连接这台服务器都要用它。存到密码管理器，或者存成文件放在安全的地方，别发给别人。以后也可以在已经连上的设备上点「添加设备」，拿一条一次性的新链接。", "It’s the server’s key: other computers and the web app connect to this server with it. Keep it in a password manager, or save it to a file somewhere safe, and don’t share it. A device that’s connected can always make a one-time link with Add Device.") }))
            .child(div().w_full().px(px(8.)).py(px(6.)).rounded(px(6.)).bg(color::muted()).text_size(px(g.text_xs)).line_height(px(16.)).text_color(color::foreground()).font_family(crate::theme::MONO_FONT).child(link.to_string()))
            .child(div().flex().flex_wrap().gap(px(8.))
                .child(Button::primary("sync-own-keep-copy").sized(ButtonSize::Sm).icon("copy").label(tr("复制链接", "Copy Link")).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))
                .when(!phone_like() && !crate::platform::web_client(), |d| d.child(Button::outline("sync-own-keep-save").sized(ButtonSize::Sm).label(tr("存成文件…", "Save to a File…")).on_click(send(on, Act::SaveLink(save.clone())))))
                .child(Button::ghost("sync-own-keep-done").sized(ButtonSize::Sm).label(tr("已经存好了", "I’ve Kept It")).on_click(move |_, w, cx| done(Act::DismissSetup, w, cx))))))
}

/// The text 存成文件… writes: what the link is, how to use it, the link.
pub fn link_file(link: &str, base: &str) -> String {
    if !crate::cloud::phones_shown() {
        return crate::localized_format!("Quiet 同步服务器的连接链接\n\n服务器：{}\n连接链接（服务器的钥匙，别发给别人）：\n{}\n\n在另一台设备上连接：打开 Quiet 的「设置 › 同步 › 自己的服务器」，把上面的链接粘贴进去，点「连接」。\n", "Quiet sync server connection link\n\nServer: {}\nConnection link (the server’s key; don’t share it):\n{}\n\nTo connect another device: in Quiet, open Settings › Sync › Your own server, paste the link above and choose Connect.\n", host(base), link)
    }
    crate::localized_format!("Quiet 同步服务器的连接链接\n\n服务器：{}\n连接链接（服务器的钥匙，别发给别人）：\n{}\n\n在另一台设备上连接：打开 Quiet 的「设置 › 同步 › 自己的服务器」，把上面的链接粘贴进去，点「连接」。\n手机：用相机扫已连接电脑上「添加设备」显示的二维码，或者粘贴这条链接。\n", "Quiet sync server connection link\n\nServer: {}\nConnection link (the server’s key; don’t share it):\n{}\n\nTo connect another device: in Quiet, open Settings › Sync › Your own server, paste the link above and choose Connect.\nOn a phone: scan the QR code Add Device shows on a connected computer, or paste this link.\n", host(base), link)
}

/// A link to add a device with: its QR code (a phone's camera opens Quiet with it), the link to copy,
/// how long it works.
pub(crate) fn link_row(link: &str, app_link: &str, expires: Option<u64>, key: bool, on: &OnAct) -> AnyElement {
    let g = geo();
    let title = if key { tr("新的密钥", "The new key") } else { tr("添加设备", "Add a device") };
    let text = if key { tr("旧的连接链接已经失效，已连接的设备不受影响。这个链接只显示这一次，需要时保存到密码管理器。", "The old connection link no longer works; devices already connected stay connected. This link is shown only now: keep it in a password manager if you need it.").to_string() } else {
        let until = expires.map(|e| crate::ui::format_time(e / 1000)).unwrap_or_default();
        if crate::cloud::phones_shown() { crate::localized_format!("在 iPhone 或 iPad 上用相机扫这个二维码，选「在 Quiet 中打开」；在电脑上把链接粘贴到「设置 › 同步 › 自己的服务器」。只能用一次，{}前有效。", "On iPhone or iPad, scan this code with the Camera and choose Open in Quiet; on a computer, paste the link in Settings › Sync › Your own server. It works once, until {}.", until) }
        else { crate::localized_format!("在另一台电脑上把链接粘贴到「设置 › 同步 › 自己的服务器」。只能用一次，{}前有效。", "On another computer, paste the link in Settings › Sync › Your own server. It works once, until {}.", until) }
    };
    let (copy, done) = (link.to_string(), on.clone());
    div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().gap(px(16.))
        .when(crate::cloud::phones_shown(), |d| d.child(qr(app_link, 4.)))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(8.))
            .child(div().text_size(px(g.text)).line_height(px(g.text * 1.375)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(title))
            .child(muted(text))
            .child(div().w_full().px(px(8.)).py(px(6.)).rounded(px(6.)).bg(color::muted()).text_size(px(g.text_xs)).line_height(px(16.)).text_color(color::foreground()).font_family(crate::theme::MONO_FONT).child(link.to_string()))
            .child(div().flex().gap(px(8.))
                .child(Button::outline("sync-own-copy").sized(ButtonSize::Sm).icon("copy").label(tr("拷贝链接", "Copy Link")).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))
                .child(Button::ghost("sync-own-link-done").sized(ButtonSize::Sm).label(tr("完成", "Done")).on_click(move |_, w, cx| done(Act::DismissSetup, w, cx)))))
        .into_any_element()
}

/// `text`'s QR code, `m` points a module, on white with a margin of two (cameras read it in the dark look too).
pub fn qr(text: &str, m: f32) -> Div {
    let rows = fdl_core::remote::cloud::local::qr(text);
    let n = rows.len() as f32;
    div().flex_none().p(px(2. * m)).bg(gpui::white()).rounded(px(6.)).border_1().border_color(alpha(color::foreground(), 0.1)).size(px((n + 4.) * m + 2.))
        .child(div().size(px(n * m)).flex().flex_col().children(rows.into_iter().map(|r| div().h(px(m)).flex().children(r.into_iter().map(|on| div().size(px(m)).when(on, |d| d.bg(gpui::black())))))))
}

/// A Durable Objects region's name.
pub fn region_name(r: &str) -> String {
    match r {
        "enam" => tr("北美东部", "Eastern North America"), "wnam" => tr("北美西部", "Western North America"), "sam" => tr("南美", "South America"),
        "weur" => tr("西欧", "Western Europe"), "eeur" => tr("东欧", "Eastern Europe"), "apac" => tr("亚太", "Asia-Pacific"), "oc" => tr("大洋洲", "Oceania"),
        "afr" => tr("非洲", "Africa"), "me" => tr("中东", "Middle East"), _ => tr("自动", "Automatic"),
    }.to_string()
}

/// 断开连接 in place of 退出登录 and 注销账号: a server of one's own has no account to delete.
pub fn footer(on: &OnAct) -> Div {
    let row = Item::new(tr("断开连接", "Disconnect").to_string())
        .description(Some(if crate::platform::web_client() { tr("这个浏览器不再和这台服务器同步，这里的副本和登录信息都会清除，服务器上的文件夹都还在。服务器和其他设备不受影响。", "This browser stops syncing with the server, and its copies and session here are cleared; your folders stay on the server. The server and other devices are unaffected.") } else if phone_like() { tr("这台设备不再和这台服务器同步，文件都会保留。服务器和其他设备不受影响。", "This device stops syncing with the server; its files stay. The server and other devices are unaffected.") } else { tr("这台电脑不再和这台服务器同步，文件都会保留。服务器和其他设备不受影响；要删除服务器，在 Cloudflare 里删掉这个 Worker。", "This computer stops syncing with the server; its files stay. The server and other devices are unaffected; to remove the server, delete its Worker in Cloudflare.") }.to_string()))
        .child(Button::outline("sync-own-disconnect").sized(ButtonSize::Sm).label(tr("断开连接", "Disconnect")).on_click(send(on, Act::SignOut)));
    group("sync-own-footer", None, vec![div().w_full().child(row).into_any_element()])
}

// ---- the text boxes (one set for the app: a page drawn again keeps what was typed)

/// Which box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input { Connect, Token, Domain }

pub(crate) struct Boxes { pub(crate) connect: Entity<crate::input::TextField>, pub(crate) token: Entity<crate::input::TextField>, pub(crate) domain: Entity<crate::input::TextField>, pub(crate) _subs: Vec<Subscription> }
impl Global for Boxes {}

impl Boxes {
    fn of(&self, i: Input) -> &Entity<crate::input::TextField> { match i { Input::Connect => &self.connect, Input::Token => &self.token, Input::Domain => &self.domain } }
}

/// What's typed in box `i` (empty before the page made them).
pub fn text(i: Input, cx: &App) -> String { cx.try_global::<Boxes>().map(|b| b.of(i).read(cx).text.clone()).unwrap_or_default() }

/// Empties box `i` (the token once used: it waits in the keychain, not on the page).
pub fn clear(i: Input, cx: &mut App) { if let Some(e) = cx.try_global::<Boxes>().map(|b| b.of(i).clone()) { e.update(cx, |f, cx| f.set_text("", cx)) } }

// ---- what's open on the page, and the token taken off the clipboard

/// 已经有服务器？ and 使用自己的域名… opened; the last clipboard text tried as a token (not tried twice).
#[derive(Clone, Default)]
pub struct Flow { pub connect_open: bool, pub domain_open: bool, pub(crate) tried: String }
impl Global for Flow {}

/// Opens the connect box or the domain box.
pub fn open(i: Input, cx: &mut App) {
    let mut f = cx.try_global::<Flow>().cloned().unwrap_or_default();
    match i { Input::Connect => f.connect_open = true, Input::Domain => f.domain_open = true, Input::Token => {} }
    cx.set_global(f)
}
