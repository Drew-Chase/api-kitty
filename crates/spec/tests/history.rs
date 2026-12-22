use super::{History, MAX_BYTES, MAX_STEPS};

#[test]
fn changes_next_to_similar_characters_are_restored() {
    let mut history = History::default();
    history.record("é aa", "è aaa");
    assert_eq!(history.undo("è aaa").unwrap(), "é aa");
    assert_eq!(history.redo("é aa").unwrap(), "è aaa");
}

#[test]
fn a_new_change_forgets_undone_ones() {
    let mut history = History::default();
    history.record("a", "b");
    history.undo("b");
    history.record("a", "c");
    assert_eq!(history.redo("c"), None);
    assert_eq!(history.undo("c").unwrap(), "a");
    assert_eq!(history.undo("a"), None);
}

#[test]
fn old_changes_are_dropped() {
    let mut history = History::default();
    let texts: Vec<_> = (0..MAX_STEPS + 10).map(|step| step.to_string()).collect();
    texts.windows(2).for_each(|pair| history.record(&pair[0], &pair[1]));
    assert_eq!(history.done.len(), MAX_STEPS);

    let large = "x".repeat(MAX_BYTES / 2);
    for _ in 0..3 {
        history.record("", &large);
    }
    assert!(history.bytes <= MAX_BYTES);
}
