use std::collections::{BTreeMap, VecDeque};

use kitten_storage::Uuid;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Redactor, RequestDraft, ServerSelection};

const SENT_LIMIT: usize = 50;
const SENT_BODY_LIMIT: usize = 64 * 1024;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SavedDrafts {
    pub server: ServerSelection,
    pub operations: BTreeMap<String, RequestDraft>,
    pub sent: VecDeque<SentRequest>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct SentRequest {
    pub id: Uuid,
    pub operation: String,
    pub server: ServerSelection,
    pub draft: RequestDraft,
    pub hides_values: bool,
}

impl SavedDrafts {
    pub fn from_value(value: Value) -> Self {
        serde_json::from_value(value).unwrap_or_else(|error| {
            tracing::warn!(line = error.line(), "saved drafts could not be read");
            Self::default()
        })
    }

    pub fn without_secrets(self, redactor: &Redactor) -> Self {
        let operations = self.operations.into_iter();
        Self {
            server: self.server.without_secrets(redactor),
            operations: operations
                .map(|(key, draft)| (key, redactor.draft(&draft).draft))
                .collect(),
            sent: self
                .sent
                .into_iter()
                .map(|sent| sent.without_secrets(redactor))
                .collect(),
        }
    }

    pub fn remember_sent(&mut self, sent: SentRequest) {
        if sent.draft.body.text.len() > SENT_BODY_LIMIT {
            return;
        }
        self.sent.push_front(sent);
        self.sent.truncate(SENT_LIMIT);
    }

    pub fn sent(&self, id: Uuid) -> Option<&SentRequest> {
        self.sent.iter().find(|sent| sent.id == id)
    }
}

impl SentRequest {
    fn without_secrets(self, redactor: &Redactor) -> Self {
        let redacted = redactor.draft(&self.draft);
        Self {
            server: self.server.without_secrets(redactor),
            hides_values: self.hides_values || redacted.hides_values,
            draft: redacted.draft,
            ..self
        }
    }
}

#[cfg(test)]
#[path = "../../tests/request/saved.rs"]
mod tests;
