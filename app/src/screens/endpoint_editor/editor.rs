mod adding;
mod body;
mod commands;
mod content;
mod fields;
mod general;
mod header;
mod parameters;
mod picker;
mod responses;
mod security;

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window,
    base::dock::{Panel, PanelEvent},
    div,
    prelude::FluentBuilder,
    px,
};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
    scroll,
};

use super::field::{FieldId, SpecField};
use super::model::{FormModel, shorten};
use super::place::ParameterId;
use crate::commands::{CloseSpec, Quit, SaveSpec, SaveSpecAs, SendRequest};
use crate::state::{AppState, ChangeOrigin, DocumentEvent, OpenDocument, OperationKey, Snapshot, View, WorkspaceEvent};

use adding::AddForm;
use picker::SchemaPicker;

const FIRST_ROWS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    General,
    Parameters,
    Body,
    Responses,
    Security,
}

pub struct EndpointEditorPanel {
    state: AppState,
    focus: FocusHandle,
    document: Option<Entity<OpenDocument>>,
    key: Option<OperationKey>,
    model: Option<FormModel>,
    fields: BTreeMap<FieldId, SpecField>,
    open_parameter: Option<ParameterId>,
    open_response: Option<String>,
    body_type: Option<String>,
    adding: Option<AddForm>,
    picker: Option<SchemaPicker>,
    failure: Option<(Section, String)>,
    shown_parameters: usize,
    shown_responses: usize,
    epoch: u64,
    in_flight: usize,
    last_serial: u64,
    document_events: Option<Subscription>,
    _workspace_events: Subscription,
}

impl EndpointEditorPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace_events = cx.subscribe_in(&state.workspace, window, |panel, _, event, window, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                panel.follow_active_document(window, cx);
            }
        });
        cx.on_release(|panel, cx| panel.commit_everything(cx)).detach();
        let mut panel = Self {
            state,
            focus: cx.focus_handle(),
            document: None,
            key: None,
            model: None,
            fields: BTreeMap::new(),
            open_parameter: None,
            open_response: None,
            body_type: None,
            adding: None,
            picker: None,
            failure: None,
            shown_parameters: FIRST_ROWS,
            shown_responses: FIRST_ROWS,
            epoch: 0,
            in_flight: 0,
            last_serial: 0,
            document_events: None,
            _workspace_events: workspace_events,
        };
        panel.follow_active_document(window, cx);
        panel
    }

    fn follow_active_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_everything(cx);
        self.document = self.state.active_document(cx);
        self.document_events = self
            .document
            .as_ref()
            .map(|document| cx.subscribe_in(document, window, Self::on_document_event));
        self.show_active_operation(window, cx);
    }

    fn on_document_event(
        &mut self,
        _: &Entity<OpenDocument>,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::ActiveOperationChanged => {
                self.commit_everything(cx);
                self.show_active_operation(window, cx);
            }
            DocumentEvent::Changed(origin) => {
                if let ChangeOrigin::Moved { from, to } = origin {
                    self.follow_move(from, to);
                }
                self.refresh(window, cx);
            }
            DocumentEvent::StatusChanged => cx.notify(),
            _ => {}
        }
    }

    fn show_active_operation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let document = self.document.as_ref().map(|document| document.read(cx));
        self.key = document.and_then(|document| document.active_operation().cloned());
        self.epoch += 1;
        self.in_flight = 0;
        self.model = None;
        self.fields.clear();
        self.open_parameter = None;
        self.open_response = None;
        self.body_type = None;
        self.adding = None;
        self.picker = None;
        self.failure = None;
        self.shown_parameters = FIRST_ROWS;
        self.shown_responses = FIRST_ROWS;
        self.refresh(window, cx);
    }

    fn snapshot(&self, cx: &App) -> Option<Arc<Snapshot>> {
        Some(Arc::clone(self.document.as_ref()?.read(cx).snapshot()))
    }

    fn follow_move(&mut self, from: &OperationKey, to: &OperationKey) {
        if self.key.as_ref() != Some(from) {
            return;
        }
        self.key = Some(to.clone());
        if let Some(model) = &mut self.model {
            model.key = to.clone();
        }
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let (Some(snapshot), Some(key)) = (self.snapshot(cx), self.key.clone()) else {
            return;
        };
        let spec = &snapshot.document;
        if spec.syntax_error().is_some() {
            return;
        }
        let Some(model) = FormModel::read(spec, &key) else {
            self.model = None;
            self.fields.clear();
            return;
        };
        let before = self.model.replace(model);
        self.follow_open_rows(before.as_ref());
        self.refresh_fields(spec, window, cx);
    }

    fn follow_open_rows(&mut self, before: Option<&FormModel>) {
        let (Some(before), Some(model)) = (before, &self.model) else {
            return;
        };
        let parameter = self.open_parameter.take();
        self.open_parameter = parameter.and_then(|id| model.follow_parameter(before, &id));
        let response = self.open_response.take();
        self.open_response = response.and_then(|status| model.follow_response(before, &status));
    }

    fn is_locked(&self) -> bool {
        self.model.as_ref().is_some_and(|model| model.shared_path.is_some())
    }

    fn show_view(&self, view: View, cx: &mut Context<Self>) {
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(view, cx));
    }

    fn open_schema(&mut self, name: String, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| document.select_schema(Some(name), cx));
            self.show_view(View::Schemas, cx);
        }
    }

    fn unavailable(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(document) = &self.document else {
            let empty = EmptyState::new(Mascot::Idle, "No spec open");
            return Some(
                empty
                    .message("Open an OpenAPI file to edit its endpoints.")
                    .into_any_element(),
            );
        };
        let document = document.read(cx);
        if let Some(problem) = document.spec().syntax_error() {
            let message = format!(
                "Line {}: {} Fix it in the source view, and the form comes back.",
                problem.line,
                shorten(&problem.message)
            );
            let open = Button::new("open-source", "Open the source view")
                .icon(Icon::Code)
                .on_click(cx.listener(|panel, _, _, cx| panel.show_view(View::Source, cx)));
            let empty = EmptyState::new(Mascot::Client, "This spec has a syntax error");
            return Some(empty.message(message).action(open).into_any_element());
        }
        let Some(key) = &self.key else {
            let empty = EmptyState::new(Mascot::Idle, "No endpoint open");
            return Some(
                empty
                    .message("Choose an endpoint from the list to edit it.")
                    .into_any_element(),
            );
        };
        self.model.is_none().then(|| {
            let message = format!(
                "{} is no longer in this spec. Undo brings it back.",
                shorten(&key.to_string())
            );
            EmptyState::new(Mascot::Client, "This endpoint is gone")
                .message(message)
                .into_any_element()
        })
    }

    fn failure_in(&self, section: Section, cx: &App) -> Option<impl IntoElement + use<>> {
        let (_, message) = self.failure.as_ref().filter(|(failed, _)| *failed == section)?;
        let text = note(message.clone()).wrap().color(cx.colors().server);
        Some(div().px(px(12.)).py(px(8.)).line_below(cx).child(text))
    }
}

