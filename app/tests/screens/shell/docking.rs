use gpui_kit::{Focusable, TestAppContext, VisualTestContext};
use kitten_ui::dock::WindowEdge;

use super::*;
use crate::commands::{ToggleDocs, ToggleHistory};
use crate::screens::shell::workbench::PanelKind;
use crate::state::OperationKey;
use crate::support::{at, book_visit, get_cat};

fn tabs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    draw(cx);
    shell.read_with(cx, |shell, cx| shell.workbench.read(cx).tab_names(cx))
}

fn open(document: &Entity<OpenDocument>, key: OperationKey, cx: &mut VisualTestContext) {
    document.update(cx, |document, cx| document.open_operation(key, cx));
    draw(cx);
}

fn active(document: &Entity<OpenDocument>, cx: &mut VisualTestContext) -> Option<OperationKey> {
    document.read_with(cx, |document, _| document.active_operation().cloned())
}

#[gpui_kit::test]
fn request_tabs_follow_the_open_operations(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    assert!(tabs(&shell, cx).contains(&"Requests".to_owned()));
    open(&document, get_cat(), cx);
    open(&document, book_visit(), cx);
    let shown = tabs(&shell, cx);
    assert!(!shown.contains(&"Requests".to_owned()));
    assert!(shown.contains(&"GET /cats/{catId}".to_owned()));
    assert!(shown.contains(&"POST /visits".to_owned()));
    assert_eq!(active(&document, cx), Some(book_visit()));

    document.update(cx, |document, cx| document.close_operation(&book_visit(), cx));
    assert!(!tabs(&shell, cx).contains(&"POST /visits".to_owned()));
    document.update(cx, |document, cx| document.close_operation(&get_cat(), cx));
    assert!(tabs(&shell, cx).contains(&"Requests".to_owned()));
}

#[gpui_kit::test]
fn closing_a_request_tab_closes_the_operation(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    open(&document, get_cat(), cx);
    open(&document, book_visit(), cx);
    for key in [book_visit(), get_cat()] {
        shell.update_in(cx, |shell, window, cx| {
            let workbench = shell.workbench.clone();
            workbench.update(cx, |workbench, cx| workbench.close_tab(&key, window, cx));
        });
        draw(cx);
        let open = document.read_with(cx, |document, _| document.open_operations().to_vec());
        assert!(!open.contains(&key));
    }
    assert!(tabs(&shell, cx).contains(&"Requests".to_owned()));
}

#[gpui_kit::test]
fn activating_an_operation_does_not_move_the_focus(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    open(&document, get_cat(), cx);
    open(&document, book_visit(), cx);
    cx.update(|window, cx| shell.focus_handle(cx).focus(window, cx));
    draw(cx);
    open(&document, get_cat(), cx);
    assert_eq!(active(&document, cx), Some(get_cat()));
    assert!(cx.update(|window, cx| shell.focus_handle(cx).is_focused(window)));
    let shows = shell.read_with(cx, |shell, cx| shell.workbench.read(cx).shows_request(&get_cat()));
    assert!(shows);
}

#[gpui_kit::test]
fn a_renamed_path_keeps_its_tab(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    open(&document, get_cat(), cx);
    open(&document, book_visit(), cx);
    document
        .update(cx, |document, cx| {
            document.move_operation(&get_cat(), "/kittens/{catId}", get_cat().method, cx)
        })
        .detach();
    let shown = tabs(&shell, cx);
    let place = |name: &str| shown.iter().position(|tab| tab == name).unwrap();
    assert!(place("GET /kittens/{catId}") < place("POST /visits"));
    assert!(!shown.contains(&"GET /cats/{catId}".to_owned()));
}

#[gpui_kit::test]
fn each_spec_has_its_own_request_tabs(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    let (first, _) = open_named(&app, "first.yaml", cx);
    open(&first, get_cat(), cx);
    let (second, _) = open_named(&app, "second.yaml", cx);
    assert!(tabs(&shell, cx).contains(&"Requests".to_owned()));
    open(&second, book_visit(), cx);
    assert!(!tabs(&shell, cx).contains(&"GET /cats/{catId}".to_owned()));

    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.close_without_saving(&second, cx));
    let shown = tabs(&shell, cx);
    assert!(shown.contains(&"GET /cats/{catId}".to_owned()));
    assert!(!shown.contains(&"POST /visits".to_owned()));

    let weak = first.downgrade();
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.close_without_saving(&first, cx));
    drop((first, second));
    draw(cx);
    draw(cx);
    assert!(weak.upgrade().is_none());
}

