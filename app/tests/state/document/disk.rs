use std::time::Duration;

use gpui_kit::TestAppContext;

use super::DiskState;
use crate::support::{SPEC, TestApp, wait};

const INTERVAL: Duration = Duration::from_secs(2);

#[gpui_kit::test]
fn notices_changes_made_by_other_programs(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let state = |cx: &mut TestAppContext| document.read_with(cx, |document, _| document.disk_state());
    wait(INTERVAL, cx);
    assert_eq!(state(cx), DiskState::InSync);

    app.write("spec.yaml", &SPEC.replace("Whiskers", "Elsewhere"));
    wait(INTERVAL, cx);
    assert_eq!(state(cx), DiskState::Changed);

    document.update(cx, |document, cx| document.reload(cx));
    cx.run_until_parked();
    assert_eq!(state(cx), DiskState::InSync);
    document.read_with(cx, |document, _| {
        assert_eq!(document.outline().title, "Elsewhere");
        assert!(!document.is_dirty());
    });

    std::fs::remove_file(app.path("spec.yaml")).unwrap();
    document.update(cx, |document, cx| document.check_disk(cx));
    cx.run_until_parked();
    assert_eq!(state(cx), DiskState::Missing);
}

#[gpui_kit::test]
fn a_spec_without_a_file_was_never_saved(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.open_sample(cx));
    cx.run_until_parked();
    wait(INTERVAL, cx);
    let state = app.active(cx).read_with(cx, |document, _| document.disk_state());
    assert_eq!(state, DiskState::NeverSaved);
}
