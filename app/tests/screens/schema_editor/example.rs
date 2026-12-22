use std::time::Duration;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::ExamplePanel;
use crate::support::{SPEC, TestApp, at, wait};

fn shown(panel: &Entity<ExamplePanel>, cx: &mut VisualTestContext) -> Option<String> {
    panel.read_with(cx, |panel, cx| {
        let text = panel.text.as_ref()?.read(cx).document().text().to_string();
        Some(text)
    })
}

#[gpui_kit::test]
fn the_example_follows_the_selected_schema_and_its_edits(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let state = app.state.clone();
    let (panel, cx) = cx.add_window_view(move |window, cx| ExamplePanel::new(state, window, cx));
    cx.run_until_parked();
    assert_eq!(shown(&panel, cx), None);
    document.update(cx, |document, cx| document.select_schema(Some("Cat".to_owned()), cx));
    cx.run_until_parked();
    assert!(shown(&panel, cx).unwrap().contains("Mochi"));
    let example = at("/components/schemas/Cat/properties/name/example");
    document.update(cx, |document, cx| document.set(example, "Biscuit", cx));
    wait(Duration::from_millis(300), cx);
    assert!(shown(&panel, cx).unwrap().contains("Biscuit"));
    document.update(cx, |document, cx| document.remove(at("/components/schemas/Cat"), cx));
    wait(Duration::from_millis(300), cx);
    assert_eq!(shown(&panel, cx), None);
}
