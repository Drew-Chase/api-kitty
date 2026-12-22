use std::time::Duration;

use gpui_kit::{AppContext, Entity, TestAppContext};

use super::*;
use crate::support::{SPEC, TestApp, at, wait, wait_until};

fn text(status: &Entity<StatusBar>, cx: &mut TestAppContext) -> String {
    status.update(cx, |status, cx| status.message(cx).text)
}

#[gpui_kit::test]
fn the_message_follows_the_spec(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let status = cx.update(|cx| cx.new(|cx| StatusBar::new(app.state.clone(), cx)));
    assert_eq!(text(&status, cx), "No spec open");
    let document = app.open_text(SPEC, cx);
    assert_eq!(text(&status, cx), "All changes saved");
    let summary = at("/paths/~1visits/post/summary");
    document.update(cx, |document, cx| document.set(summary, "Book", cx));
    cx.run_until_parked();
    assert_eq!(text(&status, cx), "Unsaved changes");
    wait(Duration::from_secs(1), cx);
    assert_eq!(text(&status, cx), "Unsaved changes in 1 endpoint");
    status.update(cx, |status, cx| status.show_question(true, cx));
    assert_eq!(text(&status, cx), "Unsaved changes");
}

#[gpui_kit::test]
fn the_schemas_view_counts_uses(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let status = cx.update(|cx| cx.new(|cx| StatusBar::new(app.state.clone(), cx)));
    let document = app.open_text(SPEC, cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.show_view(View::Schemas, cx));
    document.update(cx, |document, cx| document.select_schema(Some("Cat".to_owned()), cx));
    wait_until(cx, |cx| text(&status, cx) == "Cat is used in 2 places");
}
