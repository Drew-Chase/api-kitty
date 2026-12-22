use gpui_kit::TestAppContext;

use super::{SourceMemory, show_line};
use crate::support::{SPEC, TestApp, at};

#[gpui_kit::test]
fn each_document_keeps_its_own_place(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let first = app.open_text(SPEC, cx);
    let memory = cx.update(|cx| SourceMemory::shared(&app.state, cx));
    let second = app.open(&app.write("second.yaml", SPEC), cx);
    cx.update(|cx| show_line(&app.state, &first, 5, cx));
    second.update(cx, |document, cx| document.reveal(at("/info"), cx));
    cx.run_until_parked();
    memory.update(cx, |memory, _| {
        assert_eq!(memory.cursor(first.entity_id()), 5);
        assert_eq!(memory.cursor(second.entity_id()), 2);
        assert_eq!(memory.take_jump(first.entity_id()), Some(5));
        assert_eq!(memory.take_jump(first.entity_id()), None);
    });
}
