use std::sync::Arc;
use std::time::Duration;

use async_channel::{Sender, bounded, unbounded};
use gpui_kit::{AppContext, Context, Task};
use kitten_spec::{Document, Fix, Method, Pointer, SpecError};
use serde_json::Value;
use thiserror::Error;

use super::disk::DiskReport;
use super::head::Head;
use super::{DocumentEvent, OpenDocument};
use crate::state::{OperationKey, Snapshot};

const SOURCE_DELAY: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeOrigin {
    Form,
    Source,
    History,
    Disk,
    Moved { from: OperationKey, to: OperationKey },
}

#[derive(Debug, Error)]
pub enum EditError {
    #[error(transparent)]
    Spec(#[from] SpecError),
    #[error("The spec was closed before the change was made.")]
    Closed,
}

pub(super) struct PendingSource {
    text: String,
    typed_over: u64,
}

pub(super) struct Update {
    pub snapshot: Option<Arc<Snapshot>>,
    pub origin: ChangeOrigin,
    pub disk: DiskReport,
    pub done: Box<dyn FnOnce() + Send>,
}

impl OpenDocument {
    pub fn edit(
        &mut self,
        change: impl FnOnce(&mut Document) -> Result<(), SpecError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let edited = self.try_edit(change, cx);
        self.report(edited, cx);
    }

    pub fn set(&mut self, at: Pointer, value: impl Into<Value>, cx: &mut Context<Self>) {
        let value = value.into();
        self.edit(move |spec| spec.set(&at, value), cx);
    }

    pub fn remove(&mut self, at: Pointer, cx: &mut Context<Self>) {
        self.edit(move |spec| spec.remove(&at), cx);
    }

    pub fn apply_fix(&mut self, fix: Fix, cx: &mut Context<Self>) {
        self.edit(move |spec| spec.apply_fix(&fix), cx);
    }

    pub fn try_edit<T: Send + 'static>(
        &mut self,
        change: impl FnOnce(&mut Document) -> Result<T, SpecError> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<T, EditError>> {
        self.flush_source(cx);
        self.change_or_close(ChangeOrigin::Form, |spec| spec.as_one_step(change), cx)
    }

    pub fn move_operation(
        &mut self,
        from: &OperationKey,
        path: impl Into<String>,
        method: Method,
        cx: &mut Context<Self>,
    ) -> Task<Result<Pointer, EditError>> {
        self.flush_source(cx);
        let from = from.clone();
        let to = OperationKey::new(method, path);
        let origin = ChangeOrigin::Moved {
            from: from.clone(),
            to: to.clone(),
        };
        let move_it = move |spec: &mut Document| {
            let mut operations = spec.operations().into_iter();
            let found = operations.find(|operation| OperationKey::of(operation) == from);
            let written = Pointer::root()
                .child("paths")
                .child(&from.path)
                .child(from.method.key());
            let pointer = found.map_or(written, |operation| operation.pointer);
            spec.move_operation(&pointer, &to.path, to.method)
        };
        self.change_or_close(origin, move_it, cx)
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.flush_source(cx);
        self.write_text(ChangeOrigin::History, |spec| _ = spec.undo(), cx);
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.flush_source(cx);
        self.write_text(ChangeOrigin::History, |spec| _ = spec.redo(), cx);
    }

    pub fn type_source(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let was_dirty = self.is_dirty();
        let typed_over = self.pending_source.as_ref().map(|pending| pending.typed_over);
        self.pending_source = Some(PendingSource {
            text: text.into(),
            typed_over: typed_over.unwrap_or(self.snapshot.revision),
        });
        let delay = cx.background_executor().timer(SOURCE_DELAY);
        self.source_timer = Some(cx.spawn(async move |document, cx| {
            delay.await;
            let _ = document.update(cx, |document, cx| document.flush_source(cx));
        }));
        if !was_dirty {
            self.announce(DocumentEvent::StatusChanged, cx);
        }
    }

    pub fn has_pending_source(&self) -> bool {
        self.pending_source.is_some()
    }

    pub(super) fn flush_source(&mut self, cx: &mut Context<Self>) {
        let Some(PendingSource { text, typed_over }) = self.pending_source.take() else {
            return;
        };
        if let Some(timer) = self.source_timer.take() {
            timer.detach();
        }
        let typed = move |head: &mut Head| {
            head.type_source(text, typed_over);
            Ok::<_, SpecError>(())
        };
        drop(self.change_head(ChangeOrigin::Source, typed, cx));
    }

