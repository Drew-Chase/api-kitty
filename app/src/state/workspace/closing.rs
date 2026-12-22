use std::future::Future;

use gpui_kit::{Context, Entity, Task};

use super::{Workspace, WorkspaceEvent};
use crate::state::{OpenDocument, SaveOutcome};

impl Workspace {
    pub fn request_close(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) {
        let settled = document.update(cx, |document, cx| document.settle(cx));
        let document = document.clone();
        cx.spawn(async move |workspace, cx| {
            settled.await;
            let _ = workspace.update(cx, |workspace, cx| {
                if document.read(cx).is_dirty() {
                    workspace.announce(WorkspaceEvent::ConfirmClose(document.clone()), cx);
                } else {
                    workspace.close_without_saving(&document, cx);
                }
            });
        })
        .detach();
    }

    pub fn save_and_close(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) {
        let saving = self.save(document, cx);
        let document = document.clone();
        cx.spawn(async move |workspace, cx| {
            if saving.await == SaveOutcome::Saved {
                let _ = workspace.update(cx, |workspace, cx| workspace.request_close(&document, cx));
            }
        })
        .detach();
    }

    pub fn close_without_saving(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) {
        let id = document.entity_id();
        let Some(index) = self.documents().position(|open| open.entity_id() == id) else {
            return;
        };
        document.update(cx, |document, cx| document.save_local_data(cx));
        self.documents.remove(index);
        self.announce(WorkspaceEvent::DocumentClosed(id), cx);
        if self.active == Some(id) {
            let neighbor = self.documents.get(index).or(self.documents.last());
            let neighbor = neighbor.map(|entry| entry.document.entity_id());
            self.set_active(neighbor, cx);
        }
    }

    pub fn unsaved_documents(&self, cx: &Context<Self>) -> Vec<Entity<OpenDocument>> {
        let unsaved = self.documents().filter(|document| document.read(cx).is_dirty());
        unsaved.cloned().collect()
    }

    pub fn request_quit(&mut self, cx: &mut Context<Self>) {
        let settled = self.settle_all(cx);
        cx.spawn(async move |workspace, cx| {
            for settled in settled {
                settled.await;
            }
            let _ = workspace.update(cx, |workspace, cx| {
                let unsaved = workspace.unsaved_documents(cx);
                if unsaved.is_empty() {
                    cx.quit();
                } else {
                    workspace.announce(WorkspaceEvent::ConfirmQuit(unsaved), cx);
                }
            });
        })
        .detach();
    }

    pub fn save_all_and_quit(&mut self, cx: &mut Context<Self>) {
        let unsaved = self.unsaved_documents(cx);
        cx.spawn(async move |workspace, cx| {
            for document in unsaved {
                let Ok(saving) = workspace.update(cx, |workspace, cx| workspace.save(&document, cx)) else {
                    return;
                };
                if saving.await != SaveOutcome::Saved {
                    return;
                }
            }
            let _ = workspace.update(cx, |workspace, cx| workspace.request_quit(cx));
        })
        .detach();
    }

    fn settle_all(&mut self, cx: &mut Context<Self>) -> Vec<Task<()>> {
        self.documents
            .iter()
            .map(|entry| entry.document.update(cx, |document, cx| document.settle(cx)))
            .collect()
    }

    pub(super) fn finish_writing(&mut self, cx: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        for entry in &self.documents {
            entry.document.update(cx, |document, cx| document.save_local_data(cx));
        }
        let files = self.services.files.run(|_| ());
        let secrets = self.services.secrets.run(|_| ());
        async move {
            files.wait().await;
            secrets.wait().await;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/state/workspace/closing.rs"]
mod tests;
