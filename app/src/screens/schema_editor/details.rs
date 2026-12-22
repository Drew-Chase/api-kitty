mod field;
mod fields;
mod input;
mod view;

use std::sync::Arc;

use gpui_kit::{Context, Entity, EventEmitter, SharedString, Subscription, Window};
use kitten_spec::{Document, OpenApiVersion, Pointer};
use kitten_ui::text_field::text_state;
use serde_json::Value;

use gpui_kit::component::input::{InputEvent, InputState};

use self::field::FieldEditor;
use self::fields::{FORMAT, FieldInfo, FieldTarget, fields_for};
use super::edit::{
    self, Edited, Keyword, NewType, add_allowed_value, change_type, remove_allowed_value, rename_property,
    rename_schema, set_flag, set_keyword, set_nullable, version_of,
};
use super::model::kind::kind_of;
use super::model::tree::property_name;
use super::model::value::Entry;
use super::run::{Outcome, notify_error, run};
use crate::state::{OpenDocument, Snapshot};

#[derive(Clone, Debug, PartialEq)]
pub enum FormEvent {
    Settled,
    Refused(SharedString),
    PropertyRenamed { from: Pointer, to: Pointer },
    SchemaRenamed { from: String, to: String },
    OpenSchema(String),
    ChooseLink(Pointer),
    EditPart(Pointer),
}

pub struct DetailsForm {
    document: Entity<OpenDocument>,
    snapshot: Arc<Snapshot>,
    subject: Pointer,
    fields: Vec<FieldEditor>,
    new_value: Option<NewValue>,
    running: usize,
}

struct NewValue {
    input: Entity<InputState>,
    problem: Option<SharedString>,
    _events: Subscription,
}

impl EventEmitter<FormEvent> for DetailsForm {}

impl DetailsForm {
    pub fn new(
        document: Entity<OpenDocument>,
        snapshot: Arc<Snapshot>,
        subject: Pointer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut form = Self {
            document,
            snapshot,
            subject,
            fields: Vec::new(),
            new_value: None,
            running: 0,
        };
        form.sync_fields(window, cx);
        form
    }

    pub fn subject(&self) -> &Pointer {
        &self.subject
    }

    pub fn is_busy(&self) -> bool {
        self.running > 0
    }

    pub fn refresh(&mut self, snapshot: Arc<Snapshot>, window: &mut Window, cx: &mut Context<Self>) {
        self.snapshot = snapshot;
        self.sync_fields(window, cx);
        cx.notify();
    }

