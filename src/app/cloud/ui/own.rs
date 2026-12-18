//! The window's side of `cloud::ui::own` (its `impl Workspace`): moved here from src/cloud/ui/own.rs,
//! which keeps the feature's own types and logic.
use crate::cloud::ui::*;
use crate::cloud::ui::size;
use crate::cloud::Cloud;
use crate::app::Workspace;
use crate::l10n::tr;
use fdl_core::remote::cloud::status::*;
use gpui::*;
use crate::design::{Button, ButtonSize, Card, Notice, Progress, Segment, Segmented, Separator, Spinner, color, geo, icon};
use crate::settings::group;
use crate::cloud::ui::page::phone_like;
use gpui::prelude::FluentBuilder;
use crate::cloud::ui::own::{Boxes, Flow, Input, Inputs, address_card, clear, host, known_group, link_row, muted, offer, region_name, step_text, text, text_sm, what_link_is};

/// Connecting to or deploying a server of one's own is under way or asked for, none connected yet.
pub fn choosing(s: &CloudStatus) -> bool {
    // A link offered from outside is asked about whichever server this is.
    matches!(s.setup, Some(Setup::Offer { .. })) || s.server.is_none() && matches!(s.setup, Some(Setup::Choose | Setup::Token { .. } | Setup::Address { .. } | Setup::Connecting | Setup::Deploying { .. } | Setup::Failed { .. }))
}

/// Whether the page shows 「Quiet 账号 / 自己的服务器」: signed out, or on (or setting up) a server of one's own.
/// The web client holds one at a time (its copies and session are this browser's): only before connecting.
/// Without [`crate::cloud::selfhost_entries`] only while on one already (to go back to Quiet's).
pub fn shows_chooser(s: &CloudStatus) -> bool {
    let on = crate::cloud::selfhost_entries();
    if crate::platform::web_client() { return on && s.server.is_none() && (choosing(s) || matches!(s.account, AccountState::SignedOut | AccountState::SigningIn)) }
    s.server.is_some() || on && (choosing(s) || matches!(s.account, AccountState::SignedOut | AccountState::SigningIn))
}

/// 「Quiet 账号 / 自己的服务器」.
pub fn chooser(s: &CloudStatus, on: &OnAct) -> Div {
    let own = s.server.is_some() || choosing(s);
    div().w_full().flex().justify_center().child(Segmented::new("sync-server")
        .child(Segment::new(("sync-server", 0usize), tr("Quiet 账号", "Quiet account")).selected(!own).on_click(send(on, Act::UseOfficial)))
        .child(Segment::new(("sync-server", 1usize), tr("自己的服务器", "Your own server")).selected(own).on_click(send(on, Act::UseOwn))))
}

