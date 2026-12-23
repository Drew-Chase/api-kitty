use std::time::Duration;

use gpui_kit::{Entity, TestAppContext, WindowHandle};
use kitten_spec::Method;

use super::fields::Cause;
use super::{EndpointEditorPanel, Section};
use crate::screens::endpoint_editor::edits::responses;
use crate::screens::endpoint_editor::field::FieldId;
use crate::state::{OpenDocument, OperationKey, WorkspaceEvent};
use crate::support::{SPEC, TestApp, at, book_visit, get_cat, record_events, wait};

const PAUSE: Duration = Duration::from_millis(800);
const SOURCE_DELAY: Duration = Duration::from_millis(300);

struct Editor {
    app: TestApp,
    document: Entity<OpenDocument>,
    window: WindowHandle<EndpointEditorPanel>,
}

impl Editor {
    fn open(text: &str, key: OperationKey, cx: &mut TestAppContext) -> Self {
        let app = TestApp::start(cx);
        let document = app.open_text(text, cx);
        document.update(cx, |document, cx| document.open_operation(key, cx));
        let state = app.state.clone();
        let window = cx.add_window(|window, cx| EndpointEditorPanel::new(state, window, cx));
        cx.run_until_parked();
        Self { app, document, window }
    }

    fn type_into(&self, id: FieldId, text: &str, cx: &mut TestAppContext) {
        let typed = self
            .window
            .update(cx, |panel, window, cx| panel.fields[&id].type_text(text, window, cx));
        typed.unwrap();
        cx.run_until_parked();
    }

    fn leave(&self, id: FieldId, cx: &mut TestAppContext) {
        self.window
            .update(cx, |panel, _, cx| panel.commit(id, Cause::Done, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn typed(&self, id: FieldId, cx: &mut TestAppContext) -> String {
        self.window
            .update(cx, |panel, _, cx| panel.fields[&id].typed(cx))
            .unwrap()
    }

    fn problem(&self, id: FieldId, cx: &mut TestAppContext) -> Option<String> {
        self.window
            .update(cx, |panel, _, _| panel.fields[&id].problem.clone())
            .unwrap()
    }

    fn has_conflict(&self, id: FieldId, cx: &mut TestAppContext) -> bool {
        self.window
            .update(cx, |panel, _, _| panel.fields[&id].sync.has_conflict())
            .unwrap()
    }

    fn text(&self, cx: &mut TestAppContext) -> String {
        self.document
            .read_with(cx, |document, _| document.spec().text().to_owned())
    }

    fn revision(&self, cx: &mut TestAppContext) -> u64 {
        self.document.read_with(cx, |document, _| document.revision())
    }

    fn change_source(&self, from: &str, to: &str, cx: &mut TestAppContext) {
        let text = self.text(cx).replace(from, to);
        self.document.update(cx, |document, cx| document.type_source(text, cx));
        wait(SOURCE_DELAY, cx);
    }

    fn undo(&self, cx: &mut TestAppContext) {
        self.document.update(cx, |document, cx| document.undo(cx));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn leaving_an_untouched_field_writes_nothing(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    for id in [
        FieldId::Path,
        FieldId::Summary,
        FieldId::OperationId,
        FieldId::Description,
    ] {
        editor.leave(id, cx);
    }
    editor.type_into(FieldId::Summary, "Other", cx);
    editor.type_into(FieldId::Summary, "Get a cat", cx);
    wait(PAUSE, cx);
    assert_eq!((editor.text(cx).as_str(), editor.revision(cx)), (SPEC, 0));
}

#[gpui_kit::test]
fn one_edit_is_one_undo_step(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Summary, "Find a cat", cx);
    editor.leave(FieldId::Summary, cx);
    wait(PAUSE, cx);
    assert_eq!(editor.text(cx), SPEC.replace("Get a cat", "Find a cat"));
    assert_eq!(editor.revision(cx), 1);
    editor.undo(cx);
    assert_eq!(editor.text(cx), SPEC);
    assert_eq!(editor.typed(FieldId::Summary, cx), "Get a cat");
}

#[gpui_kit::test]
fn a_pause_writes_text_but_not_names(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Path, "/cats/{catId}/half", cx);
    editor.type_into(FieldId::Description, "One\nTwo", cx);
    wait(PAUSE, cx);
    let text = editor.text(cx);
    assert!(!text.contains("/half") && text.contains("description:"));
    assert_eq!(editor.typed(FieldId::Description, cx), "One\nTwo");
}

#[gpui_kit::test]
fn an_edit_in_the_source_is_never_overwritten(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Summary, "Mine", cx);
    editor.change_source("Get a cat", "Theirs", cx);
    assert!(editor.has_conflict(FieldId::Summary, cx));
    editor.leave(FieldId::Summary, cx);
    assert!(editor.text(cx).contains("summary: Theirs"));
    assert_eq!(editor.typed(FieldId::Summary, cx), "Mine");

    let keep = editor.window.update(cx, |panel, _, cx| {
        if let Some(field) = panel.fields.get_mut(&FieldId::Summary) {
            field.sync.keep_typed();
        }
        panel.commit(FieldId::Summary, Cause::Done, cx);
    });
    keep.unwrap();
    cx.run_until_parked();
    assert!(editor.text(cx).contains("summary: Mine"));
}

#[gpui_kit::test]
fn source_text_still_being_typed_wins_too(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Summary, "Mine", cx);
    let text = SPEC.replace("Get a cat", "Theirs");
    editor
        .document
        .update(cx, |document, cx| document.type_source(text, cx));
    editor.leave(FieldId::Summary, cx);
    assert!(editor.text(cx).contains("summary: Theirs"));
    assert!(editor.has_conflict(FieldId::Summary, cx));
}

#[gpui_kit::test]
fn a_new_path_keeps_the_endpoint_open(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Path, "/kittens/{catId}", cx);
    editor.leave(FieldId::Path, cx);
    assert_eq!(editor.text(cx), SPEC.replace("/cats/{catId}:", "/kittens/{catId}:"));
    let key = OperationKey::new(Method::Get, "/kittens/{catId}");
    editor
        .document
        .read_with(cx, |document, _| assert_eq!(document.active_operation(), Some(&key)));
    editor.type_into(FieldId::Summary, "Still here", cx);
    editor.leave(FieldId::Summary, cx);
    assert!(editor.text(cx).contains("Still here"));
}

