use gpui_kit::TestAppContext;
use serde_json::json;

use crate::state::View;
use crate::support::TestApp;

#[gpui_kit::test]
fn each_view_keeps_its_own_layout(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.state.workspace.update(cx, |workspace, cx| {
        workspace.save_layout(View::Send, json!({ "left": 240 }), cx)
    });
    let app = app.restart(cx);
    let load = |view, cx: &mut TestAppContext| {
        let loading = app
            .state
            .workspace
            .update(cx, |workspace, cx| workspace.load_layout(view, cx));
        cx.foreground_executor().block_test(loading)
    };
    assert_eq!(load(View::Send, cx), Some(json!({ "left": 240 })));
    assert_eq!(load(View::Source, cx), None);
}
