use gpui_kit::{Context, Task};
use kitten_spec::Document;

use super::{EndpointEditorPanel, Section};
use crate::screens::endpoint_editor::edits::{EditResult, Outcome, failure_of};
use crate::state::{EditError, OperationKey, View};

impl EndpointEditorPanel {
    pub(super) fn write(
        &self,
        change: impl FnOnce(&mut Document) -> EditResult + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<Outcome, EditError>> {
        match &self.document {
            Some(document) => document.update(cx, |document, cx| document.try_edit(change, cx)),
            None => Task::ready(Err(EditError::Closed)),
        }
    }

    pub(super) fn act(
        &mut self,
        section: Section,
        change: impl FnOnce(&mut Document, &OperationKey) -> EditResult + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.key.clone() else { return };
        let written = self.write(move |spec| change(spec, &key), cx);
        self.show_outcome(section, written, cx);
    }

    pub(super) fn show_outcome(
        &mut self,
        section: Section,
        written: Task<Result<Outcome, EditError>>,
        cx: &mut Context<Self>,
    ) {
        let epoch = self.epoch;
        self.failure = None;
        cx.spawn(async move |panel, cx| {
            let failure = failure_of(written.await);
            let _ = panel.update(cx, |panel, cx| {
                if panel.epoch == epoch
                    && let Some(message) = failure
                {
                    panel.failure = Some((section, message));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn try_it(&mut self, cx: &mut Context<Self>) {
        self.commit_all(cx);
        let (Some(document), Some(key)) = (&self.document, self.key.clone()) else {
            return;
        };
        document.update(cx, |document, cx| document.open_operation(key, cx));
        self.show_view(View::Send, cx);
    }
}
