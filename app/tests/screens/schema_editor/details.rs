use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{DetailsForm, FieldTarget, FormEvent};
use crate::screens::schema_editor::edit::NewType;
use crate::screens::schema_editor::edit::tests::CAFE;
use crate::state::OpenDocument;
use crate::support::{TestApp, at, record_events};

const NAME: &str = "/components/schemas/Cat/properties/name";

struct Form<'a> {
    _app: TestApp,
    document: Entity<OpenDocument>,
    view: Entity<DetailsForm>,
    events: Rc<RefCell<Vec<FormEvent>>>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Form<'a> {
    fn open(text: &str, subject: &str, cx: &'a mut TestAppContext) -> Self {
        let app = TestApp::start(cx);
        let document = app.open_text(text, cx);
        let snapshot = document.read_with(cx, |document, _| document.snapshot().clone());
        let (edited, subject) = (document.clone(), at(subject));
        let (view, cx) = cx.add_window_view(move |window, cx| DetailsForm::new(edited, snapshot, subject, window, cx));
        let events = record_events(&view, cx);
        Self {
            _app: app,
            document,
            view,
            events,
            cx,
        }
    }

    fn enter(&mut self, target: FieldTarget, text: &str) {
        self.view.update_in(self.cx, |form, window, cx| {
            let field = form.fields.iter().find(|field| field.info.target == target).unwrap();
            field.input.set_value(text, window, cx);
        });
    }

    fn leave(&mut self) {
        self.view.update(self.cx, DetailsForm::commit_all);
        self.cx.run_until_parked();
    }

    fn press_enter(&mut self, target: FieldTarget) {
        self.view.update(self.cx, |form, cx| {
            let index = form.fields.iter().position(|field| field.info.target == target);
            form.commit(index.unwrap(), true, cx);
        });
        self.cx.run_until_parked();
    }

    fn problem(&mut self, target: FieldTarget) -> Option<String> {
        self.view.read_with(self.cx, |form, _| {
            let field = form.fields.iter().find(|field| field.info.target == target);
            field.unwrap().problem.as_ref().map(ToString::to_string)
        })
    }

    fn text(&mut self) -> String {
        self.document
            .read_with(self.cx, |document, _| document.spec().text().to_owned())
    }

    fn undo(&mut self) {
        self.document.update(self.cx, OpenDocument::undo);
        self.cx.run_until_parked();
    }
}

const LONGEST: FieldTarget = FieldTarget::Keyword("maxLength");
const SHORTEST: FieldTarget = FieldTarget::Keyword("minLength");

#[gpui_kit::test]
fn leaving_without_a_change_writes_nothing(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.leave();
    form.enter(SHORTEST, "9");
    form.enter(SHORTEST, "1");
    form.leave();
    assert_eq!(form.text(), CAFE);
    assert!(!form.document.read_with(form.cx, |document, _| document.is_dirty()));
    assert!(form.events.borrow().is_empty());
}

#[gpui_kit::test]
fn one_field_changes_one_line_in_one_step(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.enter(SHORTEST, "3");
    form.leave();
    assert_eq!(form.text(), CAFE.replace("minLength: 1", "minLength: 3"));
    form.undo();
    assert_eq!(form.text(), CAFE);
}

#[gpui_kit::test]
fn an_emptied_field_leaves_the_spec(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.enter(SHORTEST, "");
    form.leave();
    assert_eq!(form.text(), CAFE.replace("          minLength: 1\n", ""));
}

#[gpui_kit::test]
fn a_value_that_cannot_be_read_is_not_written(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.enter(LONGEST, "many");
    form.leave();
    assert_eq!(form.text(), CAFE);
    assert!(form.problem(LONGEST).is_some());
}

#[gpui_kit::test]
fn an_edit_from_the_source_view_is_not_overwritten(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.enter(SHORTEST, "3");
    let typed = CAFE.replace("minLength: 1", "minLength: 7");
    form.document
        .update(form.cx, |document, cx| document.type_source(typed.clone(), cx));
    form.leave();
    assert_eq!(form.text(), typed);
    assert!(form.problem(SHORTEST).unwrap().contains("changed in the spec"));
    form.leave();
    assert_eq!(form.text(), typed, "leaving again must not write it either");
    form.press_enter(SHORTEST);
    assert_eq!(form.text(), typed.replace("minLength: 7", "minLength: 3"));
}

#[gpui_kit::test]
fn a_field_that_is_not_being_edited_follows_the_spec(cx: &mut TestAppContext) {
    let form = Form::open(CAFE, NAME, cx);
    form.document
        .update(form.cx, |document, cx| document.set(at(NAME).child("minLength"), 5, cx));
    form.cx.run_until_parked();
    let snapshot = form
        .document
        .read_with(form.cx, |document, _| document.snapshot().clone());
    form.view
        .update_in(form.cx, |view, window, cx| view.refresh(snapshot, window, cx));
    let shown = form.view.read_with(form.cx, |view, cx| {
        let field = view.fields.iter().find(|field| field.info.target == SHORTEST);
        field.unwrap().input.value(cx)
    });
    assert_eq!(shown.as_ref(), "5");
}

#[gpui_kit::test]
fn renaming_reports_where_the_property_went(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.enter(FieldTarget::Name, "title");
    form.leave();
    let to = at("/components/schemas/Cat/properties/title");
    let from = at(NAME);
    assert_eq!(
        *form.events.borrow(),
        [FormEvent::PropertyRenamed { from, to }, FormEvent::Settled]
    );
    assert!(form.text().contains("required: [title, mood]"));
}

#[gpui_kit::test]
fn a_name_that_is_taken_is_refused(cx: &mut TestAppContext) {
    let mut form = Form::open(CAFE, NAME, cx);
    form.enter(FieldTarget::Name, "mood");
    form.leave();
    assert_eq!(form.text(), CAFE);
    assert!(form.problem(FieldTarget::Name).unwrap().contains("already a property"));
}

#[gpui_kit::test]
fn a_property_can_become_a_link(cx: &mut TestAppContext) {
    let form = Form::open(CAFE, NAME, cx);
    form.view.update(form.cx, |view, cx| {
        view.choose_type(NewType::Link("Only".to_owned()), cx)
    });
    form.cx.run_until_parked();
    let written = form
        .document
        .read_with(form.cx, |document, _| document.spec().get(&at(NAME)).cloned());
    assert_eq!(written.unwrap()["$ref"], json!("#/components/schemas/Only"));
}
