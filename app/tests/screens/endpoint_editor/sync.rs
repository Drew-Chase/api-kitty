use serde_json::{Value, json};

use super::{Refresh, Sync};

fn old() -> Sync {
    Sync::new(Some(json!("Old")), "Old".into())
}

#[test]
fn an_untouched_field_follows_the_spec() {
    let mut sync = old();
    assert!(!sync.is_edited("Old"));
    assert_eq!(sync.refresh(Some(json!("New")), "Old"), Refresh::Show("New".into()));
    assert!(!sync.is_edited("New"));
    assert_eq!(sync.refresh(None, "New"), Refresh::Show(String::new()));
}

#[test]
fn typed_text_survives_other_edits() {
    let mut sync = old();
    assert_eq!(sync.refresh(Some(json!("Old")), "Mine"), Refresh::Keep);
    assert!(!sync.has_conflict());
    assert_eq!(sync.expected(), Some(json!("Old")));
}

#[test]
fn the_fields_own_edit_is_not_a_conflict() {
    let mut sync = old();
    sync.sending(Some(json!("Mine")));
    assert!(sync.is_sent("Mine"));
    assert_eq!(sync.refresh(Some(json!("Mine")), "Mine and more"), Refresh::Keep);
    sync.finished();
    assert!(!sync.has_conflict() && sync.is_edited("Mine and more"));
    assert_eq!(sync.expected(), Some(json!("Mine")));
}

#[test]
fn a_conflict_waits_for_an_answer() {
    let mut mine = old();
    mine.refresh(Some(json!("Theirs")), "Mine");
    assert!(mine.has_conflict());
    let mut theirs = mine.clone();
    mine.keep_typed();
    assert_eq!(mine.expected(), Some(json!("Theirs")));
    assert!(mine.is_edited("Mine") && !mine.has_conflict());
    assert_eq!(theirs.take_theirs(), Refresh::Show("Theirs".into()));
    assert!(!theirs.has_conflict());
}

#[test]
fn undoing_the_other_edit_ends_the_conflict() {
    let mut sync = old();
    sync.refresh(Some(json!("Theirs")), "Mine");
    sync.refresh(Some(json!("Old")), "Mine");
    assert!(!sync.has_conflict());
}

#[test]
fn values_the_field_cannot_show_are_not_editable() {
    let is_lossless = |written: Option<Value>, shown: &str| Sync::new(written, shown.into()).is_lossless();
    assert!(is_lossless(Some(json!("a")), "a") && is_lossless(None, "") && is_lossless(Some(json!(12)), "12"));
    assert!(!is_lossless(Some(json!("two\nlines")), "two lines"));
    assert!(!is_lossless(Some(json!({ "a": 1 })), ""));
}