#[gpui_kit::test]
fn only_a_move_to_a_used_path_leaves_shared_parameters_behind(cx: &mut TestAppContext) {
    let text = SPEC.replace(
        "  /cats/{catId}:\n",
        "  /cats/{catId}:\n    parameters: [{ name: trace, in: header }]\n    delete: { responses: {} }\n",
    );
    for (path, stays_behind) in [("/kittens/{catId}", false), ("/visits", true)] {
        let editor = Editor::open(&text, get_cat(), cx);
        let events = record_events::<_, WorkspaceEvent>(&editor.app.state.workspace, cx);
        editor.type_into(FieldId::Path, path, cx);
        editor.leave(FieldId::Path, cx);
        assert_eq!(
            editor.text(cx).matches("name: trace").count(),
            if stays_behind { 1 } else { 2 }
        );
        let is_warning = |event: &WorkspaceEvent| matches!(event, WorkspaceEvent::Notice(notice) if notice.message.contains("stayed there"));
        assert_eq!(events.borrow().iter().any(is_warning), stays_behind, "{path}");
    }
}

#[gpui_kit::test]
fn a_wrong_path_shows_why_and_changes_nothing(cx: &mut TestAppContext) {
    let text = SPEC.replace(
        "  /visits:\n    post:",
        "  /visits:\n    get: { responses: {} }\n    post:",
    );
    let editor = Editor::open(&text, get_cat(), cx);
    for (path, reason) in [
        ("cats", "Start it with /"),
        ("/visits", "already in this spec"),
        ("  ", "needs a path"),
    ] {
        editor.type_into(FieldId::Path, path, cx);
        editor.leave(FieldId::Path, cx);
        let problem = editor.problem(FieldId::Path, cx).unwrap();
        assert!(problem.contains(reason), "{problem}");
        assert_eq!(editor.text(cx), text);
    }
}

