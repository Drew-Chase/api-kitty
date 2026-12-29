use std::path::PathBuf;
use std::sync::Arc;

use kitten_spec::{Document, SpecError};
use serde_json::json;
use tempfile::TempDir;

use super::Head;
use crate::state::{ChangeOrigin, DiskState, Snapshot};
use crate::support::{SPEC, at};

fn open() -> (TempDir, PathBuf, Head) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("spec.yaml");
    std::fs::write(&path, SPEC).unwrap();
    let document = Document::open(&path).unwrap();
    let mut head = Head::new(Arc::new(Snapshot::new(document, 0)));
    look_until_settled(&mut head);
    (folder, path, head)
}

fn look_until_settled(head: &mut Head) -> bool {
    (0..10)
        .map(|_| head.look(true))
        .find(|look| look.is_settled)
        .expect("the file settles")
        .is_loaded
}

fn titled(title: &str) -> String {
    SPEC.replace("Whiskers", title)
}

fn title(head: &Head) -> &str {
    &head.current.outline.title
}

#[test]
fn a_file_that_is_still_being_written_is_left_alone() {
    let (_folder, path, mut head) = open();
    for length in [40, 80, 160] {
        std::fs::write(&path, &titled("Theirs")[..length]).unwrap();
        let look = head.look(true);
        assert!(!look.is_settled && !look.is_loaded);
        assert_eq!(title(&head), "Whiskers");
    }
    std::fs::write(&path, titled("Theirs")).unwrap();
    assert!(look_until_settled(&mut head));
    assert_eq!(title(&head), "Theirs");
    assert_eq!(head.current.revision, 1);
}

#[test]
fn saving_is_not_mistaken_for_a_change_by_another_program() {
    let (_folder, _path, mut head) = open();
    head.apply(|spec| spec.set(&at("/info/title"), json!("Mine"))).unwrap();
    head.write(Document::save).unwrap();
    let revision = head.current.revision;
    assert!(!look_until_settled(&mut head));
    assert_eq!(head.current.revision, revision);
    assert_eq!(head.disk.state, DiskState::InSync);
}

#[test]
fn typing_that_crosses_a_reload_never_replaces_the_file_unasked() {
    let (_folder, path, mut head) = open();
    let theirs = titled("Theirs longer");
    std::fs::write(&path, &theirs).unwrap();
    assert!(look_until_settled(&mut head));

    head.type_source(titled("Mine"), 0);
    assert_eq!(head.origin_or(ChangeOrigin::Source), ChangeOrigin::Disk);
    assert_eq!(title(&head), "Mine");
    assert_eq!(head.disk.state, DiskState::Changed);
    assert!(matches!(head.write(Document::save), Err(SpecError::ChangedOnDisk(_))));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs);

    head.write(Document::overwrite).unwrap();
    head.type_source(titled("Later"), head.current.revision);
    assert_eq!(head.origin_or(ChangeOrigin::Source), ChangeOrigin::Source);
    head.write(Document::save).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), titled("Later"));
}

#[test]
fn text_waiting_to_be_applied_holds_back_a_reload() {
    let (_folder, path, mut head) = open();
    std::fs::write(&path, titled("Theirs longer")).unwrap();
    head.look(false);
    assert!(head.look(false).is_settled);
    assert_eq!(head.disk.state, DiskState::Changed);
    assert_eq!(title(&head), "Whiskers");
    assert!(look_until_settled(&mut head));
    assert_eq!(title(&head), "Theirs longer");
}