    fn write_text(
        &mut self,
        origin: ChangeOrigin,
        write: impl FnOnce(&mut Document) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let write = |spec: &mut Document| {
            write(spec);
            Ok(())
        };
        let written = self.change_or_close(origin, write, cx);
        self.report(written, cx);
    }

    pub(super) fn change<T, E>(
        &mut self,
        origin: ChangeOrigin,
        change: impl FnOnce(&mut Document) -> Result<T, E> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Option<Result<T, E>>>
    where
        T: Send + 'static,
        E: Send + 'static,
    {
        self.change_head(origin, move |head| head.apply(change), cx)
    }

    pub(super) fn change_head<T, E>(
        &mut self,
        origin: ChangeOrigin,
        change: impl FnOnce(&mut Head) -> Result<T, E> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Option<Result<T, E>>>
    where
        T: Send + 'static,
        E: Send + 'static,
    {
        let updates = self.updates.clone();
        let (answer, outcome) = bounded(1);
        self.worker.run(move |head| {
            let outcome = change(head);
            let snapshot = outcome.is_ok().then(|| Arc::clone(&head.current));
            let origin = head.origin_or(origin);
            let disk = head.disk.clone();
            let done = Box::new(move || {
                let _ = answer.try_send(outcome);
            });
            let _ = updates.try_send(Update {
                snapshot,
                origin,
                disk,
                done,
            });
        });
        cx.background_spawn(async move { outcome.recv().await.ok() })
    }

    fn change_or_close<T: Send + 'static>(
        &mut self,
        origin: ChangeOrigin,
        change: impl FnOnce(&mut Document) -> Result<T, SpecError> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<T, EditError>> {
        let changed = self.change(origin, change, cx);
        cx.background_spawn(async move {
            match changed.await {
                Some(outcome) => outcome.map_err(EditError::Spec),
                None => Err(EditError::Closed),
            }
        })
    }

    pub(crate) fn settle(&mut self, cx: &mut Context<Self>) -> Task<()> {
        self.flush_source(cx);
        let updates = self.updates.clone();
        let (answer, settled) = bounded(1);
        self.worker.run(move |head| {
            let _ = updates.try_send(Update {
                snapshot: None,
                origin: ChangeOrigin::Form,
                disk: head.disk.clone(),
                done: Box::new(move || {
                    let _ = answer.try_send(());
                }),
            });
        });
        cx.background_spawn(async move {
            let _ = settled.recv().await;
        })
    }

    fn report(&self, edited: Task<Result<(), EditError>>, cx: &mut Context<Self>) {
        cx.spawn(async move |document, cx| {
            if let Err(error) = edited.await {
                let _ = document.update(cx, |document, cx| document.fail(error.to_string(), cx));
            }
        })
        .detach();
    }

    pub(super) fn listen_for_updates(cx: &mut Context<Self>) -> Sender<Update> {
        let (sender, updates) = unbounded::<Update>();
        cx.spawn(async move |document, cx| {
            while let Ok(update) = updates.recv().await {
                if document.update(cx, |document, cx| document.accept(update, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        sender
    }

    fn accept(&mut self, update: Update, cx: &mut Context<Self>) {
        let is_new_report = self.follow_disk_report(update.disk);
        match update.snapshot {
            Some(snapshot) => self.show(snapshot, update.origin, cx),
            None if is_new_report => self.announce(DocumentEvent::StatusChanged, cx),
            None => {}
        }
        (update.done)();
    }

    fn show(&mut self, snapshot: Arc<Snapshot>, origin: ChangeOrigin, cx: &mut Context<Self>) {
        let is_edited = snapshot.revision != self.snapshot.revision;
        if !snapshot.is_dirty {
            self.saved = Arc::clone(&snapshot);
        }
        self.snapshot = snapshot;
        if is_edited {
            if let ChangeOrigin::Moved { from, to } = &origin {
                self.follow_move(from, to, cx);
            }
            self.announce(DocumentEvent::Changed(origin), cx);
            self.check_problems(cx);
            self.refresh_drafts(cx);
        }
        self.announce(DocumentEvent::StatusChanged, cx);
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/editing.rs"]
mod tests;
