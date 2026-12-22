use gpui_kit::{ClickEvent, Context, Focusable, Window};
use kitten_ui::prelude::*;

use super::RequestPanel;
use super::fields::FieldId;
use crate::state::AppState;

impl RequestPanel {
    pub(super) fn choose_file_button(&self, id: FieldId, cx: &Context<Self>) -> IconButton {
        IconButton::new("choose-file", Icon::Folder, "Choose a file")
            .on_click(cx.listener(move |panel, _: &ClickEvent, _, cx| panel.choose_file(id.clone(), cx)))
    }

    pub(super) fn choose_file(&mut self, id: FieldId, cx: &mut Context<Self>) {
        let choosing = AppState::global(cx).workspace.read(cx).choose_file();
        cx.spawn(async move |panel, cx| {
            let Some(path) = choosing.await else { return };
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
