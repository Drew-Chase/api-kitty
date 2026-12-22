use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::{SchemaPanel, moved, owner_name};
use crate::screens::schema_editor::edit::tests::CAFE;
use crate::state::OpenDocument;
use crate::support::{TestApp, at, wait};

const CAT: &str = "/components/schemas/Cat";

const NESTED: &str = "\
openapi: 3.1.0
info: { title: Tree, version: '1' }
components:
  schemas:
    Node:
      type: object
      properties:
        next: { $ref: '#/components/schemas/Node' }
        place:
          type: [object, 'null']
          properties:
            row: { type: integer }
    Choice:
      oneOf:
        - { $ref: '#/components/schemas/Node' }
        - { type: string }
    Never: false
";

fn open<'a>(
    app: &TestApp,
    text: &str,
    schema: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<OpenDocument>, Entity<SchemaPanel>, &'a mut VisualTestContext) {
    let document = app.open_text(text, cx);
    let state = app.state.clone();
    let (panel, cx) = cx.add_window_view(move |window, cx| SchemaPanel::new(state, window, cx));
    choose(&document, schema, cx);
    (document, panel, cx)
}

fn choose(document: &Entity<OpenDocument>, schema: &str, cx: &mut VisualTestContext) {
    let schema = Some(schema.to_owned());
    document.update(cx, |document, cx| document.select_schema(schema, cx));
    cx.run_until_parked();
}

fn text(document: &Entity<OpenDocument>, cx: &mut VisualTestContext) -> String {
    document.read_with(cx, |document, _| document.spec().text().to_owned())
}

fn names(panel: &Entity<SchemaPanel>, cx: &mut VisualTestContext) -> Vec<String> {
    panel.read_with(cx, |panel, _| panel.rows.iter().map(|row| row.name.clone()).collect())
}

fn focus(panel: &Entity<SchemaPanel>, cx: &mut VisualTestContext) {
    panel.update_in(cx, |panel, window, cx| panel.focus.focus(window, cx));
    cx.run_until_parked();
}

fn focus_name(panel: &Entity<SchemaPanel>, cx: &mut VisualTestContext) {
    let form = panel.read_with(cx, |panel, _| panel.form.as_ref().unwrap().view.clone());
    form.update_in(cx, |form, window, cx| form.focus_name(window, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_property_is_renamed_from_the_keyboard(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, CAFE, "Cat", cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down down");
    focus_name(&panel, cx);
    cx.simulate_input("temper");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(names(&panel, cx), ["name", "temper", "age"]);
    assert!(text(&document, cx).contains("required: [name, temper]"));
    let selected = panel.read_with(cx, |panel, _| panel.selected.clone());
    assert_eq!(selected, Some(at("/components/schemas/Cat/properties/temper")));
}

#[gpui_kit::test]
fn looking_around_writes_nothing(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, CAFE, "Cat", cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down down");
    focus_name(&panel, cx);
    cx.simulate_keystrokes("tab tab tab");
    cx.run_until_parked();
    choose(&document, "Only", cx);
    choose(&document, "Cat", cx);
    assert_eq!(text(&document, cx), CAFE);
    assert!(!document.read_with(cx, |document, _| document.is_dirty()));
}

#[gpui_kit::test]
fn typed_text_is_kept_when_another_schema_is_chosen(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, CAFE, "Cat", cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down");
    focus_name(&panel, cx);
    cx.simulate_input("title");
    choose(&document, "Only", cx);
    assert_eq!(names(&panel, cx), ["one"]);
    assert!(text(&document, cx).contains("required: [title, mood]"));
}

#[gpui_kit::test]
fn a_save_includes_the_field_being_edited(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, CAFE, "Cat", cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down");
    focus_name(&panel, cx);
    cx.simulate_input("title");
    cx.dispatch_action(crate::commands::SaveSpec);
    document.update(cx, |document, cx| document.save(cx).detach());
    cx.run_until_parked();
    let saved = std::fs::read_to_string(app.path("spec.yaml")).unwrap();
    assert!(saved.contains("required: [title, mood]"), "{saved}");
    assert_eq!(saved, text(&document, cx));
}

#[gpui_kit::test]
fn required_and_remove_work_from_the_keyboard(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, CAFE, "Cat", cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down down space");
    cx.run_until_parked();
    assert!(text(&document, cx).contains("required: [name]"));
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert_eq!(names(&panel, cx), ["name", "age"]);
    assert_eq!(panel.read_with(cx, |panel, _| panel.selected.clone()), None);
}

#[gpui_kit::test]
fn nested_objects_open_and_circular_links_stay_closed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, panel, cx) = open(&app, NESTED, "Node", cx);
    focus(&panel, cx);
    cx.simulate_keystrokes("down right down right");
    cx.run_until_parked();
    assert_eq!(names(&panel, cx), ["next", "place", "row"]);
    cx.simulate_keystrokes("left");
    assert_eq!(names(&panel, cx), ["next", "place"]);
}

#[gpui_kit::test]
fn schemas_without_properties_can_still_be_shown(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, NESTED, "Choice", cx);
    assert!(names(&panel, cx).is_empty());
    choose(&document, "Never", cx);
    assert!(panel.read_with(cx, |panel, _| panel.form.is_some()));
    choose(&document, "Missing", cx);
    assert!(panel.read_with(cx, |panel, _| panel.form.is_none()));
    assert_eq!(text(&document, cx), NESTED);
}

#[gpui_kit::test]
fn a_syntax_error_keeps_the_last_good_rows_and_locks_them(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, CAFE, "Cat", cx);
    let broken = format!("{CAFE}  bad: [\n");
    document.update(cx, |document, cx| document.type_source(broken.clone(), cx));
    wait(std::time::Duration::from_secs(2), cx);
    assert_eq!(names(&panel, cx).len(), 3);
    focus(&panel, cx);
    cx.simulate_keystrokes("down space delete");
    cx.run_until_parked();
    assert_eq!(text(&document, cx), broken);
}

#[test]
fn places_follow_a_rename() {
    let (from, to) = (at(CAT), at("/components/schemas/Resident"));
    let inside = at("/components/schemas/Cat/properties/name");
    let moved_to = at("/components/schemas/Resident/properties/name");
    assert_eq!(moved(&inside, &from, &to), moved_to);
    let other = at("/components/schemas/Cats");
    assert_eq!(moved(&other, &from, &to), other);
}

#[test]
fn an_object_is_called_after_its_nearest_name() {
    assert_eq!(owner_name(&at(CAT)), "Cat");
    assert_eq!(owner_name(&at("/components/schemas/Cat/properties/tags/items")), "tags");
}
