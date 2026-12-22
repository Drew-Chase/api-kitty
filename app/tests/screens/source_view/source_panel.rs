use std::time::Duration;

use gpui_kit::TestAppContext;

use super::SourcePanel;
use crate::support::{SPEC, TestApp, wait};

const SOURCE_DELAY: Duration = Duration::from_millis(300);

#[gpui_kit::test]
fn switching_documents_keeps_what_was_typed_in_each(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let first = app.open_text(SPEC, cx);
    let state = app.state.clone();
    let (panel, cx) = cx.add_window_view(|window, cx| SourcePanel::new(state, window, cx));
    let buffer = panel.read_with(cx, |panel, _| panel.active_buffer().unwrap().clone());
    buffer.update_in(cx, |buffer, window, cx| {
        buffer
            .editor()
            .update(cx, |editor, cx| editor.insert("# kept\n", window, cx));
    });
    let second = app.open(&app.write("second.yaml", SPEC), cx);
    wait(SOURCE_DELAY, cx);

    first.read_with(cx, |document, _| {
        assert!(document.spec().text().starts_with("# kept\n"))
    });
    second.read_with(cx, |document, _| assert_eq!(document.spec().text(), SPEC));
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.activate(&first, cx));
    cx.run_until_parked();
    panel.read_with(cx, |panel, cx| {
        let editor = panel.active_buffer().unwrap().read(cx).editor().read(cx);
        assert!(editor.value().starts_with("# kept\n"));
        assert_eq!(editor.cursor(), "# kept\n".len());
    });
}
