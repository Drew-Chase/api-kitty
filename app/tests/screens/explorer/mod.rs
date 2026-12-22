use gpui_kit::{Entity, TestAppContext};

use super::ExplorerPanel;
use crate::support::{SPEC, TestApp, book_visit, wait_until};

fn panel(app: &TestApp, cx: &mut TestAppContext) -> Entity<ExplorerPanel> {
    let state = app.state.clone();
    let window = cx.add_window(|window, cx| ExplorerPanel::new(state, window, cx));
    cx.run_until_parked();
    window.root(cx).unwrap()
}

fn rows(panel: &Entity<ExplorerPanel>, cx: &mut TestAppContext) -> usize {
    panel.read_with(cx, |panel, _| panel.items.len())
}

#[gpui_kit::test]
fn the_list_follows_the_spec_and_keeps_its_folds(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let panel = panel(&app, cx);
    assert_eq!(rows(&panel, cx), 0);

    let document = app.open_text(SPEC, cx);
    cx.run_until_parked();
    assert_eq!(rows(&panel, cx), 6);

    panel.update(cx, |panel, cx| panel.toggle(0, cx));
    assert_eq!(rows(&panel, cx), 5);
    document.update(cx, |document, cx| {
        let summary = crate::support::at("/paths/~1visits/post/summary");
        document.set(summary, "Book", cx);
    });
    wait_until(cx, |cx| document.read_with(cx, |document, _| document.revision() > 0));
    assert_eq!(rows(&panel, cx), 5);
}

#[gpui_kit::test]
fn a_changed_endpoint_is_marked_and_the_open_one_is_followed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let panel = panel(&app, cx);
    document.update(cx, |document, cx| document.open_operation(book_visit(), cx));
    document.update(cx, |document, cx| {
        document.set(crate::support::at("/paths/~1visits/post/summary"), "Book", cx);
    });
    wait_until(cx, |cx| panel.read_with(cx, |panel, _| !panel.unsaved.is_empty()));
    panel.read_with(cx, |panel, _| {
        assert!(panel.unsaved.contains(&book_visit()));
        assert_eq!(panel.operation_under_cursor(), Some(book_visit()));
    });
}

#[gpui_kit::test]
fn deleting_an_endpoint_keeps_the_cursor_nearby_and_can_be_undone(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let state = app.state.clone();
    let window = cx.add_window(|window, cx| ExplorerPanel::new(state, window, cx));
    let panel = window.root(cx).unwrap();
    cx.run_until_parked();

    window
        .update(cx, |panel, window, cx| {
            panel.move_cursor(3, cx);
            panel.ask_to_delete(book_visit(), cx);
            panel.delete_endpoint(window, cx);
        })
        .unwrap();
    wait_until(cx, |cx| rows(&panel, cx) == 4);
    panel.read_with(cx, |panel, _| assert!(panel.cursor_position().is_some()));

    document.update(cx, |document, cx| document.undo(cx));
    wait_until(cx, |cx| rows(&panel, cx) == 6);
}