#[gpui_kit::test]
fn switching_endpoints_keeps_the_typed_text(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Summary, "Find a cat", cx);
    editor
        .document
        .update(cx, |document, cx| document.open_operation(book_visit(), cx));
    cx.run_until_parked();
    assert_eq!(editor.text(cx), SPEC.replace("Get a cat", "Find a cat"));
    assert_eq!(editor.typed(FieldId::Summary, cx), "Book a visit");
}

#[gpui_kit::test]
fn an_open_parameter_stays_open_when_renamed(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    let open = editor.window.update(cx, |panel, window, cx| {
        panel.open_parameter = panel.model.as_ref().map(|model| model.parameters[1].id.clone());
        panel.reopen_fields([FieldId::ParameterName, FieldId::ParameterDescription], window, cx);
    });
    open.unwrap();
    editor.type_into(FieldId::ParameterName, "with", cx);
    editor.leave(FieldId::ParameterName, cx);
    editor.type_into(FieldId::ParameterDescription, "What to add", cx);
    editor.leave(FieldId::ParameterDescription, cx);
    let text = editor.text(cx);
    assert!(text.contains("name: with,") && text.contains("description: What to add"));
    editor.type_into(FieldId::ParameterName, "accessToken", cx);
    editor.leave(FieldId::ParameterName, cx);
    assert!(editor.problem(FieldId::ParameterName, cx).unwrap().contains("already"));
}

#[gpui_kit::test]
fn a_refused_action_says_why(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    let act = editor.window.update(cx, |panel, _, cx| {
        panel.act(Section::Responses, |spec, key| responses::remove(spec, key, "200"), cx);
    });
    act.unwrap();
    cx.run_until_parked();
    let failure = editor.window.update(cx, |panel, _, _| panel.failure.clone()).unwrap();
    assert!(matches!(failure, Some((Section::Responses, _))));
    assert_eq!(editor.text(cx), SPEC);
}

#[gpui_kit::test]
fn a_syntax_error_hides_the_form_and_keeps_typed_text(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor.type_into(FieldId::Summary, "Mine", cx);
    editor.change_source("openapi: 3.0.3", "openapi: [3.0.3", cx);
    let is_hidden = |cx: &mut TestAppContext| {
        let unavailable = editor.window.update(cx, |panel, _, cx| panel.unavailable(cx).is_some());
        unavailable.unwrap()
    };
    assert!(is_hidden(cx));
    editor.leave(FieldId::Summary, cx);
    assert!(!editor.text(cx).contains("Mine"));
    editor.change_source("openapi: [3.0.3", "openapi: 3.0.3", cx);
    assert!(!is_hidden(cx));
    assert_eq!(editor.typed(FieldId::Summary, cx), "Mine");
    editor.leave(FieldId::Summary, cx);
    assert!(editor.text(cx).contains("summary: Mine"));
}

#[gpui_kit::test]
fn an_endpoint_can_leave_and_come_back(cx: &mut TestAppContext) {
    let editor = Editor::open(SPEC, get_cat(), cx);
    editor
        .document
        .update(cx, |document, cx| document.remove(at("/paths/~1cats~1{catId}"), cx));
    cx.run_until_parked();
    let has_form = |cx: &mut TestAppContext| editor.window.update(cx, |panel, _, _| panel.model.is_some()).unwrap();
    assert!(!has_form(cx));
    editor.undo(cx);
    assert!(has_form(cx));
    assert_eq!(editor.typed(FieldId::Summary, cx), "Get a cat");
}

#[gpui_kit::test]
fn opening_without_a_document_shows_an_empty_state(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let state = app.state.clone();
    let window = cx.add_window(|window, cx| EndpointEditorPanel::new(state, window, cx));
    cx.run_until_parked();
    assert!(
        window
            .update(cx, |panel, _, cx| panel.unavailable(cx).is_some())
            .unwrap()
    );
}
