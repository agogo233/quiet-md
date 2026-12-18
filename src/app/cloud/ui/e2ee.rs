//! The window's side of `cloud::ui::e2ee` (its `impl Workspace`): moved here from src/cloud/ui/e2ee.rs,
//! which keeps the feature's own types and logic.
use crate::cloud::Cloud;
use crate::app::Workspace;
use crate::l10n::tr;
use gpui::*;
use crate::cloud::E2eeAct;
use crate::design::{Button, Spinner, color};
use crate::cloud::ui::e2ee::Form;

impl Workspace {
    pub(crate) fn open_e2ee_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let a = cx.new(|cx| { let mut f = crate::input::TextField::new(tr("如 ABCD-EFGH-…，以前的 24 个词也可以", "Like ABCD-EFGH-…, or the 24 words of an older code").to_string(), cx); f.max_len = Some(400); f.size = 14.; f });
        cx.subscribe_in(&a, window, |w, _, ev: &crate::input::TextFieldEvent, window, cx| match ev {
            crate::input::TextFieldEvent::Submit => w.submit_e2ee_form(window, cx),
            crate::input::TextFieldEvent::Cancel => w.close_e2ee_form(window, cx),
            crate::input::TextFieldEvent::Changed => if let Some(f) = &mut w.e2ee_recover && f.error.is_some() { f.error = None; cx.notify() },
            _ => {}
        }).detach();
        let h = a.focus_handle(cx);
        window.focus(&h, cx);
        self.e2ee_recover = Some(Form { a, busy: false, error: None });
        cx.notify();
    }

    fn close_e2ee_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.e2ee_recover = None;
        window.dismiss_virtual_keyboard();
        cx.notify();
    }

    /// The code goes to the runtime, and the dialog waits for it with a spinner: closed once the keys open
    /// (the folders sync then), or what went wrong under the field (a mistyped code).
    fn submit_e2ee_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = &mut self.e2ee_recover else { return };
        if f.busy { return }
        let text = f.a.read(cx).text.trim().to_string();
        if text.is_empty() { return }
        f.busy = true;
        f.error = None;
        Cloud::e2ee(E2eeAct::Recover(text), cx);
        window.dismiss_virtual_keyboard();
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
            let done = this.update_in(cx, |w, window, cx| {
                let Some(f) = &mut w.e2ee_recover else { return true };
                if !f.busy { return true }
                let e = Cloud::status(cx).e2ee.clone();
                if e.recovering { return false }
                match e.recover_error { Some(why) => { f.busy = false; f.error = Some(why); cx.notify() } None => w.close_e2ee_form(window, cx) }
                true
            }).unwrap_or(true);
            if done { break }
        }).detach();
        cx.notify();
    }

    pub(crate) fn render_e2ee_recover(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let f = self.e2ee_recover.as_ref()?;
        let vw = f32::from(window.viewport_size().width);
        let lede = tr("这个文件夹是旧版本加密的，这台设备打不开。输入当时导出的恢复码，它就会转成普通的云端文件夹，继续同步；还在用旧版本的设备，要更新后才能接着同步它。", "This folder was encrypted by an older version, and this device can’t open it. Enter the recovery code you exported then, and it becomes an ordinary cloud folder and keeps syncing; devices still on an older version need updating to sync it again.");
        let input = div().w_full().relative().child(crate::design::Field::new("e2ee-form-a").focused(f.a.read(cx).is_focused(window)).invalid(f.error.is_some()).child(div().flex_1().min_w_0().child(f.a.clone()))).children(crate::devtools::anchor_probe("e2ee-form-a"));
        let body = div().w_full().flex().flex_col().gap(px(8.)).child(input)
            .children(f.busy.then(|| div().flex().items_center().gap(px(8.)).text_size(px(13.)).line_height(px(18.)).text_color(color::muted_foreground())
                .child(Spinner::new(14.).id("e2ee-form-busy")).child(tr("正在打开，网络慢时要一两分钟…", "Opening it. On a slow network this takes a minute or two…"))))
            .children(f.error.clone().map(|e| div().text_size(px(13.)).line_height(px(18.)).text_color(color::destructive()).child(crate::ui::ui_para(SharedString::from(e)))));
        let dialog = crate::design::Dialog::new("e2ee-recover")
            .w(px(if crate::theme::compact(vw) { (vw - 32.).min(460.) } else { 460. }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .closable(cx.listener(|w, _, window, cx| w.close_e2ee_form(window, cx)))
            .title(tr("输入恢复码", "Enter Recovery Code"))
            .description(lede)
            .child(body)
            .footer(div().w_full().flex().items_center().justify_end().gap(px(8.))
                .child(Button::outline("e2ee-recover-cancel").label(tr("取消", "Cancel")).on_click(cx.listener(|w, _, window, cx| w.close_e2ee_form(window, cx))))
                .child(Button::primary("e2ee-recover-go").label(tr("打开", "Open")).disabled(f.busy).on_click(cx.listener(|w, _, window, cx| w.submit_e2ee_form(window, cx)))
                    .relative().children(crate::devtools::anchor_probe("e2ee-recover-go"))));
        Some(crate::design::scrim().child(dialog).into_any_element())
    }
}