    pub fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.fields.iter().find(|field| field.info.target == FieldTarget::Name) {
            field.input.focus_and_select(window, cx);
        }
    }

    pub fn commit_all(&mut self, cx: &mut Context<Self>) {
        for index in 0..self.fields.len() {
            self.commit(index, false, cx);
        }
    }

    fn version(&self) -> OpenApiVersion {
        version_of(&self.snapshot.document)
    }

    fn schema(&self) -> &Value {
        self.snapshot.document.get(&self.subject).unwrap_or(&Value::Null)
    }

    fn is_editable(&self) -> bool {
        self.snapshot.document.syntax_error().is_none()
    }

    fn schema_name(&self) -> Option<&str> {
        match self.subject.segments() {
            [_, _, name] => Some(name),
            _ => None,
        }
    }

    fn own_name(&self) -> Option<&str> {
        property_name(&self.subject).or_else(|| self.schema_name())
    }

    fn value_of(&self, target: FieldTarget) -> Option<Value> {
        match target {
            FieldTarget::Name => self.own_name().map(Value::from),
            FieldTarget::Keyword(name) => self.schema().get(name).cloned(),
        }
    }

    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = fields_for(self.schema(), self.version(), self.own_name().is_some());
        let mut known = std::mem::take(&mut self.fields);
        for info in wanted {
            let value = self.value_of(info.target);
            let field = match known.iter().position(|field| field.info == info) {
                Some(index) => {
                    let mut field = known.swap_remove(index);
                    field.follow(value, window, cx);
                    field
                }
                None => Self::new_field(info, value, window, cx),
            };
            self.fields.push(field);
        }
    }

    fn new_field(info: FieldInfo, value: Option<Value>, window: &mut Window, cx: &mut Context<Self>) -> FieldEditor {
        let input = info.input(value.as_ref(), window, cx);
        let events = input.subscribe(window, cx, move |form, event, window, cx| {
            form.on_input(info.target, event, window, cx);
        });
        FieldEditor::new(info, value, input, events, cx)
    }

    fn on_input(&mut self, target: FieldTarget, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.fields.iter().position(|field| field.info.target == target) else {
            return;
        };
        match event {
            InputEvent::Change => {
                if self.fields[index].typed() {
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => self.commit(index, true, cx),
            InputEvent::Blur => {
                self.commit(index, false, cx);
                cx.notify();
            }
            InputEvent::Focus => cx.notify(),
        }
    }

    fn commit(&mut self, index: usize, by_enter: bool, cx: &mut Context<Self>) {
        let field = &mut self.fields[index];
        if !field.is_ready(by_enter, cx) {
            return;
        }
        match field.info.target {
            FieldTarget::Name => self.rename(index, cx),
            FieldTarget::Keyword(name) => match field.read(cx) {
                Ok(value) => {
                    let keyword = Keyword {
                        schema: self.subject.clone(),
                        name,
                        seen: field.seen.clone(),
                    };
                    field.sent(value.clone(), cx);
                    let written = self.run(move |spec| set_keyword(spec, &keyword, value), cx);
                    self.finish_field(FieldTarget::Keyword(name), written, cx, |_, (), _| {});
                }
                Err(problem) => {
                    field.problem = Some(problem.into());
                    cx.notify();
                }
            },
        }
    }

    fn rename(&mut self, index: usize, cx: &mut Context<Self>) {
        let field = &mut self.fields[index];
        let name = field.input.value(cx).to_string();
        field.sent(Some(Value::from(name.trim())), cx);
        let subject = self.subject.clone();
        if let Some(from) = self.schema_name().map(str::to_owned) {
            let old = from.clone();
            let renamed = self.run(move |spec| rename_schema(spec, &old, &name), cx);
            self.finish_field(FieldTarget::Name, renamed, cx, move |form, to, cx| {
                form.subject = edit::schema_pointer(&to);
                cx.emit(FormEvent::SchemaRenamed { from, to });
            });
        } else {
            let property = subject.clone();
            let renamed = self.run(move |spec| rename_property(spec, &property, &name), cx);
            self.finish_field(FieldTarget::Name, renamed, cx, move |form, to, cx| {
                form.subject = to.clone();
                cx.emit(FormEvent::PropertyRenamed { from: subject, to });
            });
        }
    }

    fn run<T: Send + 'static>(
        &mut self,
        change: impl FnOnce(&mut Document) -> Edited<T> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Outcome<T> {
        self.running += 1;
        run(&self.document, change, cx)
    }

    fn finish_field<T: 'static>(
        &self,
        target: FieldTarget,
        outcome: Outcome<T>,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.finish(outcome, cx, move |form, outcome, cx| match outcome {
            Ok(value) => done(form, value, cx),
            Err(message) => {
                form.snapshot = Arc::clone(form.document.read(cx).snapshot());
                let current = form.value_of(target);
                match form.fields.iter_mut().find(|field| field.info.target == target) {
                    Some(field) => field.refused(message.clone(), current),
                    None => notify_error(message.clone(), cx),
                }
                cx.emit(FormEvent::Refused(message));
            }
        });
    }

    fn finish_choice(&self, outcome: Outcome<()>, cx: &mut Context<Self>) {
        self.finish(outcome, cx, |_, outcome, cx| {
            if let Err(message) = outcome {
                notify_error(message, cx);
            }
        });
    }

    fn finish<T: 'static>(
        &self,
        outcome: Outcome<T>,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Result<T, SharedString>, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |form, cx| {
            let outcome = outcome.await;
            let problem = outcome.as_ref().err().cloned();
            let shown = form.update(cx, |form, cx| {
                form.running -= 1;
                done(form, outcome, cx);
                cx.emit(FormEvent::Settled);
                cx.notify();
            });
            if let (Err(_), Some(problem)) = (shown, problem) {
                cx.update(|cx| notify_error(problem, cx));
            }
        })
        .detach();
    }

    fn keyword(&self, name: &'static str) -> Keyword {
        Keyword {
            schema: self.subject.clone(),
            name,
            seen: self.schema().get(name).cloned(),
        }
    }

    pub fn choose_type(&mut self, wanted: NewType, cx: &mut Context<Self>) {
        let (subject, seen) = (self.subject.clone(), self.schema().clone());
        let changed = self.run(move |spec| change_type(spec, &subject, &seen, &wanted), cx);
        self.finish_choice(changed, cx);
    }

    fn choose_value(&mut self, name: &'static str, value: Option<Value>, cx: &mut Context<Self>) {
        let keyword = self.keyword(name);
        let changed = self.run(move |spec| set_keyword(spec, &keyword, value), cx);
        self.finish_choice(changed, cx);
    }

    fn choose_format(&mut self, format: &str, window: &mut Window, cx: &mut Context<Self>) {
        let format = Some(Value::from(format));
        let target = FieldTarget::Keyword(FORMAT);
        if let Some(field) = self.fields.iter_mut().find(|field| field.info.target == target) {
            field.show(
                self.snapshot.document.get(&self.subject.child(FORMAT)).cloned(),
                window,
                cx,
            );
        }
        self.choose_value(FORMAT, format, cx);
    }

    fn switch(&mut self, name: &'static str, on: bool, cx: &mut Context<Self>) {
        let keyword = self.keyword(name);
        let changed = self.run(move |spec| set_flag(spec, &keyword, on), cx);
        self.finish_choice(changed, cx);
    }

    fn switch_null(&mut self, on: bool, cx: &mut Context<Self>) {
        let subject = self.subject.clone();
        let changed = self.run(move |spec| set_nullable(spec, &subject, on), cx);
        self.finish_choice(changed, cx);
    }

    fn remove_value(&mut self, value: Value, cx: &mut Context<Self>) {
        let subject = self.subject.clone();
        let changed = self.run(move |spec| remove_allowed_value(spec, &subject, &value), cx);
        self.finish_choice(changed, cx);
    }

    fn start_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = text_state("", "New value", window, cx);
        input.update(cx, |input, cx| input.focus(window, cx));
        let events = cx.subscribe_in(
            &input,
            window,
            |form, input, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => form.add_value(window, cx),
                InputEvent::Blur if input.read(cx).value().is_empty() => {
                    form.new_value = None;
                    cx.notify();
                }
                InputEvent::Change => {
                    if let Some(new_value) = &mut form.new_value {
                        new_value.problem = None;
                    }
                    cx.notify();
                }
                _ => {}
            },
        );
        self.new_value = Some(NewValue {
            input,
            problem: None,
            _events: events,
        });
        cx.notify();
    }

    fn add_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entry = Entry::for_kind(self.schema().as_object().and_then(kind_of));
        let Some(new_value) = &mut self.new_value else { return };
        let text = new_value.input.read(cx).value();
        if text.is_empty() {
            return;
        }
        let value = match entry.read(&text) {
            Ok(value) => value,
            Err(problem) => {
                new_value.problem = Some(problem.into());
                cx.notify();
                return;
            }
        };
        new_value.input.update(cx, |input, cx| input.set_value("", window, cx));
        let subject = self.subject.clone();
        let added = self.run(move |spec| add_allowed_value(spec, &subject, value), cx);
        self.finish(added, cx, |form, outcome, cx| match (outcome, &mut form.new_value) {
            (Ok(()), _) => {}
            (Err(message), Some(new_value)) => new_value.problem = Some(message),
            (Err(message), None) => notify_error(message, cx),
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/details.rs"]
mod tests;
