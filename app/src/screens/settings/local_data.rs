use gpui_kit::{AppContext, Context, DismissEvent, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::SettingsDialog;
use super::row::setting_row;
use crate::screens::servers::ForgetDialog;

const EXPLANATION: &str = "Secrets, request history, the values you type and the panel layout stay on this \
                           computer. They are never written to your specs.";

impl SettingsDialog {
    pub(super) fn local_data_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace = self.state.workspace.read(cx);
        let document = workspace.active_document().cloned();
        let recent_count = workspace.recent().len();
        let spec = document.as_ref().map(|document| document.read(cx));
        let file = spec.map(|spec| spec.display_name());
        let secrets = match spec.map(|spec| spec.vault().read(cx).keeps_secrets()) {
            Some(false) => "Secrets for this spec are forgotten when you close API Kitten.",
            _ => "Secrets are kept in the system keychain when there is one.",
        };
        let forget = Button::new("forget-local-data", "Forget local data")
            .icon(Icon::Trash)
            .disabled(document.is_none())
            .on_click(cx.listener(|dialog, _, _, cx| dialog.ask_to_forget(cx)));
        let clear_recent = Button::new("clear-recent", "Clear list")
            .disabled(recent_count == 0)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.clear_recent(cx)));
        let subject = file.map_or_else(
            || "Open a spec first".to_owned(),
            |file| format!("Saved secrets, history and typed values for {file}"),
        );
        div()
            .flex()
            .flex_col()
            .child(div().p(px(12.)).child(Notice::local_only(EXPLANATION)))
            .child(setting_row("Secrets", secrets, div(), cx))
            .child(setting_row("This spec", subject, forget, cx))
            .child(setting_row(
                "Recent files",
                format!("{recent_count} on the welcome screen. The files stay where they are."),
                clear_recent,
                cx,
            ))
    }

    pub(super) fn ask_to_forget(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.state.active_document(cx) else {
            return;
        };
        let dialog = cx.new(|cx| ForgetDialog::new(document, cx));
        let dismissed = cx.subscribe(&dialog, |settings, _, _: &DismissEvent, cx| {
            settings.forget = None;
            cx.notify();
        });
        self.forget = Some((dialog, dismissed));
        cx.notify();
    }

    fn clear_recent(&mut self, cx: &mut Context<Self>) {
        self.state.workspace.update(cx, |workspace, cx| {
            let paths: Vec<_> = workspace.recent().iter().map(|recent| recent.path.clone()).collect();
            for path in paths {
                workspace.forget_recent(&path, cx);
            }
        });
    }
}