/// None connected. A computer's app: one card, 部署到 Cloudflare, with 已经有服务器？ opening the box for a
/// link; once Cloudflare's token page is open, what to do there (the token is taken off the clipboard
/// when Quiet comes back to the front: [`watch`]), a domain only where it's needed, then the deploy's
/// progress. A phone and the web client connect only (Cloudflare's API takes no calls from them).
pub fn setup(s: &CloudStatus, on: &OnAct, inputs: Option<Inputs>) -> Div {
    let g = geo();
    let busy = matches!(s.setup, Some(Setup::Connecting | Setup::Deploying { .. }));
    let (connect, token, domain, connect_open, domain_open) = inputs.map_or((None, None, None, false, false), |i| (Some(i.connect), Some(i.token), Some(i.domain), i.connect_open, i.domain_open));
    let failure = match &s.setup { Some(Setup::Failed { message }) => Some(Notice::new(message.clone()).title(tr("没能完成", "That didn’t work")).action(Button::outline("sync-own-dismiss").sized(ButtonSize::Sm).label(tr("知道了", "OK")).on_click(send(on, Act::DismissSetup)))), _ => None };
    let offered = match &s.setup { Some(Setup::Offer { link }) => offer(link, on), _ => None };
    let deploys = !phone_like() && !crate::platform::web_client();
    // an address with no key: where the key comes from, the box for a link in it
    if let Some(Setup::Address { base, cloudflare }) = &s.setup { return div().w_full().flex().flex_col().gap(px(g.section_gap)).children(offered).children(failure).child(address_card(base, *cloudflare, on, connect, busy, true)) }
    let connect_row = div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(10.))
        .child(muted(what_link_is()))
        .child(div().w_full().flex().items_center().gap(px(8.))
            .children(connect.map(|c| div().flex_1().min_w_0().child(c)))
            .child(Button::primary("sync-own-connect").sized(ButtonSize::Sm).label(tr("连接", "Connect")).disabled(busy)
                .when(matches!(s.setup, Some(Setup::Connecting)), |b| b.label(tr("正在连接…", "Connecting…")))
                .on_click(send(on, Act::Connect))));
    let connect_group = group("sync-own-connect-group", Some(tr("连接已有的服务器", "Connect to a server you have")), vec![connect_row.into_any_element()]);
    let title = |t: &'static str| div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).text_color(color::foreground()).child(t);
    let body = div().w_full().flex().flex_col().gap(px(g.section_gap)).children(offered).children(failure);
    let body = body.children(known_group(s, on));
    if !deploys {
        let intro = Card::new("sync-own-intro").w_full().items_center().px(px(32.)).py(px(24.)).gap(px(8.))
            .child(title(tr("用你自己的服务器同步", "Sync through a server of your own")))
            .child(muted(tr("服务器在你自己的 Cloudflare 账号里，文件只经过你的账号。", "The server is in your own Cloudflare account, and your files only pass through it.")).max_w(px(440.)).text_center());
        return body.child(intro).child(connect_group);
    }
    match s.setup {
        Some(Setup::Deploying { step, of }) => body.child(Card::new("sync-own-deploying").w_full().px(px(g.item_px)).py(px(20.)).gap(px(12.))
            .child(title(tr("正在部署到 Cloudflare", "Deploying to Cloudflare")))
            .child(div().flex().items_center().gap(px(8.)).child(Spinner::new(14.).id("sync-own-deploy-spin")).child(text_sm(step_text(step)).text_color(color::foreground())))
            .child(Progress::new((step as f32 + 0.5) / of.max(1) as f32).id("sync-own-deploy-progress"))
            .child(muted(tr("大约一分钟，完成后这台电脑就连上了。", "About a minute; this computer is connected when it’s done.")).text_size(px(g.text_xs)))),
        Some(Setup::Token { china, ref recover }) => {
            let finding = recover.is_some();
            let wants_domain = !finding && (china || domain_open);
            let card = Card::new("sync-own-token").w_full().px(px(g.item_px)).py(px(20.)).gap(px(12.))
                .child(div().flex().items_center().gap(px(8.)).child(Spinner::new(14.).id("sync-own-token-spin")).child(title(tr("等你复制令牌…", "Waiting for you to copy the token…"))))
                .child(muted(if finding { tr("在打开的 Cloudflare 页面里，确认登录的是这台服务器所在的账号，点「继续」，再点「创建令牌」，然后点「复制」。回到 Quiet 就会自动找回。", "On the Cloudflare page that opened, make sure you’re signed in to the account the server runs on, then choose Continue, Create Token and Copy. Finding it starts on its own when you come back to Quiet.") } else { tr("在打开的 Cloudflare 页面里点「继续」，再点「创建令牌」，然后点「复制」。回到 Quiet 就会自动开始部署。还没有 Cloudflare 账号的话，先免费注册一个。", "On the Cloudflare page that opened, choose Continue, then Create Token, then Copy. Deploying starts on its own when you come back to Quiet. No Cloudflare account yet? Sign up for free first.") }))
                .when(wants_domain, |c| c
                    .child(muted(if china { tr("看起来你在中国大陆：workers.dev 地址在大陆访问不了。先填一个你在 Cloudflare 上的域名下的地址（比如 sync.example.com），再去复制令牌。", "It looks like you’re in mainland China, where workers.dev addresses can’t be reached. First enter an address on a domain you have in Cloudflare (like sync.example.com), then copy the token.") } else { tr("服务器会用这个地址，它的域名要在你的 Cloudflare 账号里。", "The server takes this address; its domain must be in your Cloudflare account.") }))
                    .children(domain))
                .when(!wants_domain && !finding, |c| c.child(div().child(Button::link("sync-own-show-domain").sized(ButtonSize::Sm).label(tr("使用自己的域名…", "Use a domain of your own…")).on_click(send(on, Act::ShowDomain)))))
                .child(Separator::new())
                .child(muted(tr("没有自动开始？把令牌粘贴到这里：", "Didn’t start on its own? Paste the token here:")).text_size(px(g.text_xs)))
                .child(div().w_full().flex().items_center().gap(px(8.))
                    .children(token.map(|t| div().flex_1().min_w_0().child(t)))
                    .child(Button::primary("sync-own-deploy").sized(ButtonSize::Sm).label(if finding { tr("找回", "Find") } else { tr("部署", "Deploy") }).on_click(send(on, Act::Deploy))))
                .child(div().flex().items_center().gap(px(8.))
                    .child(Button::outline("sync-own-token-page").sized(ButtonSize::Sm).icon("globe").label(tr("重新打开 Cloudflare", "Open Cloudflare Again")).on_click(send(on, Act::OpenTokenPage)))
                    .child(Button::outline("sync-own-token-cancel").sized(ButtonSize::Sm).label(tr("取消", "Cancel")).on_click(send(on, Act::DismissSetup))));
            body.child(card)
        }
        _ => {
            let start = Card::new("sync-own-intro").w_full().items_center().px(px(32.)).py(px(28.)).gap(px(10.))
                .child(div().size(px(48.)).rounded_full().bg(color::muted()).flex().items_center().justify_center().child(icon("cloud", 22., color::foreground())))
                .child(div().pt(px(4.)).child(title(tr("用你自己的服务器同步", "Sync through a server of your own"))))
                .child(muted(tr("一键部署到你自己的 Cloudflare 账号，大约一分钟。免费套餐就够用，不需要 Quiet 账号，文件只经过你的账号。", "Deploy to your own Cloudflare account in about a minute. The free plan is enough, there’s no Quiet account, and your files only pass through your account.")).max_w(px(440.)).text_center())
                .child(div().pt(px(6.)).child(Button::primary("sync-own-start").label(tr("部署到 Cloudflare", "Deploy to Cloudflare")).disabled(busy).on_click(send(on, Act::StartDeploy))))
                .when(!connect_open && !matches!(s.setup, Some(Setup::Connecting)), |c| c.child(Button::link("sync-own-show-connect").sized(ButtonSize::Sm).label(tr("已经有服务器？连接它", "Have a server? Connect to it")).on_click(send(on, Act::ShowConnect))));
            body.child(start).when(connect_open || matches!(s.setup, Some(Setup::Connecting)), |b| b.child(connect_group))
        }
    }
}

