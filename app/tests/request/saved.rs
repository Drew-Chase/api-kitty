use kitten_storage::Uuid;
use serde_json::json;

use super::{SENT_BODY_LIMIT, SENT_LIMIT, SavedDrafts, SentRequest};
use crate::request::{RequestDraft, ServerSelection};

fn sent(body: String) -> SentRequest {
    let mut draft = RequestDraft::default();
    draft.body.text = body;
    SentRequest {
        id: Uuid::new_v4(),
        operation: "GET /cats".to_owned(),
        server: ServerSelection::default(),
        draft,
        hides_values: false,
    }
}

#[test]
fn keeps_a_limited_number_of_sent_requests() {
    let mut saved = SavedDrafts::default();
    let oldest = sent(String::new());
    let oldest_id = oldest.id;
    saved.remember_sent(oldest);
    for _ in 0..SENT_LIMIT {
        saved.remember_sent(sent(String::new()));
    }
    assert_eq!(saved.sent.len(), SENT_LIMIT);
    assert!(saved.sent(oldest_id).is_none());
}

#[test]
fn leaves_out_very_large_bodies() {
    let mut saved = SavedDrafts::default();
    saved.remember_sent(sent("x".repeat(SENT_BODY_LIMIT + 1)));
    assert!(saved.sent.is_empty());
}

#[test]
fn starts_over_when_the_stored_drafts_make_no_sense() {
    assert!(
        SavedDrafts::from_value(json!({ "operations": 5 }))
            .operations
            .is_empty()
    );
    assert!(SavedDrafts::from_value(json!({})).sent.is_empty());
}
