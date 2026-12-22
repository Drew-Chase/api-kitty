use gpui_kit::TestAppContext;
use kitten_spec::Method;

use super::{ChangeKind, ChangedPlace, UnsavedChange};
use crate::state::OperationKey;
use crate::support::{SPEC, TestApp, at, book_visit, get_cat};

fn change(place: ChangedPlace, kind: ChangeKind) -> UnsavedChange {
    UnsavedChange { place, kind }
}

#[gpui_kit::test]
fn lists_what_would_be_lost(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    assert!(document.read_with(cx, |document, _| document.unsaved_changes().is_empty()));
    document.update(cx, |document, cx| {
        document.set(at("/paths/~1cats~1{catId}/get/summary"), "Find a cat", cx);
        document.edit(|spec| spec.add_operation("/treats", Method::Get).map(|_| ()), cx);
        document.remove(at("/components/schemas/Cat"), cx);
        document.set(at("/info/title"), "New", cx);
    });
    cx.run_until_parked();
    let treats = OperationKey::new(Method::Get, "/treats");
    document.read_with(cx, |document, _| {
        assert!(document.is_operation_changed(&get_cat()));
        assert!(document.is_operation_changed(&treats));
        assert!(!document.is_operation_changed(&book_visit()));
    });
    let expected = [
        change(ChangedPlace::Operation(get_cat()), ChangeKind::Changed),
        change(ChangedPlace::Operation(treats), ChangeKind::Added),
        change(ChangedPlace::Schema("Cat".to_owned()), ChangeKind::Removed),
        change(ChangedPlace::Elsewhere, ChangeKind::Changed),
    ];
    assert_eq!(
        document.read_with(cx, |document, _| document.unsaved_changes()),
        expected
    );
}

#[gpui_kit::test]
fn a_changed_comment_is_still_a_change(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        document.type_source(SPEC.replace("# local", "# mine"), cx)
    });
    let expected = [change(ChangedPlace::Elsewhere, ChangeKind::Changed)];
    assert_eq!(
        document.read_with(cx, |document, _| document.unsaved_changes()),
        expected
    );
}