#[gpui_kit::test]
fn a_hidden_panel_returns_to_its_place(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    let before = tabs(&shell, cx);
    cx.dispatch_action(ToggleHistory);
    assert!(!tabs(&shell, cx).contains(&"History".to_owned()));
    open(&document, get_cat(), cx);
    cx.dispatch_action(ToggleHistory);
    let requests = |tabs: Vec<String>| tabs.into_iter().filter(|tab| tab != "Requests" && !tab.contains('/'));
    let after = tabs(&shell, cx);
    assert!(requests(after.clone()).eq(requests(before)));
    assert!(after.contains(&"GET /cats/{catId}".to_owned()));
    cx.dispatch_action(ToggleDocs);
    let shows_docs = shell.read_with(cx, |shell, cx| shell.workbench.read(cx).is_shown(PanelKind::Docs));
    assert!(shows_docs);
}

#[gpui_kit::test]
fn the_focused_panel_can_move_to_an_edge(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    shell.update_in(cx, |shell, window, cx| {
        let workbench = shell.workbench.clone();
        workbench.update(cx, |workbench, cx| {
            workbench.focus_panel(PanelKind::History, window, cx)
        });
    });
    draw(cx);
    shell.update_in(cx, |shell, window, cx| {
        let workbench = shell.workbench.clone();
        workbench.update(cx, |workbench, cx| {
            assert_eq!(workbench.dockable_title(cx).unwrap(), "History");
            workbench.dock_focused_panel(WindowEdge::ALL[0], window, cx);
        });
    });
    assert_eq!(tabs(&shell, cx).first().unwrap(), "History");
}

#[gpui_kit::test]
fn showing_a_place_in_the_source_opens_the_source_view(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (_, cx) = open_shell(&app, cx);
    let has_summary = |cx: &mut VisualTestContext| cx.update(|window, _| window.try_find_by_label("Summary").is_some());
    show_view(&app, View::Source, cx);
    assert!(!has_summary(cx));
    show_view(&app, View::Send, cx);
    let place = at("/paths/~1cats~1{catId}/get/summary");
    document.update(cx, |document, cx| document.reveal(place, cx));
    draw(cx);
    assert_eq!(view(&app, cx), View::Source);
    assert!(has_summary(cx));
}

#[gpui_kit::test]
fn a_place_shown_together_with_a_first_visit_to_the_source_is_not_lost(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (_, cx) = open_shell(&app, cx);
    let place = at("/paths/~1cats~1{catId}/get/summary");
    cx.update(|_, cx| {
        app.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(View::Source, cx));
        document.update(cx, |document, cx| document.reveal(place, cx));
    });
    draw(cx);
    draw(cx);
    assert!(cx.update(|window, _| window.try_find_by_label("Summary").is_some()));
}

#[gpui_kit::test]
fn the_endpoint_editor_can_open_the_send_view(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (_, cx) = open_shell(&app, cx);
    open(&document, get_cat(), cx);
    show_view(&app, View::Endpoints, cx);
    click("Try it", cx);
    assert_eq!(view(&app, cx), View::Send);
}

#[gpui_kit::test]
fn switching_views_keeps_the_chosen_tabs(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    open(&document, get_cat(), cx);
    shell.update_in(cx, |shell, window, cx| {
        let workbench = shell.workbench.clone();
        workbench.update(cx, |workbench, cx| {
            workbench.stack_on_requests(PanelKind::Response, window, cx)
        });
    });
    show_view(&app, View::Endpoints, cx);
    show_view(&app, View::Send, cx);
    let shows_response = shell.read_with(cx, |shell, cx| shell.workbench.read(cx).is_shown(PanelKind::Response));
    assert!(shows_response);
}
