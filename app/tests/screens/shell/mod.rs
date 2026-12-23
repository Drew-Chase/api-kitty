mod closing;
mod docking;
mod importing;
mod overlays;
mod saved_layouts;

use std::path::PathBuf;

use gpui_kit::base::Root;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AppContext, Entity, Modifiers, Role, TestAppContext, VisualTestContext, point, px, size};

use super::Shell;
use super::overlay::OverlayKind;
use crate::state::{OpenDocument, View, WorkspaceEvent};
use crate::support::{SPEC, TestApp, record_events, wait_until};
use crate::{commands, screens};

pub const SAVE: &str = if cfg!(target_os = "macos") { "cmd-s" } else { "ctrl-s" };
pub const CLOSE: &str = if cfg!(target_os = "macos") { "cmd-w" } else { "ctrl-w" };
pub const QUIT: &str = if cfg!(target_os = "macos") { "cmd-q" } else { "ctrl-q" };
pub const PALETTE: &str = if cfg!(target_os = "macos") { "cmd-k" } else { "ctrl-k" };
pub const SELECT_ALL: &str = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };

pub fn open_shell<'a>(app: &TestApp, cx: &'a mut TestAppContext) -> (Entity<Shell>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        commands::register(cx);
        screens::register_panels(cx);
    });
    let state = app.state.clone();
    let mut shell = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| Shell::new(state, window, cx));
        shell = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.update(|window, _| window.activate_window());
    settle(&shell.clone().unwrap(), cx);
    (shell.unwrap(), cx)
}

pub fn settle(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    wait_until(cx, |cx| {
        shell.read_with(cx, |shell, cx| shell.workbench.read(cx).has_loaded_layouts())
    });
    draw(cx);
}

pub fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

pub fn show_view(app: &TestApp, view: View, cx: &mut VisualTestContext) {
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.show_view(view, cx));
    draw(cx);
}

pub fn overlay(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<OverlayKind> {
    draw(cx);
    shell.read_with(cx, |shell, _| shell.open_overlay())
}

pub fn wait_for_overlay(shell: &Entity<Shell>, wanted: Option<OverlayKind>, cx: &mut VisualTestContext) {
    wait_until(cx, |cx| shell.read_with(cx, |shell, _| shell.open_overlay() == wanted));
    draw(cx);
}

pub fn click(label: &str, cx: &mut VisualTestContext) {
    draw(cx);
    let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
}

pub fn replace_text(label: &str, text: &str, cx: &mut VisualTestContext) {
    click(label, cx);
    cx.simulate_keystrokes(SELECT_ALL);
    cx.simulate_input(text);
}

pub fn text(document: &Entity<OpenDocument>, cx: &mut VisualTestContext) -> String {
    document.read_with(cx, |document, _| document.spec().text().to_owned())
}

pub fn edit_title(document: &Entity<OpenDocument>, title: &str, cx: &mut VisualTestContext) {
    let title = title.to_owned();
    document.update(cx, |document, cx| {
        document.set(crate::support::at("/info/title"), title, cx);
    });
    draw(cx);
}

pub fn open_named(app: &TestApp, name: &str, cx: &mut VisualTestContext) -> (Entity<OpenDocument>, PathBuf) {
    let path = app.write(name, SPEC);
    let opened = path.clone();
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.open(opened, cx));
    let wanted = path.clone();
    wait_until(cx, |cx| {
        let active = cx.read(|cx| app.state.active_document(cx));
        active.is_some_and(|document| document.read_with(cx, |document, _| document.path() == Some(&*wanted)))
    });
    draw(cx);
    let document = cx.read(|cx| app.state.active_document(cx)).unwrap();
    (document, path)
}

pub fn view(app: &TestApp, cx: &mut VisualTestContext) -> View {
    app.state.workspace.read_with(cx, |workspace, _| workspace.view())
}

#[gpui_kit::test]
fn every_command_does_something_in_the_shell_or_the_app(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (_, cx) = open_shell(&app, cx);
    draw(cx);
    cx.update(|window, cx| {
        for command in commands::all() {
            assert!(
                window.is_action_available(command.action.as_ref(), cx),
                "{} has no handler",
                command.title
            );
        }
    });
}

#[gpui_kit::test]
fn notices_become_toasts(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, cx) = open_shell(&app, cx);
    app.state.workspace.update(cx, |workspace, cx| {
        workspace.notify_info("Example added", cx);
        workspace.notify_error("The file is missing", cx);
    });
    draw(cx);
    let shown = cx.update(|window, _| window.find_all_by_label("Dismiss").len());
    assert_eq!(shown, 2);
}

#[gpui_kit::test]
fn the_rail_names_a_button_at_once_beside_it(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, cx) = open_shell(&app, cx);
    let shown = |cx: &mut VisualTestContext| cx.update(|window, _| window.find_all_by_role(Role::Tooltip));
    assert!(shown(cx).is_empty());
    for label in ["Settings", super::menus::view_title(View::Schemas)] {
        let button = cx.update(|window, _| window.find_by_label(label).bounds());
        cx.simulate_mouse_move(button.center(), None, Modifiers::default());
        draw(cx);
        let tooltips = shown(cx);
        assert_eq!(tooltips.len(), 1);
        let tooltip = tooltips[0].bounds();
        assert!(tooltip.left() > button.right());
        assert!((tooltip.center().y - button.center().y).abs() <= px(1.));
    }
    cx.simulate_mouse_move(point(px(700.), px(400.)), None, Modifiers::default());
    draw(cx);
    assert!(shown(cx).is_empty());
}

#[gpui_kit::test]
fn hovering_a_menu_title_switches_only_while_a_menu_is_open(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, cx) = open_shell(&app, cx);
    let hover = |label: &str, cx: &mut VisualTestContext| {
        let center = cx.update(|window, _| window.find_by_label(label).bounds().center());
        cx.simulate_mouse_move(center, None, Modifiers::default());
        draw(cx);
    };
    let shows =
        |label: &str, cx: &mut VisualTestContext| cx.update(|window, _| !window.find_all_by_label(label).is_empty());

    hover("Edit", cx);
    assert!(!shows("Undo", cx));

    click("File", cx);
    assert!(shows("New spec", cx));
    hover("Edit", cx);
    assert!(shows("Undo", cx));
    assert!(!shows("New spec", cx));
    hover("File", cx);
    assert!(shows("New spec", cx));
    assert!(!shows("Undo", cx));

    hover("Edit", cx);
    click("Edit", cx);
    assert!(!shows("Undo", cx));
    hover("File", cx);
    assert!(!shows("New spec", cx));

    click("File", cx);
    cx.simulate_keystrokes("escape");
    hover("Edit", cx);
    assert!(!shows("Undo", cx));
}

#[gpui_kit::test]
fn the_rail_and_other_screens_switch_the_view(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    let events = record_events::<_, WorkspaceEvent>(&app.state.workspace, cx);
    for wanted in [View::Endpoints, View::Schemas, View::Source, View::Servers, View::Send] {
        click(super::menus::view_title(wanted), cx);
        assert_eq!(view(&app, cx), wanted);
        let shown = shell.read_with(cx, |shell, cx| shell.workbench.read(cx).shown_view());
        assert_eq!(shown, wanted);
    }
    assert_eq!(events.borrow().len(), 5);
}
