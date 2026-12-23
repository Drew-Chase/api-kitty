use gpui_kit::test::TestQueryExt;
use gpui_kit::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};

use super::PanelKind;
use crate::screens::shell::Shell;
use crate::screens::shell::tests::{click, draw, open_shell, show_view};
use crate::state::View;
use crate::support::{SPEC, TestApp, book_visit, get_cat};

fn tabs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    draw(cx);
    shell.read_with(cx, |shell, cx| shell.workbench.read(cx).tab_names(cx))
}

fn has_tab(shell: &Entity<Shell>, name: &str, cx: &mut VisualTestContext) -> bool {
    tabs(shell, cx).contains(&name.to_owned())
}

fn right_click(label: &str, cx: &mut VisualTestContext) {
    draw(cx);
    let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
    cx.simulate_mouse_down(center, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(center, MouseButton::Right, Modifiers::default());
    draw(cx);
}

fn choose(item: &str, cx: &mut VisualTestContext) {
    draw(cx);
    let center = cx.update(|window, _| {
        let found = window.find_all_by_label(item);
        found.last().expect("the menu has the item").bounds().center()
    });
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
}

fn is_open(shell: &Entity<Shell>, kind: PanelKind, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    shell.read_with(cx, |shell, cx| shell.workbench.read(cx).is_open(kind))
}

#[gpui_kit::test]
fn the_button_on_a_tab_hides_its_panel(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    assert!(has_tab(&shell, "History", cx));
    click("Hide History", cx);
    assert!(!has_tab(&shell, "History", cx));
    assert!(has_tab(&shell, "Problems", cx));
}

#[gpui_kit::test]
fn a_right_click_on_a_tab_hides_it_and_brings_it_back(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    right_click("Docs", cx);
    choose("Hide Docs", cx);
    assert!(!has_tab(&shell, "Docs", cx));

    right_click("Response", cx);
    choose("Docs", cx);
    assert!(has_tab(&shell, "Docs", cx));
}

#[gpui_kit::test]
fn the_panel_list_closes_a_panel_that_is_open_behind_another(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    assert!(is_open(&shell, PanelKind::Problems, cx));
    shell.update_in(cx, |shell, window, cx| {
        let workbench = shell.workbench.clone();
        workbench.update(cx, |workbench, cx| {
            assert!(!workbench.is_shown(PanelKind::Problems));
            workbench.set_open(PanelKind::Problems, false, window, cx);
        });
    });
    assert!(!is_open(&shell, PanelKind::Problems, cx));
    assert!(has_tab(&shell, "History", cx));
}

#[gpui_kit::test]
fn the_second_panel_of_a_view_can_be_hidden_and_shown(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    show_view(&app, View::Endpoints, cx);
    let offered = shell.read_with(cx, |shell, cx| shell.workbench.read(cx).offered_panels());
    assert!(offered.contains(&PanelKind::SpecPreview) && !offered.contains(&PanelKind::Example));
    assert!(!offered.contains(&PanelKind::EndpointEditor));

    for open in [false, true] {
        shell.update_in(cx, |shell, window, cx| {
            let workbench = shell.workbench.clone();
            workbench.update(cx, |workbench, cx| {
                workbench.set_open(PanelKind::SpecPreview, open, window, cx);
            });
        });
        assert_eq!(is_open(&shell, PanelKind::SpecPreview, cx), open);
    }
    assert!(has_tab(&shell, "Spec preview", cx));
}

#[gpui_kit::test]
fn a_request_tab_can_close_the_others(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    for key in [get_cat(), book_visit()] {
        document.update(cx, |document, cx| document.open_operation(key, cx));
        draw(cx);
    }
    right_click("Book a visit", cx);
    choose("Close other tabs", cx);
    let open = document.read_with(cx, |document, _| document.open_operations().to_vec());
    assert_eq!(open, [book_visit()]);
    assert!(has_tab(&shell, "History", cx));
}

#[gpui_kit::test]
fn the_last_panel_stays(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    show_view(&app, View::Servers, cx);
    shell.update_in(cx, |shell, window, cx| {
        let workbench = shell.workbench.clone();
        workbench.update(cx, |workbench, cx| {
            workbench.hide(PanelKind::Explorer, window, cx);
            workbench.hide(PanelKind::Auth, window, cx);
            workbench.hide(PanelKind::Servers, window, cx);
        });
    });
    assert_eq!(tabs(&shell, cx), ["Servers"]);
}
