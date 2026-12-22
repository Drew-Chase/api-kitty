use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement, Styled, Task, Window, component::input::InputEvent, px,
};
use kitten_spec::{Document, Method, SpecError};
use kitten_ui::prelude::*;
use serde_json::Value;

use super::EndpointEditorPanel;
use crate::screens::endpoint_editor::edits::{Outcome, failure_of};
use crate::screens::endpoint_editor::field::{Entry, FieldId, SpecField, Target};
use crate::screens::endpoint_editor::model::ParameterRow;
use crate::screens::endpoint_editor::place::{Level, Part, Place};
use crate::state::{EditError, OperationKey};

const PAUSE: Duration = Duration::from_millis(800);
const CONFLICT: &str = "This was changed somewhere else while you were typing.";
const NOT_EDITABLE: &str = "This has a value the form can't show. Edit it in the source view.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    Pause,
    Done,
    Leaving,
}

impl EndpointEditorPanel {
    fn target_of(&self, id: FieldId) -> Option<Target> {
        let key = self.key.clone()?;
        let text = |part, field| {
            let place = Place::new(&key, part);
            Some(Target::Entry(Entry::Text { place, field }))
        };
        match id {
            FieldId::Path => Some(Target::Path(key)),
            FieldId::Summary => text(Part::Endpoint, "summary"),
            FieldId::OperationId => text(Part::Endpoint, "operationId"),
            FieldId::Description => text(Part::Endpoint, "description"),
            FieldId::ParameterName => {
                let id = self.open_parameter.clone()?;
                Some(Target::Entry(Entry::ParameterName(key, id)))
            }
            FieldId::ParameterDescription => text(Part::Parameter(self.open_parameter.clone()?), "description"),
            FieldId::ResponseStatus => {
                let status = self.open_response.clone()?;
                Some(Target::Entry(Entry::Status(key, status)))
            }
            FieldId::ResponseDescription => text(Part::Response(self.open_response.clone()?), "description"),
        }
    }

    pub(super) fn refresh_fields(&mut self, spec: &Document, window: &mut Window, cx: &mut Context<Self>) {
        for id in FieldId::ALL {
            let Some(target) = self.target_of(id) else {
                self.fields.remove(&id);
                continue;
            };
            match self.fields.get_mut(&id) {
                Some(field) => {
                    field.target = target;
                    field.refresh(spec, window, cx);
                }
                None => {
                    let mut field = SpecField::new(id, target, spec, Self::on_input, window, cx);
                    self.last_serial += 1;
                    field.serial = self.last_serial;
                    self.fields.insert(id, field);
                }
            }
        }
    }

    pub(super) fn reopen_fields(&mut self, ids: [FieldId; 2], window: &mut Window, cx: &mut Context<Self>) {
        for id in ids {
            self.commit(id, Cause::Leaving, cx);
            self.fields.remove(&id);
        }
        if let Some(snapshot) = self.snapshot(cx) {
            self.refresh_fields(&snapshot.document, window, cx);
        }
        cx.notify();
    }

    fn on_input(&mut self, id: FieldId, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => self.commit_after_pause(id, cx),
            InputEvent::Blur => self.commit(id, Cause::Done, cx),
            InputEvent::PressEnter { .. } if !id.has_lines() => self.commit(id, Cause::Done, cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        }
    }

    fn commit_after_pause(&mut self, id: FieldId, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get_mut(&id) else { return };
        field.problem = None;
        cx.notify();
        if id.is_name() {
            return;
        }
        let pause = cx.background_executor().timer(PAUSE);
        field.pause = Some(cx.spawn(async move |panel, cx| {
            pause.await;
            let _ = panel.update(cx, |panel, cx| panel.commit(id, Cause::Pause, cx));
        }));
    }

    pub(super) fn commit_and_pass_on(&mut self, cx: &mut Context<Self>) {
        self.commit_all(cx);
        cx.propagate();
    }

