use gpui_kit::{AppContext, Context, Entity};
use kitten_spec::Pointer;

use super::{DocumentEvent, OpenDocument};
use crate::state::{OperationKey, RequestSession, SessionEvent};

impl OpenDocument {
    pub fn open_operations(&self) -> &[OperationKey] {
        &self.open_operations
    }

    pub fn active_operation(&self) -> Option<&OperationKey> {
        self.active_operation.as_ref()
    }

    pub fn active_session(&self) -> Option<&Entity<RequestSession>> {
        self.sessions.get(self.active_operation.as_ref()?)
    }

    pub fn session(&mut self, key: &OperationKey, cx: &mut Context<Self>) -> Entity<RequestSession> {
        if let Some(session) = self.sessions.get(key) {
            return session.clone();
        }
        let session = cx.new(|_| RequestSession::new(key.clone()));
        let edits = cx.subscribe(&session, |document, _, event, cx| {
            if *event == SessionEvent::DraftEdited {
                document.save_drafts_soon(cx);
            }
        });
        self.subscriptions.push(edits);
        self.sessions.insert(key.clone(), session.clone());
        self.refresh_draft(key, cx);
        session
    }

    pub fn open_operation(&mut self, key: OperationKey, cx: &mut Context<Self>) {
        self.session(&key, cx);
        if !self.open_operations.contains(&key) {
            self.open_operations.push(key.clone());
            self.announce(DocumentEvent::OpenOperationsChanged, cx);
        }
        self.activate(Some(key), cx);
    }

    pub fn close_operation(&mut self, key: &OperationKey, cx: &mut Context<Self>) {
        let Some(index) = self.open_operations.iter().position(|open| open == key) else {
            return;
        };
        self.open_operations.remove(index);
        self.announce(DocumentEvent::OpenOperationsChanged, cx);
        if self.active_operation.as_ref() == Some(key) {
            let neighbor = self.open_operations.get(index).or(self.open_operations.last());
            self.activate(neighbor.cloned(), cx);
        }
    }

    fn activate(&mut self, key: Option<OperationKey>, cx: &mut Context<Self>) {
        if self.active_operation != key {
            self.active_operation = key;
            self.announce(DocumentEvent::ActiveOperationChanged, cx);
        }
    }

    pub(super) fn follow_move(&mut self, from: &OperationKey, to: &OperationKey, cx: &mut Context<Self>) {
        if let Some(session) = self.sessions.remove(from) {
            session.update(cx, |session, _| session.rename(to.clone()));
            self.sessions.insert(to.clone(), session);
        }
        if let Some(draft) = self.drafts.operations.remove(&from.to_string()) {
            self.drafts.operations.insert(to.to_string(), draft);
        }
        let open = self.open_operations.iter_mut().chain(self.active_operation.as_mut());
        for key in open.filter(|key| *key == from) {
            *key = to.clone();
        }
        self.save_drafts_soon(cx);
    }

    pub fn selected_schema(&self) -> Option<&str> {
        self.selected_schema.as_deref()
    }

    pub fn select_schema(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        if self.selected_schema != name {
            self.selected_schema = name;
            self.announce(DocumentEvent::SchemaSelected, cx);
        }
    }

    pub fn reveal(&mut self, at: Pointer, cx: &mut Context<Self>) {
        self.announce(DocumentEvent::Reveal(at), cx);
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/navigation.rs"]
mod tests;
