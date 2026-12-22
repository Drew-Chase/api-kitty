use gpui_kit::{Context, Entity, Window};
use kitten_spec::Pointer;

use super::{ExplorerPanel, edits, tree::Item};
use crate::state::{OpenDocument, OperationKey, View};

impl ExplorerPanel {
    pub(super) fn activate(&mut self, position: usize, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let Some(document) = self.document.clone() else { return };
        self.move_cursor(position, cx);
        match self.items.get(position) {
            Some(Item::Header { .. }) => self.toggle(position, cx),
            Some(Item::Operation { index, .. }) => {
                if let Some(operation) = snapshot.outline.operations.get(*index) {
                    let key = OperationKey::of(operation);
                    document.update(cx, |document, cx| document.open_operation(key, cx));
                }
            }
            Some(Item::Schema { index, .. }) => {
                if let Some(schema) = snapshot.outline.schemas.get(*index) {
                    let name = Some(schema.name.clone());
                    document.update(cx, |document, cx| document.select_schema(name, cx));
                    self.show(View::Schemas, cx);
                }
            }
            Some(Item::Scheme { .. }) => self.show(View::Servers, cx),
            None => {}
        }
    }

    pub(super) fn open_first_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self
            .items
            .iter()
            .position(|item| matches!(item, Item::Operation { .. }));
        if let Some(position) = first {
            self.focus.focus(window, cx);
            self.activate(position, cx);
        }
    }

    fn show(&self, view: View, cx: &mut Context<Self>) {
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(view, cx));
    }

    pub(super) fn open_in(&mut self, view: View, key: OperationKey, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        self.show(view, cx);
        document.update(cx, |document, cx| document.open_operation(key, cx));
    }

    pub(super) fn show_in_source(&mut self, at: Pointer, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        self.show(View::Source, cx);
        document.update(cx, |document, cx| document.reveal(at, cx));
    }

    pub(super) fn duplicate(&mut self, key: OperationKey, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        let copying = document.update(cx, |document, cx| {
            document.try_edit(move |spec| edits::duplicate(spec, &key), cx)
        });
        cx.spawn(async move |panel, cx| {
            let outcome = copying.await;
            let _ = panel.update(cx, |panel, cx| match outcome {
                Ok(Some(copy)) => open(&document, copy, cx),
                Ok(None) => {}
                Err(error) => panel.report(format!("The endpoint was not duplicated. {error}"), cx),
            });
        })
        .detach();
    }

    pub(super) fn ask_to_delete(&mut self, key: OperationKey, cx: &mut Context<Self>) {
        self.deleting = Some(key);
        cx.notify();
    }

    pub(super) fn keep_endpoint(&mut self, cx: &mut Context<Self>) {
        self.deleting = None;
        cx.notify();
    }

    pub(super) fn delete_endpoint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.deleting.take() else { return };
        let Some(document) = self.document.clone() else { return };
        let message = format!("Deleted {key}. Undo brings it back.");
        let deleting = document.update(cx, |document, cx| {
            document.try_edit(move |spec| edits::delete(spec, &key), cx)
        });
        cx.spawn(async move |panel, cx| {
            let outcome = deleting.await;
            let _ = panel.update(cx, |panel, cx| match outcome {
                Ok(()) => panel
                    .state
                    .workspace
                    .update(cx, |workspace, cx| workspace.notify_info(message, cx)),
                Err(error) => panel.report(format!("The endpoint was not deleted. {error}"), cx),
            });
        })
        .detach();
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn report(&self, message: String, cx: &mut Context<Self>) {
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.notify_error(message, cx));
    }
}

fn open(document: &Entity<OpenDocument>, key: OperationKey, cx: &mut Context<ExplorerPanel>) {
    document.update(cx, |document, cx| document.open_operation(key, cx));
}
