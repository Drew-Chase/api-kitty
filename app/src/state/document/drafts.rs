use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, AppContext, Context};
use kitten_http::Secret;
use kitten_storage::{SpecKey, StorageError};

use super::{DocumentEvent, OpenDocument};
use crate::request::{
    ActiveServer, BodySource, CredentialSlot, Redactor, RequestDraft, SavedDrafts, credential_slots, fill_body,
    prefill, secret_values,
};
use crate::state::OperationKey;
use crate::worker::Reply;

const SAVE_DELAY: Duration = Duration::from_secs(1);

impl OpenDocument {
    pub fn fill_body(&mut self, key: &OperationKey, content_type: &str, source: BodySource, cx: &mut Context<Self>) {
        let Some(operation) = self.outline().operation(key).cloned() else {
            return;
        };
        let session = self.session(key, cx).downgrade();
        let snapshot = Arc::clone(&self.snapshot);
        let content_type = content_type.to_owned();
        let filling = cx.background_spawn(async move {
            let spec = &snapshot.document;
            fill_body(spec, &operation, &content_type, &source)
        });
        cx.spawn(async move |document, cx| {
            let body = filling.await;
            let _ = session.update(cx, |session, cx| {
                let Some(mut draft) = session.draft().cloned() else {
                    return;
                };
                draft.body = body;
                session.replace_draft(draft, cx);
            });
            let _ = document.update(cx, |document, cx| document.save_drafts_soon(cx));
        })
        .detach();
    }

    pub fn reset_draft(&mut self, key: &OperationKey, cx: &mut Context<Self>) {
        let session = self.session(key, cx);
        session.update(cx, |session, _| session.forget_edits());
        self.drafts.operations.remove(&key.to_string());
        self.save_drafts_soon(cx);
        self.refresh_draft(key, cx);
    }

    pub(super) fn refresh_drafts(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<_> = self.sessions.keys().cloned().collect();
        for key in keys {
            self.refresh_draft(&key, cx);
        }
    }

    pub(super) fn refresh_draft(&mut self, key: &OperationKey, cx: &mut Context<Self>) {
        let Some(operation) = self.outline().operation(key).cloned() else {
            return;
        };
        let snapshot = Arc::clone(&self.snapshot);
        let key = key.clone();
        cx.spawn(async move |document, cx| {
            let revision = snapshot.revision;
            let filling = cx.background_spawn(async move { prefill(&snapshot.document, &operation) });
            let fresh = filling.await;
            let _ = document.update(cx, |document, cx| {
                if document.snapshot.revision == revision {
                    document.show_fresh_draft(&key, fresh, cx);
                }
            });
        })
        .detach();
    }

    fn show_fresh_draft(&mut self, key: &OperationKey, fresh: RequestDraft, cx: &mut Context<Self>) {
        let Some(session) = self.sessions.get(key).cloned() else {
            return;
        };
        let stored = self.drafts.operations.get(&key.to_string()).cloned();
        let sends = session.update(cx, |session, cx| {
            session.follow_spec(fresh, stored, cx);
            std::mem::take(&mut session.sends_when_ready)
        });
        if sends {
            self.send(key, cx);
        }
    }

    pub(super) fn save_drafts_soon(&mut self, cx: &mut Context<Self>) {
        let delay = cx.background_executor().timer(SAVE_DELAY);
        self.drafts_timer = Some(cx.spawn(async move |document, cx| {
            delay.await;
            let _ = document.update(cx, |document, cx| document.save_drafts(cx));
        }));
    }

    pub(super) fn save_drafts(&mut self, cx: &mut Context<Self>) {
        if let Some(timer) = self.drafts_timer.take() {
            timer.detach();
        }
        self.collect_drafts(cx);
        let Some(path) = self.local_path.clone() else { return };
        let drafts = self.drafts.clone();
        let secrets = self.known_secrets(cx);
        let saved = self.services.files.run(move |storage| {
            let drafts = drafts.without_secrets(&Redactor::new(&secrets));
            let value = serde_json::to_value(&drafts).map_err(|source| StorageError::Encode {
                path: path.clone(),
                source,
            })?;
            storage.save_drafts(&SpecKey::for_path(&path), &value)
        });
        self.report_storage(saved, "Your request values were not kept", cx);
    }

    fn collect_drafts(&mut self, cx: &mut Context<Self>) {
        self.drafts.server = self.server.clone();
        for (key, session) in &self.sessions {
            let session = session.read(cx);
            match session.draft().filter(|_| session.is_edited()) {
                Some(draft) => self.drafts.operations.insert(key.to_string(), draft.clone()),
                None => self.drafts.operations.remove(&key.to_string()),
            };
        }
    }

    pub(crate) fn known_secrets(&self, cx: &App) -> Vec<Secret> {
        secret_values(self.vault.read(cx).credentials())
    }

    pub(super) fn report_storage(
        &self,
        written: Reply<Result<(), StorageError>>,
        what: &'static str,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |document, cx| {
            if let Some(Err(error)) = written.wait().await {
                let _ = document.update(cx, |document, cx| document.fail(format!("{what}: {error}"), cx));
            }
        })
        .detach();
    }

    pub(crate) fn save_local_data(&mut self, cx: &mut Context<Self>) {
        self.vault.update(cx, |vault, cx| vault.save(cx));
        if self.drafts_timer.is_some() {
            self.save_drafts(cx);
        }
    }

    pub fn reachable_slots(&self) -> Vec<CredentialSlot> {
        let mut slots = self.credential_slots();
        if let Some(url) = &self.server.custom_url {
            let custom = ActiveServer {
                template: url.clone(),
                address: url.clone(),
                label: String::new(),
                is_custom: true,
            };
            let scope = custom.secret_scope();
            let schemes = self.outline().security_schemes.iter();
            slots.extend(schemes.flat_map(|scheme| credential_slots(scheme, &scope)));
        }
        slots
    }

    pub fn forget_local_data(&mut self, cx: &mut Context<Self>) {
        let slots = self.reachable_slots();
        self.vault.update(cx, |vault, cx| vault.forget(slots, cx));
        self.drafts = SavedDrafts::default();
        self.server = self.drafts.server.clone();
        self.drafts_timer = None;
        self.sent_drafts.clear();
        self.history.clear();
        for session in self.sessions.values() {
            session.update(cx, |session, _| session.forget_edits());
        }
        self.refresh_drafts(cx);
        if let Some(path) = self.local_path.clone() {
            let files = &self.services.files;
            let forgotten = files.run(move |storage| storage.forget_spec(&SpecKey::for_path(&path)));
            self.report_storage(forgotten, "Local data was not deleted", cx);
        }
        self.announce(DocumentEvent::ServerChanged, cx);
        self.announce(DocumentEvent::HistoryChanged, cx);
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/drafts.rs"]
mod tests;