/// The server connected to: where it is, what it runs, its space, then 添加设备 / 更换密钥 / 升级服务器.
pub fn server_card(s: &CloudStatus, srv: &OwnServer, on: &OnAct) -> Card {
    let g = geo();
    let info = srv.info.as_ref();
    let storage = info.map(|i| if i.storage == "r2" { "R2" } else { "Durable Objects" });
    let region = info.map(|i| region_name(&i.region));
    let desc = [info.map(|i| crate::localized_format!("版本 {}", "Version {}", i.version)), storage.map(String::from), region].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let app = env!("CARGO_PKG_VERSION");
    #[cfg(not(target_family = "wasm"))]
    let older = info.is_some_and(|i| fdl_core::remote::cloud::deploy::older(&i.version, app));
    #[cfg(target_family = "wasm")]
    let older = false;
    let mut card = Card::new("sync-own-server").w_full()
        .child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().items_center().gap(px(12.))
            .child(div().size(px(40.)).flex_none().rounded_full().bg(color::muted()).flex().items_center().justify_center().child(icon("cloud", 18., color::foreground())))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.375)).font_weight(FontWeight::MEDIUM).text_color(color::foreground()).truncate().child(host(&srv.base)))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.5)).text_color(color::muted_foreground()).truncate().child(if desc.is_empty() { tr("你自己的服务器", "Your own server").to_string() } else { desc }))));
    if info.is_some_and(|i| i.key != "set") {
        card = card.child(Separator::new()).child(div().px(px(g.item_px)).py(px(g.item_py)).child(Notice::new(tr("服务器还没有设置密钥（QUIET_KEY），新设备连不上。在这里点「更换密钥」生成一个。", "The server has no key set (QUIET_KEY), so new devices can’t connect. Choose Change Key here to make one.")).plain()));
    }
    if let Some(u) = &s.usage {
        let q = u.quota.max(1) as f32;
        card = card.child(Separator::new()).child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_col().gap(px(10.))
            .child(div().flex().items_baseline().justify_between().gap(px(12.))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.375)).text_color(color::foreground()).child(tr("空间", "Storage")))
                .child(div().text_size(px(g.text)).line_height(px(g.text * 1.5)).text_color(color::muted_foreground()).child(crate::localized_format!("已用 {} / {}", "{} of {} used", size(u.current + u.history), size(u.quota)))))
            .child(Progress::new(u.current as f32 / q).then(u.history as f32 / q))
            .child(div().text_size(px(g.text_xs)).line_height(px(16.)).text_color(color::muted_foreground()).child(tr("上限按 Cloudflare 免费套餐留足余量；超过免费额度时 Cloudflare 会按你的账号计费或暂停服务。", "The limit stays within Cloudflare’s free plan with room to spare; past the free allowance, Cloudflare bills your account or pauses the service."))));
    }
    card = card.child(Separator::new()).child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).flex().flex_wrap().gap(px(8.))
        .when(crate::cloud::selfhost_entries(), |d| d.child(Button::primary("sync-own-pair").sized(ButtonSize::Sm).icon("plus").label(tr("添加设备", "Add Device")).on_click(send(on, Act::PairDevice))))
        .child(Button::outline("sync-own-rotate").sized(ButtonSize::Sm).label(tr("更换密钥…", "Change Key…")).on_click(send(on, Act::RotateKey)))
        .when(older && !phone_like(), |d| d.child(Button::outline("sync-own-upgrade").sized(ButtonSize::Sm).label(crate::localized_format!("升级到 {}", "Upgrade to {}", app)).on_click(send(on, Act::UpgradeServer)))));
    if let Some(Setup::Link { link, app_link, expires, key }) = &s.setup { card = card.child(Separator::new()).child(link_row(link, app_link, *expires, *key, on)) }
    card
}

