use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, base::Root};

use super::*;
use crate::support::{TestApp, releases, version};

const VERSIONS: [&str; 5] = ["0.5.0", "0.4.0", "0.3.0", "0.2.0", "0.1.0"];

fn open<'a>(app: &TestApp, cx: &'a mut TestAppContext) -> (Entity<ReleasesDialog>, &'a mut VisualTestContext) {
    let state = app.state.clone();
    let mut opened = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let dialog = cx.new(|cx| ReleasesDialog::new(state, window, cx));
        opened = Some(dialog.clone());
        Root::new(dialog, window, cx)
    });
    (opened.unwrap(), cx)
}

fn pretend(app: &TestApp, current: &str, versions: &[&str], cx: &mut TestAppContext) {
    app.state.updates.update(cx, |updates, cx| {
        updates.pretend(version(current), releases(versions), cx);
    });
}

fn place(dialog: &Entity<ReleasesDialog>, cx: &VisualTestContext) -> (usize, usize) {
    dialog.read_with(cx, |dialog, _| {
        (dialog.selected, dialog.notes.logical_scroll_top().item_ix)
    })
}

#[gpui_kit::test]
fn it_opens_at_the_installed_version(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    pretend(&app, "0.3.0", &VERSIONS, cx);
    let (dialog, cx) = open(&app, cx);
    assert_eq!(place(&dialog, cx), (2, 2));
}

#[gpui_kit::test]
fn releases_that_arrive_later_keep_the_place(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (dialog, cx) = open(&app, cx);
    pretend(&app, "0.2.0", &VERSIONS[1..], cx);
    assert_eq!(place(&dialog, cx).0, 2);
    pretend(&app, "0.2.0", &VERSIONS, cx);
    assert_eq!(place(&dialog, cx).0, 3);
}

#[gpui_kit::test]
fn a_chosen_version_scrolls_to_its_notes(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    pretend(&app, "0.3.0", &VERSIONS, cx);
    let (dialog, cx) = open(&app, cx);
    dialog.update(cx, |dialog, cx| dialog.select(0, cx));
    assert_eq!(place(&dialog, cx), (0, 0));
}