fn section_header(title: &'static str, cx: &App) -> gpui_kit::Div {
    line()
        .flex_none()
        .min_h(px(50.))
        .px(px(10.))
        .line_below(cx)
        .child(subheading(title))
}

fn shared_notice(name: &str, what: &str) -> Notice {
    let name = shorten(name);
    let text = format!("This {what} is the shared component {name}. Changes here apply everywhere it is used.");
    Notice::new(Icon::Link, text)
}

impl EventEmitter<PanelEvent> for EndpointEditorPanel {}

impl Focusable for EndpointEditorPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for EndpointEditorPanel {
    fn panel_name(&self) -> &'static str {
        "endpoint-editor"
    }
}

impl PanelFace for EndpointEditorPanel {
    fn title(&self, cx: &App) -> SharedString {
        let document = self.document.as_ref().map(|document| document.read(cx));
        let operation = document.zip(self.key.as_ref());
        let operation = operation.and_then(|(document, key)| document.outline().operation(key));
        match operation {
            Some(operation) => {
                let summary = operation
                    .summary
                    .as_deref()
                    .filter(|summary| !summary.trim().is_empty());
                shorten(summary.unwrap_or(&operation.path)).into()
            }
            None => "Endpoint editor".into(),
        }
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(match &self.key {
            Some(key) => PanelMark::Method(key.method.to_string().into()),
            None => PanelMark::Icon(Icon::Pencil),
        })
    }

    fn is_dirty(&self, cx: &App) -> bool {
        let is_unsaved = |document: &Entity<OpenDocument>| document.read(cx).is_dirty();
        self.key.is_some() && self.document.as_ref().is_some_and(is_unsaved)
    }
}

impl Render for EndpointEditorPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(cx.colors().panel)
            .track_focus(&self.focus)
            .on_action(cx.listener(|panel, _: &SaveSpec, _, cx| panel.commit_and_pass_on(cx)))
            .on_action(cx.listener(|panel, _: &SaveSpecAs, _, cx| panel.commit_and_pass_on(cx)))
            .on_action(cx.listener(|panel, _: &CloseSpec, _, cx| panel.commit_and_pass_on(cx)))
            .on_action(cx.listener(|panel, _: &SendRequest, _, cx| panel.commit_and_pass_on(cx)))
            .on_action(cx.listener(|panel, _: &Quit, _, cx| panel.commit_and_pass_on(cx)));
        if let Some(message) = self.unavailable(cx) {
            return root.child(message);
        }
        let Some(model) = self.model.clone() else { return root };
        let form = scroll::vertical("form")
            .flex_1()
            .min_h_0()
            .child(self.general(&model, window, cx))
            .child(self.parameters(&model, window, cx))
            .child(self.body(&model, window, cx))
            .child(self.responses(&model, window, cx))
            .child(self.security(&model, window, cx));
        root.child(self.header(&model, window, cx))
            .child(form)
            .when_some(self.schema_picker(window, cx), |root, picker| root.child(picker))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/editor.rs"]
mod tests;