    pub(super) fn commit_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<_> = self.fields.keys().copied().collect();
        for id in ids {
            self.commit(id, Cause::Leaving, cx);
        }
    }

    pub(super) fn commit_everything(&mut self, cx: &mut App) {
        let Some(document) = self.document.clone() else { return };
        for mut field in std::mem::take(&mut self.fields).into_values() {
            let Some(after) = edited_text(&mut field, Cause::Leaving, cx) else {
                continue;
            };
            let before = field.sync.expected();
            let written = document.update(cx, |document, cx| match field.target {
                Target::Path(key) => {
                    let moved = document.move_operation(&key, after.unwrap_or_default(), key.method, cx);
                    cx.spawn(async move |_, _| moved.await.map(|_| Outcome::Done))
                }
                Target::Entry(entry) => document.try_edit(move |spec| entry.write(spec, before.as_ref(), after), cx),
            });
            let workspace = self.state.workspace.clone();
            cx.spawn(async move |cx| {
                if let Some(message) = failure_of(written.await) {
                    workspace.update(cx, |workspace, cx| workspace.notify_error(message, cx));
                }
            })
            .detach();
        }
    }

    pub(super) fn commit(&mut self, id: FieldId, cause: Cause, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get_mut(&id) else { return };
        let Some(after) = edited_text(field, cause, cx) else {
            cx.notify();
            return;
        };
        if self.in_flight > 0 && cause != Cause::Leaving {
            field.is_waiting = true;
            return;
        }
        let before = field.sync.expected();
        field.pause = None;
        field.sync.sending(after.clone().map(Value::String));
        let target = field.target.clone();
        let serial = field.serial;
        let written = match target {
            Target::Path(key) => {
                let method = key.method;
                self.move_endpoint(key, after.unwrap_or_default(), method, cx)
            }
            Target::Entry(entry) => self.write(move |spec| entry.write(spec, before.as_ref(), after), cx),
        };
        self.in_flight += 1;
        let epoch = self.epoch;
        cx.spawn(async move |panel, cx| {
            let failure = failure_of(written.await);
            let _ = panel.update(cx, |panel, cx| panel.finish_field(id, serial, epoch, failure, cx));
        })
        .detach();
    }

    fn finish_field(&mut self, id: FieldId, serial: u64, epoch: u64, failure: Option<String>, cx: &mut Context<Self>) {
        if epoch == self.epoch {
            self.in_flight = self.in_flight.saturating_sub(1);
        }
        match self.fields.get_mut(&id).filter(|field| field.serial == serial) {
            Some(field) => {
                field.sync.finished();
                field.problem = failure;
            }
            None => {
                if let Some(message) = failure {
                    let workspace = self.state.workspace.clone();
                    workspace.update(cx, |workspace, cx| workspace.notify_error(message, cx));
                }
            }
        }
        self.commit_waiting(cx);
        cx.notify();
    }

    fn commit_waiting(&mut self, cx: &mut Context<Self>) {
        let waiting = self.fields.values_mut().filter(|field| field.is_waiting);
        let ids: Vec<_> = waiting
            .map(|field| {
                field.is_waiting = false;
                field.id
            })
            .collect();
        for id in ids {
            self.commit(id, Cause::Done, cx);
        }
    }

    pub(super) fn field(&self, id: FieldId, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(field) = self.fields.get(&id) else {
            return Field::new(id.label(), spacer()).into_any_element();
        };
        let is_disabled = id == FieldId::Path && self.is_locked();
        let control = column()
            .gap(px(4.))
            .child(field.element(id.label(), is_disabled, window, cx))
            .children(field.sync.has_conflict().then(|| self.conflict_choices(id, cx)));
        let error = if field.sync.has_conflict() {
            Some(CONFLICT.to_owned())
        } else {
            field.problem.clone()
        };
        let hint = (!field.sync.is_lossless()).then_some(NOT_EDITABLE);
        let field = Field::new(id.label(), control).error(error);
        match hint {
            Some(hint) => field.hint(hint).into_any_element(),
            None => field.into_any_element(),
        }
    }

    fn conflict_choices(&self, id: FieldId, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let keep =
            Button::new(("keep-mine", id as usize), "Keep mine").on_click(cx.listener(move |panel, _, _, cx| {
                if let Some(field) = panel.fields.get_mut(&id) {
                    field.sync.keep_typed();
                }
                panel.commit(id, Cause::Done, cx);
                cx.notify();
            }));
        let take = Button::new(("take-theirs", id as usize), "Use the spec's").on_click(cx.listener(
            move |panel, _, window, cx| {
                if let Some(field) = panel.fields.get_mut(&id) {
                    field.take_theirs(window, cx);
                }
                cx.notify();
            },
        ));
        line().flex_wrap().child(keep).child(take)
    }

    pub(super) fn move_endpoint(
        &self,
        from: OperationKey,
        path: String,
        method: Method,
        cx: &mut Context<Self>,
    ) -> Task<Result<Outcome, EditError>> {
        let Some(document) = &self.document else {
            return Task::ready(Err(EditError::Closed));
        };
        let left_behind = self.path_parameters_left_behind(&from, &path, cx);
        let moved = document.update(cx, |document, cx| {
            document.move_operation(&from, path.clone(), method, cx)
        });
        let workspace = self.state.workspace.clone();
        cx.spawn(async move |_, cx| match moved.await {
            Ok(_) => {
                if let Some(message) = left_behind {
                    workspace.update(cx, |workspace, cx| workspace.notify_info(message, cx));
                }
                Ok(Outcome::Done)
            }
            Err(EditError::Spec(SpecError::AlreadyExists(_))) => {
                Ok(Outcome::Refused(format!("{method} {path} is already in this spec.")))
            }
            Err(EditError::Spec(SpecError::NotFound(_))) => Ok(Outcome::Gone),
            Err(error) => Err(error),
        })
    }

    fn path_parameters_left_behind(&self, from: &OperationKey, path: &str, cx: &App) -> Option<String> {
        let has_path_parameters =
            |parameters: &[ParameterRow]| parameters.iter().any(|row| row.id.level == Level::Path);
        let is_shared = self
            .model
            .as_ref()
            .is_some_and(|model| has_path_parameters(&model.parameters));
        let operations = &self.document.as_ref()?.read(cx).outline().operations;
        let has_neighbors = operations
            .iter()
            .filter(|operation| operation.path == from.path)
            .count()
            > 1;
        (is_shared && has_neighbors && path != from.path).then(|| {
            format!(
                "The parameters shared by {} stayed there. Add the ones {path} still needs.",
                from.path
            )
        })
    }
}

fn edited_text(field: &mut SpecField, cause: Cause, cx: &App) -> Option<Option<String>> {
    let typed = field.typed(cx);
    let text = if field.id.is_name() {
        typed.trim().to_owned()
    } else {
        typed
    };
    if !field.sync.is_edited(&text) || field.sync.has_conflict() || field.sync.is_sent(&text) {
        return None;
    }
    if !text.trim().is_empty() {
        return Some(Some(text));
    }
    match field.id.when_empty() {
        None => Some(None),
        Some(reason) => {
            if cause != Cause::Pause {
                field.problem = Some(reason.to_owned());
            }
            None
        }
    }
}
