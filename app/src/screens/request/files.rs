use gpui_kit::{ClickEvent, Context, Focusable, Window};
use kitten_ui::prelude::*;
use rfd::AsyncFileDialog;

use super::RequestPanel;
use super::fields::FieldId;

impl RequestPanel {
    pub(super) fn choose_file_button(&self, id: FieldId, cx: &Context<Self>) -> IconButton {
        IconButton::new("choose-file", Icon::Folder, "Choose a file")
            .on_click(cx.listener(move |panel, _: &ClickEvent, _, cx| panel.choose_file(id.clone(), cx)))
    }

    pub(super) fn choose_file(&mut self, id: FieldId, cx: &mut Context<Self>) {
        let choosing = AsyncFileDialog::new().set_title("Choose a file").pick_file();
        cx.spawn(async move |panel, cx| {
            let Some(chosen) = choosing.await else { return };
            let path = chosen.path().to_owned();
            let _ = panel.update(cx, |panel, cx| panel.edit(|draft| id.write_path(draft, path), cx));
        })
        .detach();
    }

    pub(super) fn focus_field(&self, id: &FieldId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.fields.input(id).cloned() {
            input.focus_handle(cx).focus(window, cx);
        }
    }
}
