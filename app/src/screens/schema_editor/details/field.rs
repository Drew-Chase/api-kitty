use gpui_kit::{AnyElement, App, IntoElement, SharedString, Subscription, Window, prelude::FluentBuilder};
use kitten_ui::prelude::*;
use serde_json::Value;

use super::fields::{DESCRIPTION, FieldInfo, FieldTarget};
use super::input::{TextInput, paragraph_box};
use crate::screens::schema_editor::model::value::text_of;

const ELSEWHERE: &str = "Edit this value in the source view.";

pub struct FieldEditor {
    pub info: FieldInfo,
    pub input: TextInput,
    pub seen: Option<Value>,
    pub problem: Option<SharedString>,
    shown: SharedString,
    needs_enter: bool,
    is_read_only: bool,
    _events: Subscription,
}

impl FieldInfo {
    pub fn input(&self, value: Option<&Value>, window: &mut Window, cx: &mut App) -> TextInput {
        let text = value.map(text_of).unwrap_or_default();
        if self.target == FieldTarget::Keyword(DESCRIPTION) {
            TextInput::paragraph(&text, self.placeholder, window, cx)
        } else {
            TextInput::line(&text, self.placeholder, window, cx)
        }
    }
}

impl FieldEditor {
    pub fn new(info: FieldInfo, seen: Option<Value>, input: TextInput, events: Subscription, cx: &App) -> Self {
        let mut field = Self {
            info,
            input,
            seen: None,
            problem: None,
            shown: SharedString::default(),
            needs_enter: false,
            is_read_only: false,
            _events: events,
        };
        field.accept(seen, cx);
        field
    }

    fn accept(&mut self, seen: Option<Value>, cx: &App) {
        self.shown = self.input.value(cx);
        let can_show = |value: &Value| self.info.entry.can_show(value) && text_of(value) == *self.shown;
        self.is_read_only = !seen.as_ref().is_none_or(can_show);
        self.seen = seen;
        self.problem = None;
        self.needs_enter = false;
    }

    pub fn show(&mut self, value: Option<Value>, window: &mut Window, cx: &mut App) {
        let text = value.as_ref().map(text_of).unwrap_or_default();
        if self.input.value(cx) != text {
            self.input.set_value(&text, window, cx);
        }
        self.accept(value, cx);
    }

    pub fn follow(&mut self, value: Option<Value>, window: &mut Window, cx: &mut App) {
        if value != self.seen && !self.is_edited(cx) {
            self.show(value, window, cx);
        }
    }

    pub fn is_edited(&self, cx: &App) -> bool {
        !self.is_read_only && self.input.value(cx) != self.shown
    }

    pub fn typed(&mut self) -> bool {
        self.needs_enter = false;
        self.problem.take().is_some()
    }

    pub fn is_ready(&self, by_enter: bool, cx: &App) -> bool {
        self.is_edited(cx) && (by_enter || !self.needs_enter)
    }

    pub fn read(&self, cx: &App) -> Result<Option<Value>, &'static str> {
        let text = self.input.value(cx);
        if text.is_empty() {
            return Ok(None);
        }
        self.info.entry.read(&text).map(Some)
    }

    pub fn sent(&mut self, value: Option<Value>, cx: &App) {
        self.shown = self.input.value(cx);
        self.seen = value;
        self.problem = None;
    }

    pub fn refused(&mut self, message: SharedString, current: Option<Value>) {
        self.shown = current.as_ref().map(text_of).unwrap_or_default().into();
        self.seen = current;
        self.problem = Some(message);
        self.needs_enter = true;
    }

    pub fn element(&self, is_editable: bool, window: &Window, cx: &App) -> AnyElement {
        let is_wrong = self.problem.is_some();
        let is_locked = self.is_read_only || !is_editable;
        let control = match &self.input {
            TextInput::Line(state) => TextField::new(state)
                .accessible_label(self.info.title)
                .invalid(is_wrong)
                .read_only(is_locked)
                .into_any_element(),
            TextInput::Paragraph(state) => {
                paragraph_box(state, self.info.title, is_locked, is_wrong, window, cx).into_any_element()
            }
        };
        Field::new(self.info.title, control)
            .map(|field| {
                if self.is_read_only {
                    field.hint(ELSEWHERE)
                } else {
                    field
                }
            })
            .error(self.problem.clone())
            .into_any_element()
    }
}
