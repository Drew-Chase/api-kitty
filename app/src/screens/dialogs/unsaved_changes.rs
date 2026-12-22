use gpui_kit::{
    AnyElement, Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Window, div,
    px,
};
use kitten_ui::prelude::*;

use super::with_mascot;
use crate::state::{AppState, ChangeKind, ChangedPlace, OpenDocument, UnsavedChange};

const MOST_ROWS: usize = 8;

struct Unsaved {
    document: Entity<OpenDocument>,
    name: String,
    changes: Vec<UnsavedChange>,
}

pub struct UnsavedChangesDialog {
    state: AppState,
    unsaved: Vec<Unsaved>,
    is_quitting: bool,
}

impl EventEmitter<DismissEvent> for UnsavedChangesDialog {}

impl UnsavedChangesDialog {
    pub fn new(state: AppState, documents: Vec<Entity<OpenDocument>>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let unsaved = documents.into_iter().map(|document| {
            let open = document.read(cx);
            let (name, changes) = (open.file_name().to_string(), open.unsaved_changes());
            Unsaved {
                document,
                name,
                changes,
            }
        });
        Self {
            unsaved: unsaved.collect(),
            state,
            is_quitting: false,
        }
    }

    pub fn before_quitting(
        state: AppState,
        documents: Vec<Entity<OpenDocument>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            is_quitting: true,
            ..Self::new(state, documents, window, cx)
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        self.state.workspace.update(cx, |workspace, cx| {
            if self.is_quitting {
                workspace.save_all_and_quit(cx);
                return;
            }
            for unsaved in &self.unsaved {
                workspace.save_and_close(&unsaved.document, cx);
            }
        });
    }

    fn discard(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if self.is_quitting {
            cx.quit();
            return;
        }
        self.state.workspace.update(cx, |workspace, cx| {
            for unsaved in &self.unsaved {
                workspace.close_without_saving(&unsaved.document, cx);
            }
        });
    }

    fn title(&self) -> String {
        match &self.unsaved[..] {
            [only] => format!("Save changes to {}?", only.name),
            several => format!("Save changes to {} specs?", several.len()),
        }
    }

    fn explanation(&self) -> String {
        let count: usize = self.unsaved.iter().map(|unsaved| unsaved.changes.len()).sum();
        let changes = if count == 1 {
            "1 unsaved change".to_owned()
        } else {
            format!("{count} unsaved changes")
        };
        let (action, them) = (
            if self.is_quitting { "Quitting" } else { "Closing" },
            if count == 1 { "it" } else { "them" },
        );
        format!("You have {changes}. {action} without saving loses {them}.")
    }

    fn rows(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let room = (MOST_ROWS / self.unsaved.len().max(1)).max(1);
        let mut rows = Vec::new();
        for unsaved in self.unsaved.iter().take(MOST_ROWS) {
            if self.unsaved.len() > 1 {
                rows.push(subheading(unsaved.name.clone()).truncate().into_any_element());
            }
            let shown = unsaved.changes.iter().take(room);
            rows.extend(shown.map(|change| change_row(change, cx)));
            if unsaved.changes.len() > room {
                rows.push(more_row(unsaved.changes.len() - room, cx));
            }
        }
        rows
    }
}

fn more_row(count: usize, cx: &Context<UnsavedChangesDialog>) -> AnyElement {
    note(format!("and {count} more"))
        .color(cx.colors().muted)
        .into_any_element()
}

fn change_row(change: &UnsavedChange, cx: &Context<UnsavedChangesDialog>) -> AnyElement {
    let muted = cx.colors().muted;
    let kind = match change.kind {
        ChangeKind::Added => "added",
        ChangeKind::Changed => "changed",
        ChangeKind::Removed => "removed",
    };
    let row = line().h(px(28.));
    let row = match &change.place {
        ChangedPlace::Operation(key) => row
            .child(MethodLabel::new(key.method.to_string()))
            .child(code(key.path.clone()).bold().truncate())
            .child(div().flex_none().child(note(kind).color(muted))),
        ChangedPlace::Schema(name) => row
            .child(icon(Icon::Braces).color(muted))
            .child(code(name.clone()).bold().truncate())
            .child(div().flex_none().child(note(format!("schema {kind}")).color(muted))),
        ChangedPlace::Elsewhere => row.child(code("Other parts of the spec changed").truncate()),
    };
    row.into_any_element()
}

impl Render for UnsavedChangesDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = column()
            .gap(px(4.))
            .child(code(self.explanation()).wrap())
            .children(self.rows(cx));
        let discard = Button::new("discard", "Discard changes")
            .danger()
            .icon(Icon::Trash)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.discard(cx)));
        let keep =
            Button::new("keep-editing", "Keep editing").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let save = Button::new("save", if self.unsaved.len() > 1 { "Save all" } else { "Save" })
            .primary()
            .icon(Icon::Save)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.save(cx)));
        Dialog::new("unsaved-changes", self.title())
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(with_mascot(Mascot::Client, content))
            .footer(discard)
            .footer(spacer())
            .footer(keep)
            .footer(save)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/dialogs/unsaved_changes.rs"]
mod tests;
