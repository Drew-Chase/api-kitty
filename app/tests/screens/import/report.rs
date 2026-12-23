use std::collections::HashSet;

use kitten_import::{Note, NoteKind, Report};

use super::{Line, lines};
use crate::state::{ImportResult, OpenedSpec};

fn result(notes: &[(NoteKind, &str)]) -> ImportResult {
    let notes = notes.iter().map(|(kind, detail)| Note {
        kind: *kind,
        place: "Cats".to_owned(),
        detail: (*detail).to_owned(),
    });
    ImportResult {
        name: "Whiskers".to_owned(),
        outcome: Ok(OpenedSpec {
            report: Report {
                requests: 3,
                endpoints: 1,
                notes: notes.collect(),
            },
            saved: Err("The disk is full.".to_owned()),
        }),
    }
}

#[test]
fn notes_are_grouped_and_shown_when_expanded() {
    let results = [result(&[
        (NoteKind::SecretLeftOut, "token"),
        (NoteKind::NeedsAttention, "address"),
        (NoteKind::SecretLeftOut, "password"),
    ])];
    let closed = lines(&results, &HashSet::new());
    let group = |kind, count, expanded| Line::Group {
        result: 0,
        kind,
        count,
        expanded,
    };
    let title = Line::Collection {
        name: "Whiskers".to_owned(),
        summary: "1 endpoint from 3 requests".to_owned(),
        file: Some(Err("Open, but not saved. The disk is full.".to_owned())),
        failed: false,
    };
    let attention = group(NoteKind::NeedsAttention, 1, false);
    assert_eq!(closed, [title, attention, group(NoteKind::SecretLeftOut, 2, false)]);
    let open = lines(&results, &HashSet::from([(0, NoteKind::SecretLeftOut)]));
    assert_eq!(open.len(), 5);
    assert_eq!(open[2], group(NoteKind::SecretLeftOut, 2, true));
    assert!(matches!(&open[4], Line::Note { detail, .. } if detail == "password"));
}

#[test]
fn a_failure_shows_its_reason() {
    let results = [ImportResult {
        name: "Broken".to_owned(),
        outcome: Err("It can't be read.".to_owned()),
    }];
    assert_eq!(
        lines(&results, &HashSet::new()),
        [Line::Collection {
            name: "Broken".to_owned(),
            summary: "It can't be read.".to_owned(),
            file: None,
            failed: true,
        }]
    );
}
