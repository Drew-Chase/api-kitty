use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, EventEmitter, Task};

use super::OperationKey;
use crate::request::RequestDraft;
use crate::response::{Answer, SendFailure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    DraftEdited,
    DraftReplaced,
    ExchangeChanged,
}

#[derive(Clone, Default)]
pub enum Exchange {
    #[default]
    Idle,
    Sending {
        started_at: Instant,
    },
    Answered(Arc<Answer>),
    Failed(SendFailure),
}

pub struct RequestSession {
    key: OperationKey,
    draft: Option<RequestDraft>,
    exchange: Exchange,
    running: Option<Task<()>>,
    is_edited: bool,
    pub(super) sends_when_ready: bool,
}

impl EventEmitter<SessionEvent> for RequestSession {}

impl RequestSession {
    pub(super) fn new(key: OperationKey) -> Self {
        Self {
            key,
            draft: None,
            exchange: Exchange::Idle,
            running: None,
            is_edited: false,
            sends_when_ready: false,
        }
    }

    pub fn key(&self) -> &OperationKey {
        &self.key
    }

    pub fn draft(&self) -> Option<&RequestDraft> {
        self.draft.as_ref()
    }

    pub fn exchange(&self) -> &Exchange {
        &self.exchange
    }

    pub fn is_sending(&self) -> bool {
        matches!(self.exchange, Exchange::Sending { .. })
    }

    pub fn answer(&self) -> Option<&Arc<Answer>> {
        match &self.exchange {
            Exchange::Answered(answer) => Some(answer),
            _ => None,
        }
    }

    pub fn edit_draft(&mut self, change: impl FnOnce(&mut RequestDraft), cx: &mut Context<Self>) {
        let Some(draft) = &mut self.draft else { return };
        change(draft);
        self.is_edited = true;
        cx.emit(SessionEvent::DraftEdited);
        cx.notify();
    }

    pub(super) fn replace_draft(&mut self, draft: RequestDraft, cx: &mut Context<Self>) {
        self.is_edited = true;
        self.show_draft(draft, cx);
    }

    pub(super) fn is_edited(&self) -> bool {
        self.is_edited
    }

    pub(super) fn forget_edits(&mut self) {
        self.is_edited = false;
    }

    fn show_draft(&mut self, draft: RequestDraft, cx: &mut Context<Self>) {
        self.draft = Some(draft);
        cx.emit(SessionEvent::DraftReplaced);
        cx.notify();
    }

    pub(super) fn follow_spec(&mut self, fresh: RequestDraft, stored: Option<RequestDraft>, cx: &mut Context<Self>) {
        if self.draft.is_none() && stored.is_some() {
            self.is_edited = true;
        }
        let known = self.draft.clone().or(stored).filter(|_| self.is_edited);
        let wanted = known.map_or(fresh.clone(), |known| known.following_spec(fresh));
        if self.draft.as_ref() != Some(&wanted) {
            self.show_draft(wanted, cx);
        }
    }

    pub(super) fn rename(&mut self, key: OperationKey) {
        self.key = key;
    }

    pub(super) fn begin(&mut self, started_at: Instant, running: Task<()>, cx: &mut Context<Self>) {
        self.running = Some(running);
        self.show_exchange(Exchange::Sending { started_at }, cx);
    }

    pub(super) fn finish(&mut self, exchange: Exchange, cx: &mut Context<Self>) {
        if let Some(finished) = self.running.take() {
            finished.detach();
        }
        self.show_exchange(exchange, cx);
    }

    pub(super) fn stop(&mut self, failure: SendFailure, cx: &mut Context<Self>) {
        self.running = None;
        self.show_exchange(Exchange::Failed(failure), cx);
    }

    fn show_exchange(&mut self, exchange: Exchange, cx: &mut Context<Self>) {
        self.exchange = exchange;
        cx.emit(SessionEvent::ExchangeChanged);
        cx.notify();
    }
}
