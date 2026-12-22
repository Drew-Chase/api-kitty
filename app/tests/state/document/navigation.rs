use gpui_kit::TestAppContext;

use crate::state::DocumentEvent;
use crate::support::{SPEC, TestApp, book_visit, get_cat, record_events};

#[gpui_kit::test]
fn closing_a_request_shows_its_neighbor(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        document.open_operation(get_cat(), cx);
        document.open_operation(book_visit(), cx);
        document.open_operation(get_cat(), cx);
        assert_eq!(document.open_operations(), [get_cat(), book_visit()]);
        document.close_operation(&get_cat(), cx);
        assert_eq!(document.active_operation(), Some(&book_visit()));
        document.close_operation(&book_visit(), cx);
        assert_eq!(document.active_operation(), None);
    });
}

#[gpui_kit::test]
fn a_schema_is_selected_once(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, DocumentEvent>(&document, cx);
    document.update(cx, |document, cx| {
        document.select_schema(Some("Cat".to_owned()), cx);
        document.select_schema(Some("Cat".to_owned()), cx);
    });
    assert_eq!(*events.borrow(), [DocumentEvent::SchemaSelected]);
}
