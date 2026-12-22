use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::{ListDialog, SchemaListPanel};
use crate::state::OpenDocument;
use crate::support::{SPEC, TestApp};

fn open<'a>(
    app: &TestApp,
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<OpenDocument>, Entity<SchemaListPanel>, &'a mut VisualTestContext) {
    let document = app.open_text(text, cx);
    let state = app.state.clone();
    let (panel, cx) = cx.add_window_view(move |window, cx| SchemaListPanel::new(state, window, cx));
    cx.run_until_parked();
    (document, panel, cx)
}

fn names(panel: &Entity<SchemaListPanel>, cx: &mut VisualTestContext) -> Vec<String> {
    panel.read_with(cx, |panel, _| {
        let rows = 0..panel.shown.len();
        rows.filter_map(|row| panel.name_at(row).map(str::to_owned)).collect()
    })
}

fn focus(panel: &Entity<SchemaListPanel>, cx: &mut VisualTestContext) {
    panel.update_in(cx, |panel, window, cx| panel.focus.focus(window, cx));
    cx.run_until_parked();
}

const TWO: &str = "\
openapi: 3.0.3
info: { title: Two, version: '1' }
components:
  schemas:
    zebra: { type: string }
    Ant: { type: string }
";

#[gpui_kit::test]
fn schemas_are_sorted_filtered_and_chosen_with_the_keyboard(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, TWO, cx);
    assert_eq!(names(&panel, cx), ["Ant", "zebra"]);
    focus(&panel, cx);
    cx.simulate_keystrokes("down down");
    let selected = document.read_with(cx, |document, _| document.selected_schema().map(str::to_owned));
    assert_eq!(selected.as_deref(), Some("zebra"));
    panel.update_in(cx, |panel, window, cx| {
        panel.filter.update(cx, |filter, cx| filter.set_value("AN", window, cx));
        panel.refresh(cx);
    });
    assert_eq!(names(&panel, cx), ["Ant"]);
}

#[gpui_kit::test]
fn a_used_schema_is_deleted_only_after_the_warning(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, SPEC, cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down delete");
    cx.run_until_parked();
    let uses = panel.read_with(cx, |panel, _| match &panel.dialog {
        Some(ListDialog::Delete { uses, .. }) => Some(*uses),
        _ => None,
    });
    assert_eq!(uses, Some(2));
    assert_eq!(
        document.read_with(cx, |document, _| document.spec().text().to_owned()),
        SPEC
    );
    panel.update(cx, |panel, cx| panel.delete("Cat".to_owned(), true, cx));
    cx.run_until_parked();
    assert!(names(&panel, cx).is_empty());
    assert!(document.read_with(cx, |document, _| document.selected_schema().is_none()));
}

#[gpui_kit::test]
fn nothing_can_be_deleted_while_the_text_is_broken(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, TWO, cx);
    let broken = format!("{TWO}  bad: [\n");
    document.update(cx, |document, cx| document.type_source(broken.clone(), cx));
    crate::support::wait(std::time::Duration::from_secs(2), cx);
    assert!(!panel.read_with(cx, |panel, _| panel.can_edit()));
    panel.update(cx, |panel, cx| panel.delete("Ant".to_owned(), true, cx));
    cx.run_until_parked();
    assert_eq!(
        document.read_with(cx, |document, _| document.spec().text().to_owned()),
        broken
    );
}

#[gpui_kit::test]
fn a_spec_without_schemas_can_get_its_first(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let text = "openapi: 3.0.3\ninfo: { title: None, version: '1' }\npaths: {}\n";
    let (document, panel, cx) = open(&app, text, cx);
    panel.update_in(cx, |panel, window, cx| {
        panel.open_name_dialog(super::Purpose::AddSchema, window, cx);
    });
    cx.run_until_parked();
    panel.update_in(cx, |panel, window, cx| {
        if let Some(ListDialog::Name { view, .. }) = &panel.dialog {
            view.update(cx, |dialog, cx| dialog.focus_name(window, cx));
        }
    });
    cx.simulate_input("Cat");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(names(&panel, cx), ["Cat"]);
    let written = document.read_with(cx, |document, _| document.spec().text().to_owned());
    assert!(written.starts_with(text), "{written}");
}
