use std::sync::Arc;

use gpui_kit::Context;
use kitten_spec::{Operation, Parameter};
use kitten_storage::{HISTORY_LIMIT, HistoryEntry, SpecKey, Uuid};

use super::{DocumentEvent, OpenDocument};
use crate::request::{FieldDraft, ParameterDraft, RequestDraft, SentRequest, SentValue, find_sent_operation};
use crate::state::OperationKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resend {
    Sent,
    NeedsReview,
    NotInSpec,
}

impl OpenDocument {
    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        self.sent_drafts.clear();
        self.drafts.sent.clear();
        self.save_drafts(cx);
        if let Some(path) = self.local_path.clone() {
            let files = &self.services.files;
            let cleared = files.run(move |storage| storage.clear_history(&SpecKey::for_path(&path)));
            self.report_storage(cleared, "History was not cleared", cx);
        }
        self.announce(DocumentEvent::HistoryChanged, cx);
    }

    pub fn resend(&mut self, id: Uuid, cx: &mut Context<Self>) -> Resend {
        if let Some(sent) = self.drafts.sent(id).cloned() {
            return self.resend_exactly(sent, cx);
        }
        let entry = self.history.iter().find(|entry| entry.id == id).cloned();
        entry.map_or(Resend::NotInSpec, |entry| self.prepare_from_entry(&entry, cx))
    }

    fn resend_exactly(&mut self, sent: SentRequest, cx: &mut Context<Self>) -> Resend {
        let key = sent.operation.parse::<OperationKey>().ok();
        let Some(key) = key.filter(|key| self.outline().operation(key).is_some()) else {
            return Resend::NotInSpec;
        };
        let exact = self.sent_drafts.get(&sent.id).cloned();
        let needs_review = sent.hides_values && exact.is_none();
        self.server = sent.server;
        self.server_changed(cx);
        self.show_draft(&key, exact.unwrap_or(sent.draft), cx);
        if needs_review {
            return Resend::NeedsReview;
        }
        self.send(&key, cx);
        Resend::Sent
    }

    fn prepare_from_entry(&mut self, entry: &HistoryEntry, cx: &mut Context<Self>) -> Resend {
        let snapshot = Arc::clone(&self.snapshot);
        let operations = &snapshot.outline.operations;
        let Some(found) = find_sent_operation(operations, &entry.method, &entry.path) else {
            return Resend::NotInSpec;
        };
        let key = OperationKey::of(found.operation);
        let session = self.session(&key, cx);
        let mut draft = session.read(cx).draft().cloned().unwrap_or_default();
        draft.extra_query.clear();
        for value in found.values {
            write_value(&mut draft, found.operation, value);
        }
        self.show_draft(&key, draft, cx);
        Resend::NeedsReview
    }

    fn show_draft(&mut self, key: &OperationKey, draft: RequestDraft, cx: &mut Context<Self>) {
        self.open_operation(key.clone(), cx);
        let session = self.session(key, cx);
        session.update(cx, |session, cx| session.replace_draft(draft, cx));
        self.save_drafts_soon(cx);
        self.refresh_draft(key, cx);
    }

    pub(super) fn add_history(
        &mut self,
        entry: HistoryEntry,
        sent: SentRequest,
        exact: RequestDraft,
        cx: &mut Context<Self>,
    ) {
        self.sent_drafts.insert(entry.id, exact);
        self.drafts.remember_sent(sent);
        self.sent_drafts.retain(|id, _| self.drafts.sent(*id).is_some());
        self.history.insert(0, entry.clone());
        self.history.truncate(HISTORY_LIMIT);
        if let Some(path) = self.local_path.clone() {
            let files = &self.services.files;
            let added = files.run(move |storage| storage.add_history(&SpecKey::for_path(&path), entry));
            self.report_storage(added, "The request was not added to the history", cx);
        }
        self.save_drafts_soon(cx);
        self.announce(DocumentEvent::HistoryChanged, cx);
    }

    pub(super) fn copy_history(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.local_path.clone() else { return };
        let entries = self.history.clone();
        let copied = self.services.files.run(move |storage| {
            let key = SpecKey::for_path(&path);
            let known = storage.history(&key);
            let is_new = |entry: &HistoryEntry| known.iter().all(|known| known.id != entry.id);
            let mut new_entries = entries.into_iter().filter(is_new);
            new_entries.try_for_each(|entry| storage.add_history(&key, entry))
        });
        self.report_storage(copied, "The history was not copied to the new file", cx);
    }
}

fn write_value(draft: &mut RequestDraft, operation: &Operation, sent: SentValue) {
    let SentValue { location, name, value } = sent;
    let is_described = |parameter: &Parameter| parameter.location == location && parameter.name == name;
    if !operation.parameters.iter().any(is_described) {
        draft.extra_query.push(FieldDraft::new(name, value));
    } else if let Some(parameter) = draft.parameter_mut(location, &name) {
        parameter.enabled = true;
        parameter.value = value;
    } else {
        draft.parameters.push(ParameterDraft {
            name,
            location,
            value,
            enabled: true,
            sensitive: false,
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/history.rs"]
mod tests;
