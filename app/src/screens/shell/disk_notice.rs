use gpui_kit::{Context, Entity, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::Shell;
use crate::state::{DiskState, OpenDocument};

impl Shell {
    pub(super) fn disk_notice(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let document = self.state.active_document(cx)?;
        let warning = document.read(cx).disk_warning()?;
        let message = message(warning, &document.read(cx).file_name())?;
        let answers = line()
            .flex_none()
            .gap(px(8.))
            .children(self.disk_action(warning, &document, cx))
            .child(dismiss_button(warning, &document));
        let notice = Notice::new(Icon::Warn, message).trailing(answers);
        Some(div().flex_none().p(px(8.)).child(notice))
    }

    fn disk_action(
        &self,
        warning: DiskState,
        document: &Entity<OpenDocument>,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let document = document.clone();
        let load = |label: &'static str| {
            let document = document.clone();
            Button::new("load-from-disk", label)
                .icon(Icon::Reset)
                .on_click(move |_, _, cx| document.update(cx, OpenDocument::reload))
        };
        match warning {
            DiskState::Changed => Some(load("Load file").danger().tooltip("Undo brings your edits back")),
            DiskState::Unreadable => Some(load("Load anyway").tooltip("Undo brings this version back")),
            DiskState::Missing => {
                let document = document.clone();
                let save = cx.listener(move |shell, _, _, cx| {
                    let workspace = shell.state.workspace.clone();
                    workspace.update(cx, |workspace, cx| workspace.save(&document, cx).detach());
                });
                Some(Button::new("save-again", "Save again").icon(Icon::Save).on_click(save))
            }
            DiskState::NeverSaved | DiskState::InSync => None,
        }
    }
}

fn dismiss_button(warning: DiskState, document: &Entity<OpenDocument>) -> Button {
    let label = match warning {
        DiskState::Changed => "Keep my edits",
        DiskState::Unreadable => "Keep this version",
        _ => "Not now",
    };
    let document = document.clone();
    Button::new("dismiss-disk-warning", label)
        .on_click(move |_, _, cx| document.update(cx, OpenDocument::dismiss_disk_warning))
}

fn message(warning: DiskState, name: &str) -> Option<String> {
    match warning {
        DiskState::Changed => Some(format!(
            "Another program changed {name}, and you have unsaved edits. Loading the file replaces them."
        )),
        DiskState::Unreadable => Some(format!(
            "Another program changed {name}, but the new contents can't be loaded. You still see the last version that worked."
        )),
        DiskState::Missing => Some(format!(
            "{name} was deleted, moved or renamed. This spec is only open here until you save it again."
        )),
        DiskState::NeverSaved | DiskState::InSync => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/shell/disk_notice.rs"]
mod tests;
