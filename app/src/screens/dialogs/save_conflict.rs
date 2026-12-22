use gpui_kit::{Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Window, px};
use kitten_ui::prelude::*;

use super::with_mascot;
use crate::state::{AppState, OpenDocument};

pub struct SaveConflictDialog {
    document: Entity<OpenDocument>,
}

impl EventEmitter<DismissEvent> for SaveConflictDialog {}

impl SaveConflictDialog {
    pub fn new(_: AppState, document: Entity<OpenDocument>, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self { document }
    }

    fn keep_mine(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        self.document.update(cx, |document, cx| document.overwrite(cx).detach());
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        self.document.update(cx, OpenDocument::reload);
    }
}

impl Render for SaveConflictDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.document.read(cx).file_name();
        let muted = cx.colors().muted;
        let content = column()
            .gap(px(8.))
            .child(code("Another program changed this file after you opened it, so nothing was saved.").wrap())
            .child(
                note("Reload drops your unsaved changes. Keep mine replaces the file on disk.")
                    .wrap()
                    .color(muted),
            );
        let reload = Button::new("reload", "Reload")
            .danger()
            .icon(Icon::Reset)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.reload(cx)));
        let cancel = Button::new("cancel", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let keep = Button::new("keep-mine", "Keep mine")
            .primary()
            .icon(Icon::Save)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.keep_mine(cx)));
        Dialog::new("save-conflict", format!("{name} changed on disk"))
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(with_mascot(Mascot::Client, content))
            .footer(reload)
            .footer(spacer())
            .footer(cancel)
            .footer(keep)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/dialogs/save_conflict.rs"]
mod tests;
