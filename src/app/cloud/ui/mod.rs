//! The window's side of `cloud::ui` (its `impl Workspace`): moved here from src/cloud/ui/mod.rs,
//! which keeps the feature's own types and logic.
pub(crate) mod sidebar;
pub(crate) mod page;
pub(crate) mod own;
pub(crate) mod mobile;
pub(crate) mod email;
pub(crate) mod e2ee;
pub(crate) mod conflict;

use crate::cloud::Cloud;
use crate::app::Workspace;
use crate::l10n::tr;
use fdl_core::remote::cloud::status::*;
use gpui::*;
use std::path::PathBuf;
use std::rc::Rc;
use crate::cloud::ui::{Act, OnAct, space};

impl Workspace {
    /// 管理空间 opened: each synced folder here is checked for unused pictures and attachments off the
    /// UI thread (as 检查未使用资源), so 快速释放 can say how much they take. Not on the web.
    pub(crate) fn find_unused_for_space(&mut self, cx: &mut Context<Self>) {
        if crate::platform::web_client() { return }
        let dirs = self.store.top_keys_dirs();
        let linked: Vec<(String, String, PathBuf)> = Cloud::status(cx).folders.iter()
            .filter_map(|f| { let lib = f.library.clone().filter(|l| !l.is_empty())?; let dir = dirs.iter().find(|(k, _)| *k == f.key)?.1.clone(); Some((lib, f.key.clone(), dir)) }).collect();
        for (lib, key, dir) in linked {
            let (live, outside) = self.sweep_inputs(cx);
            cx.spawn(async move |_, cx| {
                let found = cx.background_executor().spawn(async move { crate::store::Store::unused_assets_at(dir, live, outside) }).await;
                // a sweep that couldn't read everything offers nothing
                let files = found.unwrap_or_default();
                cx.update(|cx| Cloud::note_unused(&lib, &key, files, cx));
            }).detach();
        }
    }

    /// The handler the app's pieces send to.
    pub(crate) fn cloud_on(&self, cx: &mut Context<Self>) -> OnAct {
        let me = cx.entity().downgrade();
        Rc::new(move |act, window, cx| { let _ = me.update(cx, |w, cx| w.cloud_act(act, window, cx)); })
    }

