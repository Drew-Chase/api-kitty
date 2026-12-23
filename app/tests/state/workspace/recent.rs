use gpui_kit::TestAppContext;

use crate::support::{SPEC, TestApp};

#[gpui_kit::test]
fn a_display_name_is_remembered(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(&format!("{SPEC}x-apikitten-name: Cat API\n"), cx);
    app.state.workspace.read_with(cx, |workspace, _| {
        assert_eq!(workspace.recent()[0].name.as_deref(), Some("Cat API"));
    });
}

#[gpui_kit::test]
fn opened_files_are_remembered_with_their_details(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let path = app.path("spec.yaml");
    app.state.workspace.read_with(cx, |workspace, _| {
        let [recent] = workspace.recent() else {
            panic!("one file is expected")
        };
        assert_eq!((recent.title.as_str(), recent.endpoint_count), ("Whiskers", Some(2)));
        assert!(recent.path == path && !recent.is_missing);
    });

    std::fs::remove_file(&path).unwrap();
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.refresh_recent(cx));
    cx.run_until_parked();
    assert!(
        app.state
            .workspace
            .read_with(cx, |workspace, _| workspace.recent()[0].is_missing)
    );

    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.forget_recent(&path, cx));
    cx.run_until_parked();
    assert!(
        app.state
            .workspace
            .read_with(cx, |workspace, _| workspace.recent().is_empty())
    );
}
