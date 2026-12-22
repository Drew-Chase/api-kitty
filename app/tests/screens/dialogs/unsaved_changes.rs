use gpui_kit::TestAppContext;

use super::*;
use crate::support::{SPEC, TestApp, at};

#[gpui_kit::test]
fn the_question_names_the_spec_and_counts_changes(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        document.set(at("/paths/~1visits/post/summary"), "Book", cx);
        document.set(at("/components/schemas/Cat/title"), "Cat", cx);
    });
    cx.run_until_parked();
    let window = cx.add_window(|window, cx| {
        let state = app.state.clone();
        let documents = vec![document.clone()];
        UnsavedChangesDialog::before_quitting(state, documents, window, cx)
    });
    let dialog = window.root(cx).unwrap();
    dialog.read_with(cx, |dialog, _| {
        assert_eq!(dialog.title(), "Save changes to spec.yaml?");
        assert_eq!(
            dialog.explanation(),
            "You have 2 unsaved changes. Quitting without saving loses them."
        );
    });
}
