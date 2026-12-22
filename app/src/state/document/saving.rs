use std::path::PathBuf;

use async_channel::bounded;
use gpui_kit::{Context, Task};
use kitten_spec::{Document, SpecError};

use super::{ChangeOrigin, DiskState, DocumentEvent, OpenDocument};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    NeedsPath,
    ChangedOnDisk,
    Failed,
}

impl OpenDocument {
    pub fn save(&mut self, cx: &mut Context<Self>) -> Task<SaveOutcome> {
        self.write_file(Document::save, cx)
    }

    pub fn overwrite(&mut self, cx: &mut Context<Self>) -> Task<SaveOutcome> {
        self.write_file(Document::overwrite, cx)
    }

    pub fn save_as(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<SaveOutcome> {
        let write = move |spec: &mut Document| {
            let path = std::path::absolute(&path).unwrap_or(path);
            spec.save_as(&path)
        };
        self.write_file(write, cx)
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.pending_source = None;
        self.source_timer = None;
        let reloaded = self.change(ChangeOrigin::Disk, Document::reload, cx);
        cx.spawn(async move |document, cx| {
            let outcome = reloaded.await;
            let _ = document.update(cx, |document, cx| match outcome {
                Some(Ok(())) => document.show_disk_state(DiskState::InSync, cx),
                Some(Err(error)) => document.fail(error.to_string(), cx),
                None => {}
            });
        })
        .detach();
    }

    fn write_file(
        &mut self,
        write: impl FnOnce(&mut Document) -> Result<(), SpecError> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<SaveOutcome> {
        self.flush_source(cx);
        let written = self.change(ChangeOrigin::Disk, write, cx);
        let (answer, outcome) = bounded(1);
        cx.spawn(async move |document, cx| {
            let result = written.await;
            let outcome = document.update(cx, |document, cx| document.finish_save(result, cx));
            let _ = answer.try_send(outcome.unwrap_or(SaveOutcome::Failed));
        })
        .detach();
        cx.spawn(async move |_, _| outcome.recv().await.unwrap_or(SaveOutcome::Failed))
    }

    fn finish_save(&mut self, result: Option<Result<(), SpecError>>, cx: &mut Context<Self>) -> SaveOutcome {
        match result {
            Some(Ok(())) => {
                self.adopt_path(cx);
                self.show_disk_state(DiskState::InSync, cx);
                self.announce(DocumentEvent::Saved, cx);
                SaveOutcome::Saved
            }
            Some(Err(SpecError::NoPath)) => SaveOutcome::NeedsPath,
            Some(Err(SpecError::ChangedOnDisk(_))) => {
                self.show_disk_state(DiskState::Changed, cx);
                self.announce(DocumentEvent::SaveConflict, cx);
                SaveOutcome::ChangedOnDisk
            }
            Some(Err(error)) => {
                self.fail(error.to_string(), cx);
                SaveOutcome::Failed
            }
            None => SaveOutcome::Failed,
        }
    }

    fn adopt_path(&mut self, cx: &mut Context<Self>) {
        let path = self.path().map(ToOwned::to_owned);
        if self.local_path == path {
            return;
        }
        self.local_path = path.clone();
        if let Some(path) = path {
            self.vault.update(cx, |vault, cx| vault.move_to(path, cx));
        }
        self.copy_history(cx);
        self.save_drafts(cx);
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/saving.rs"]
mod tests;