    pub(crate) fn cloud_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.cloud_pop = None;
        self.row_menu = None;
        match act {
            Act::SignIn => Cloud::sign_in(cx),
            Act::SignInApple => Cloud::sign_in_apple(cx),
            Act::SignInEmail => if crate::platform::web_client() { Cloud::sign_in_with(crate::cloud::Provider::Email, cx) } else { self.open_email_login(false, window, cx) },
            Act::SignInAgain => match Cloud::status(cx).sign_ins.first().map(|m| m.provider.clone()).as_deref() {
                Some("apple") => Cloud::sign_in_apple(cx),
                Some("email") => return self.cloud_act(Act::SignInEmail, window, cx),
                _ => Cloud::sign_in(cx),
            },
            Act::AddSignIn(p) if p == "email" && !crate::platform::web_client() => self.open_email_login(true, window, cx),
            Act::AddSignIn(p) => if let Some(p) = crate::cloud::Provider::parse(&p) { Cloud::add_sign_in(p, cx) },
            Act::CancelAdd => Cloud::cancel_add(cx),
            Act::RemoveSignIn(p) => Cloud::remove_sign_in(&p, cx),
            Act::CancelSignIn => Cloud::cancel_sign_in(cx),
            Act::SyncSwitch(on) => Cloud::set_sync(on, cx),
            Act::SignOut => Cloud::sign_out(cx),
            Act::SignOutEverywhere => Cloud::sign_out_everywhere(cx),
            Act::SignOutDevice(id) => Cloud::revoke_session(&id, cx),
            Act::ManageAccount => {
                self.open_settings(crate::settings::Page::Sync, cx);
                Cloud::set_view(cx, |v| v.sub = Some(crate::cloud::ui::page::Sub::Space));
                Cloud::load_space(cx);
                self.find_unused_for_space(cx)
            }
            Act::Ask(a) => self.confirm = Some(crate::app::Confirm::Space(a)),
            Act::RecoverWords => self.open_e2ee_form(window, cx),
            Act::Menu { id, at, items, danger } => {
                if self.pref_menu.as_ref().is_some_and(|m| m.id() == &id) { self.pref_menu = None } else {
                    self.pref_anchors.borrow_mut().insert(id.clone(), at);
                    // what was picked runs as a click would, with the window (a menu's pick has none)
                    let handle = window.window_handle().downcast::<Workspace>();
                    let n = items.len();
                    let (labels, acts): (Vec<SharedString>, Vec<Act>) = items.into_iter().map(|(l, a)| (SharedString::from(l), a)).unzip();
                    self.pref_menu = Some(crate::app::settings::PrefMenu::actions(id, labels, danger.then(|| n.saturating_sub(1)), Rc::new(move |_, i, cx| {
                        if let (Some(h), Some(a)) = (handle, acts.get(i).cloned()) { cx.defer(move |cx| { let _ = h.update(cx, |w, window, cx| w.cloud_act(a, window, cx)); }); }
                    })));
                }
            }
            Act::SpaceOpen(lib) => {
                let open = Cloud::status(cx).space.as_ref().and_then(|v| v.open.as_ref()).is_some_and(|o| o.library == lib);
                if open { Cloud::close_space_list(cx) } else { Cloud::space_list(&lib, Default::default(), None, Default::default(), false, cx) }
            }
            Act::SpaceList(list, kind, sort) => if let Some(o) = Cloud::status(cx).space.as_ref().and_then(|v| v.open.clone()) { Cloud::space_list(&o.library, list, kind, sort, false, cx) },
            Act::SpaceMore => if let Some(o) = Cloud::status(cx).space.as_ref().and_then(|v| v.open.clone()) { Cloud::space_list(&o.library, o.list, o.kind, o.sort, true, cx) },
            Act::CleanUnused(lib) => {
                let found = Cloud::status(cx).space.as_ref().and_then(|v| v.unused.get(&lib).cloned());
                if let Some((key, files)) = found && let Some((_, dir)) = self.store.top_keys_dirs().into_iter().find(|(k, _)| *k == key) {
                    // asked again as it is done (the sweep runs once more before anything moves)
                    Cloud::note_unused(&lib, &key, vec![], cx);
                    self.confirm = Some(crate::app::Confirm::RemoveUnused(dir, files));
                }
            }
            Act::RestoreFile(lib, path) => {
                let task = Cloud::restore_file(&lib, &path, cx);
                let name = space::display_name(&path);
                cx.spawn(async move |this, cx| {
                    let r = task.await;
                    let _ = this.update(cx, |w, cx| match r {
                        Ok(()) => { w.show_toast_kind(crate::ui::ToastKind::Success, &crate::localized_format!("已恢复「{}」", "Restored “{}”", name), cx) }
                        Err(e) => w.show_toast_kind(crate::ui::ToastKind::Error, &format!("{}{e}", tr("没能恢复：", "Couldn’t restore it: ")), cx),
                    });
                }).detach();
            }
            Act::OpenFile(key, path) => {
                if let Some((_, dir)) = self.store.top_keys_dirs().into_iter().find(|(k, _)| *k == key) {
                    let p = dir.join(&path);
                    // a file under a top-level folder that is inside another one (Quiet Notes and Quiet Notes/Han Meimei) has
                    // a row in each: the one of `key`'s, where its records and bars are
                    let ids: Vec<String> = self.entries.iter().map(|e| e.id.clone()).filter(|id| self.store.file_path(id).is_some_and(|f| f == p)).collect();
                    let id = ids.iter().find(|id| self.store.top_of(id).as_deref() == Some(key.as_str())).or(ids.first()).cloned();
                    match id { Some(id) => self.open(&id, window, cx), None => self.show_toast_kind(crate::ui::ToastKind::Info, tr("这个文件不在文档列表里", "That file isn’t in your documents"), cx) }
                }
            }
            Act::EmptyTrashOf(key, name) => {
                let n = self.trash.iter().filter(|t| self.store.trash_top(&t.id).as_deref() == Some(key.as_str())).count();
                self.confirm = Some(crate::app::Confirm::EmptyTrashOf(key, name, n))
            }
            Act::Mirror(key) => self.open_mirror(&key, cx),
            Act::CheckUnused(key) => if let Some((_, dir)) = self.store.top_keys_dirs().into_iter().find(|(k, _)| *k == key) { self.check_unused(dir, cx) },
            // signed out, the menu's 同步到云端 leads to signing in first
            Act::Toggle(key, on) => {
                let s = Cloud::status(cx);
                if on && !matches!(s.account, AccountState::SignedIn { .. }) { self.open_settings(crate::settings::Page::Sync, cx) }
                // one the cloud has already (local::pair): joined and put together, nothing asked
                else if let Some(lib) = s.paired.get(&key).filter(|_| on).cloned() { Cloud::join(&key, &format!("+{lib}"), cx) }
                else { Cloud::set_folder(&key, on, cx) }
            }
            Act::SyncHere(lib, name) => {
                // the web client opens it in this browser: nowhere to put it
                let into = if crate::platform::web_client() { PathBuf::new() } else { crate::devtools::take_pick().and_then(|p| p.into_iter().next()).unwrap_or_else(|| crate::cloud::default_place(&name, cx)) };
                Cloud::download(&lib, into, cx);
            }
            Act::Download(lib, name) => {
                let picked = crate::devtools::take_pick().and_then(|p| p.into_iter().next());
                let docs = dirs::document_dir().or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents"))).unwrap_or_default();
                let prompt = picked.is_none().then(|| cx.prompt_for_new_path(&docs, Some(&name)));
                cx.spawn_in(window, async move |this, cx| {
                    let into = match prompt { Some(p) => p.await.ok().and_then(Result::ok).flatten(), None => picked };
                    let Some(into) = into else { return };
                    let _ = this.update(cx, |_, cx| Cloud::download(&lib, into, cx));
                }).detach();
            }
            Act::Restore(lib) => Cloud::restore(&lib, cx),
            Act::StartExport(history) => Cloud::start_export(history, cx),
            Act::DownloadExport(id) => Cloud::download_export(&id, cx),
            Act::DeleteAccount => if let AccountState::SignedIn { email, .. } = &Cloud::status(cx).account { self.confirm = Some(crate::app::Confirm::DeleteAccount(email.clone())) },
            Act::RemoveFromCloud(key, name) => self.confirm = Some(crate::app::Confirm::RemoveFromCloud(key, name)),
            Act::RemoveHere(key, name) => self.confirm = Some(crate::app::Confirm::RemoveFolder(key, name)),
            Act::Pause(key, paused) => Cloud::pause(&key, paused, cx),
            Act::UseOfficial => Cloud::use_official(cx),
            Act::UseOwn => {
                Cloud::use_own(cx);
                // A connection link copied before choosing this is offered straight away (not on a phone: iOS asks
                // 允许粘贴 for any read the person didn't start with 粘贴; the link goes in the field there).
                if !cfg!(mobile) && crate::cloud::selfhost_entries() && Cloud::status(cx).server.is_none() && let Some(t) = cx.read_from_clipboard().and_then(|c| c.text())
                    && fdl_core::app_url::Connection::parse(t.trim()).is_some() { Cloud::offer(t.trim(), cx) }
            }
            Act::ShowConnect => { crate::cloud::ui::own::open(crate::cloud::ui::own::Input::Connect, cx); cx.notify() }
            Act::ShowDomain => { crate::cloud::ui::own::open(crate::cloud::ui::own::Input::Domain, cx); cx.notify() }
            #[cfg(not(target_family = "wasm"))]
            Act::StartDeploy => {
                let url = fdl_core::remote::cloud::deploy::token_page();
                if crate::devtools::scripted() { eprintln!("devtools: open {url}") } else { cx.open_url(&url) }
                Cloud::await_token(cx);
                crate::app::cloud::ui::own::watch(cx);
            }
            #[cfg(target_family = "wasm")]
            Act::StartDeploy => {}
            Act::Connect => { let t = crate::cloud::ui::own::text(crate::cloud::ui::own::Input::Connect, cx); if !t.trim().is_empty() { Cloud::connect(&t, cx) } }
            Act::ConnectTo(link) => Cloud::connect(&link, cx),
            #[cfg(not(target_family = "wasm"))]
            Act::OpenTokenPage => { let url = fdl_core::remote::cloud::deploy::token_page(); if crate::devtools::scripted() { eprintln!("devtools: open {url}") } else { cx.open_url(&url) } }
            #[cfg(target_family = "wasm")]
            Act::OpenTokenPage => {}
            Act::Deploy => {
                let (t, d) = (crate::cloud::ui::own::text(crate::cloud::ui::own::Input::Token, cx), crate::cloud::ui::own::text(crate::cloud::ui::own::Input::Domain, cx));
                if !t.trim().is_empty() {
                    match Cloud::status(cx).setup.clone() { Some(Setup::Token { recover: Some(base), .. }) => Cloud::recover(Some(&t), &base, cx), _ => Cloud::deploy(&t, Some(d.trim().to_string()).filter(|d| !d.is_empty()), cx) }
                    crate::cloud::ui::own::clear(crate::cloud::ui::own::Input::Token, cx)
                }
            }
            Act::Recover(base) => Cloud::recover(None, &base, cx),
            Act::Reconnect(base) => Cloud::reconnect(&base, cx),
            #[cfg(not(target_family = "wasm"))]
            Act::SaveLink(link) => {
                let base = fdl_core::app_url::Connection::parse(&link).map(|c| c.base).unwrap_or_default();
                let text = crate::cloud::ui::own::link_file(&link, &base);
                let name = crate::localized_format!("Quiet 服务器连接链接（{}）.txt", "Quiet server link ({}).txt", crate::cloud::ui::own::host(&base));
                let picked = crate::devtools::take_pick().and_then(|p| p.into_iter().next());
                let docs = dirs::document_dir().or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents"))).unwrap_or_default();
                let prompt = picked.is_none().then(|| cx.prompt_for_new_path(&docs, Some(&name)));
                cx.spawn_in(window, async move |this, cx| {
                    let into = match prompt { Some(p) => p.await.ok().and_then(Result::ok).flatten(), None => picked };
                    let Some(into) = into else { return };
                    let t = match std::fs::write(&into, text.as_bytes()) {
                        Ok(()) => crate::design::Toast::new(crate::design::ToastTone::Success, crate::localized_format!("已存到 {}", "Saved to {}", into.display())),
                        Err(e) => crate::design::Toast::new(crate::design::ToastTone::Error, e.to_string()),
                    };
                    let _ = this.update(cx, |w, cx| w.show_toast_with(t, cx));
                }).detach();
            }
            #[cfg(target_family = "wasm")]
            Act::SaveLink(_) => {}
            Act::PairDevice => Cloud::pair_device(cx),
            Act::RotateKey => self.confirm = Some(crate::app::Confirm::RotateKey),
            Act::UpgradeServer => Cloud::upgrade_server(cx),
            Act::DismissSetup => Cloud::dismiss_setup(cx),
            Act::SyncNow(key) => Cloud::sync_now(Some(&key), cx),
            Act::CopyLog(key) => {
                cx.write_to_clipboard(ClipboardItem::new_string(Cloud::sync_log(&key, cx)));
                self.show_toast_with(crate::design::Toast::new(crate::design::ToastTone::Success, tr("已复制同步日志", "Sync log copied")), cx);
            }
            Act::Merge(key) => Cloud::merge_first(&key, cx),
            Act::Go(sub) => {
                self.pref_menu = None;
                Cloud::set_view(cx, |v| v.sub = sub);
                // 云端空间 counts the space as it opens, and what this device has unused
                if sub == Some(crate::cloud::ui::page::Sub::Space) { Cloud::load_space(cx); self.find_unused_for_space(cx) }
                self.settings_scroll.set_offset(Default::default());
            }
            Act::Conflicts(key) => {
                let s = Cloud::status(cx);
                match s.pending.get(&key).map(Vec::as_slice) {
                    Some([one]) if !one.gone => return self.cloud_act(Act::OpenConflict(key, one.path.clone()), window, cx),
                    _ => {
                        self.open_settings(crate::settings::Page::Sync, cx);
                        Cloud::set_view(cx, |v| v.sub = Some(crate::cloud::ui::page::Sub::Conflicts));
                        self.settings_scroll.set_offset(Default::default());
                    }
                }
            }
            Act::OpenConflict(key, path) => {
                self.cloud_act(Act::OpenFile(key, path), window, cx);
                self.conflicts_for = None;
                self.sync_conflicts(cx);
                if let Some(ed) = self.editor.clone() { ed.update(cx, |e, cx| e.reveal_first_cloud_bar(cx)) }
            }
            Act::Settle(record, keep) => {
                Cloud::resolve(&record, keep, cx);
                if let Some(id) = self.current.clone() { self.refresh_conflict_bars(&id, cx) }
                self.show_toast_kind(crate::ui::ToastKind::Success, tr("已处理", "Done"), cx);
            }
            Act::Fold(which) => Cloud::set_view(cx, |v| match which { crate::cloud::ui::page::Fold::Elsewhere => v.elsewhere = !v.elsewhere, crate::cloud::ui::page::Fold::Deleted => v.deleted = !v.deleted }),
            Act::Reveal(key, path) => {
                if let Some((_, dir)) = self.store.top_keys_dirs().into_iter().find(|(k, _)| *k == key) {
                    // a library key's / are the platform's separators (Windows' shell takes no /)
                    let p = path.split('/').fold(dir.clone(), |p, c| p.join(c));
                    if crate::devtools::scripted() { eprintln!("devtools: reveal {}", p.display()) } else { cx.reveal_path(if p.exists() { &p } else { &dir }); }
                }
            }
        }
        cx.notify();
    }
}