/// Connected before, the session gone (signed out here, or this device removed on another): the address and connecting again.
pub fn disconnected(srv: &OwnServer, s: &CloudStatus, on: &OnAct, inputs: Option<Inputs>) -> Div {
    let g = geo();
    let c = Card::new("sync-own-gone").w_full().child(div().w_full().px(px(g.item_px)).py(px(g.item_py)).child(
        Notice::new(crate::localized_format!("这台设备和 {} 的连接断开了（可能在别的设备上被移除，或者服务器换了钥匙）。文件夹都还在，重新连上就接着同步。", "This device is no longer connected to {} (it may have been removed on another device, or the server’s key was changed). Your folders are all still here and sync again once it’s connected.", host(&srv.base))).plain()));
    let page = div().w_full().flex().flex_col().gap(px(geo().section_gap)).child(c);
    // nothing under way: where this server's key comes from, as for an address pasted alone
    if matches!(s.setup, None | Some(Setup::Choose)) || matches!(&s.setup, Some(Setup::Address { base, .. }) if *base == srv.base) {
        let connect = inputs.map(|i| i.connect);
        return page.child(address_card(&srv.base, srv.cloudflare, on, connect, false, false));
    }
    page.child(setup(&CloudStatus { setup: s.setup.clone(), known: s.known.clone(), ..Default::default() }, on, inputs))
}

