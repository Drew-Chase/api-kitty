use gpui_kit::{Entity, TestAppContext};

use super::HistoryPanel;
use crate::support::{MockServer, Reply, SPEC, TestApp, get_cat, wait_until};

#[gpui_kit::test]
fn sent_requests_are_listed_and_can_be_cleared(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}")]);
    let app = TestApp::start(cx);
    let document = app.open_text(&SPEC.replace("http://localhost:1", &server.url), cx);
    let state = app.state.clone();
    let window = cx.add_window(|window, cx| HistoryPanel::new(state, window, cx));
    let panel: Entity<HistoryPanel> = window.root(cx).unwrap();

    document.update(cx, |document, cx| document.send(&get_cat(), cx));
    wait_until(cx, |cx| panel.read_with(cx, |panel, _| panel.shown.len() == 1));
    panel.read_with(cx, |panel, _| assert_eq!(panel.servers[0].label, "Local"));

    panel.update(cx, |panel, cx| panel.ask_to_clear(cx));
    window
        .update(cx, |panel, window, cx| panel.clear_history(window, cx))
        .unwrap();
    cx.run_until_parked();
    panel.read_with(cx, |panel, _| assert!(panel.shown.is_empty()));
}