/// The boxes, made the first time; ↩ in one connects or deploys.
pub fn inputs(cx: &mut Context<Workspace>) -> Inputs {
    if !cx.has_global::<Boxes>() {
        let field = |placeholder: &'static str, mono: bool, cx: &mut Context<Workspace>| cx.new(|cx| { let mut f = crate::input::TextField::new(placeholder, cx); f.placeholder_color = color::muted_foreground(); f.mono = mono; f });
        let connect = field(tr("https://…/pair#…", "https://…/pair#…"), true, cx);
        let token = field(tr("Cloudflare API 令牌", "Cloudflare API token"), true, cx);
        let domain = field(tr("sync.example.com", "sync.example.com"), false, cx);
        let submit = |act: Act| move |_: &mut Workspace, _: Entity<crate::input::TextField>, ev: &crate::input::TextFieldEvent, cx: &mut Context<Workspace>| {
            if *ev != crate::input::TextFieldEvent::Submit { return }
            match act {
                Act::Connect => { let t = text(Input::Connect, cx); if !t.trim().is_empty() { Cloud::connect(&t, cx) } }
                _ => {
                    let (t, d) = (text(Input::Token, cx), text(Input::Domain, cx));
                    if t.trim().is_empty() { return }
                    match Cloud::status(cx).setup.clone() { Some(Setup::Token { recover: Some(base), .. }) => Cloud::recover(Some(&t), &base, cx), _ => Cloud::deploy(&t, Some(d.trim().to_string()).filter(|d| !d.is_empty()), cx) }
                    clear(Input::Token, cx)
                }
            }
        };
        let subs = vec![cx.subscribe(&connect, submit(Act::Connect)), cx.subscribe(&token, submit(Act::Deploy)), cx.subscribe(&domain, submit(Act::Deploy))];
        cx.set_global(Boxes { connect, token, domain, _subs: subs });
    }
    let b = cx.global::<Boxes>();
    let boxed = |id: &'static str, e: &Entity<crate::input::TextField>| crate::design::Field::new(id).w_full().child(div().flex_1().min_w_0().flex().child(e.clone())).into_any_element();
    let f = cx.try_global::<Flow>().cloned().unwrap_or_default();
    Inputs { connect: boxed("sync-own-connect-field", &b.connect), token: boxed("sync-own-token-field", &b.token), domain: boxed("sync-own-domain-field", &b.domain), connect_open: f.connect_open, domain_open: f.domain_open }
}

/// The clipboard's text, once, when Quiet comes back to the front while Cloudflare's token page is out:
/// a token there deploys (where a domain is wanted and none is typed yet, it waits in the token box).
/// Stops when the setup moves on. Polls the active window, so nothing in the app's own focus handling changes.
#[cfg(not(target_family = "wasm"))]
pub fn watch(cx: &mut App) {
    // a phone pastes the token in the field: iOS asks 允许粘贴 for every read the person didn't start
    if cfg!(mobile) { return }
    cx.spawn(async move |cx| {
        let mut front = true;
        loop {
            cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
            let go = cx.update(|cx| {
                let Some(Setup::Token { china, recover }) = Cloud::status(cx).setup.clone() else { return false };
                let now = cx.active_window().is_some();
                let back = now && !front;
                front = now;
                if !back { return true }
                let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) else { return true };
                let clip = clip.trim().to_string();
                let mut f = cx.try_global::<Flow>().cloned().unwrap_or_default();
                if !fdl_core::remote::cloud::deploy::looks_like_token(&clip) || f.tried == clip { return true }
                f.tried = clip.clone();
                // 用 Cloudflare 找回: no domain to wait for
                if let Some(base) = recover { cx.set_global(f); Cloud::recover(Some(&clip), &base, cx); clear(Input::Token, cx); return false }
                let wants_domain = china || f.domain_open;
                cx.set_global(f);
                let domain = text(Input::Domain, cx).trim().to_string();
                if wants_domain && domain.is_empty() {
                    if let Some(e) = cx.try_global::<Boxes>().map(|b| b.token.clone()) { e.update(cx, |t, cx| t.set_text(&clip, cx)) }
                    return true
                }
                Cloud::deploy(&clip, Some(domain).filter(|d| !d.is_empty()), cx);
                clear(Input::Token, cx);
                false
            });
            if !go { break }
        }
    }).detach()
}
