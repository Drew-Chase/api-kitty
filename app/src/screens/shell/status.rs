mod message;

use std::time::Duration;

use gpui_kit::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Task, Window, div, px,
};
use kitten_spec::{Format, Pointer, Severity};
use kitten_ui::{frame, prelude::*};

use crate::state::{AppState, ChangedPlace, DocumentEvent, OpenDocument, View, WorkspaceEvent};
use message::{Message, counted, message};

const COUNT_DELAY: Duration = Duration::from_millis(400);
const MOST_TO_COMPARE: usize = 400;

pub struct StatusBar {
    state: AppState,
    is_asking: bool,
    changed_endpoints: Option<usize>,
    schema_uses: Option<usize>,
    counting_changes: Option<Task<()>>,
    counting_uses: Option<Task<()>>,
    document_events: Option<Subscription>,
    session_changes: Option<Subscription>,
    _workspace: Subscription,
}

impl StatusBar {
    pub fn new(state: AppState, cx: &mut Context<Self>) -> Self {
        let workspace = cx.subscribe(&state.workspace, |status, _, event, cx| match event {
            WorkspaceEvent::ActiveDocumentChanged => status.follow_document(cx),
            WorkspaceEvent::ViewChanged => status.count_uses(cx),
            WorkspaceEvent::OpeningChanged => cx.notify(),
            _ => {}
        });
        let mut status = Self {
            state,
            is_asking: false,
            changed_endpoints: None,
            schema_uses: None,
            counting_changes: None,
            counting_uses: None,
            document_events: None,
            session_changes: None,
            _workspace: workspace,
        };
        status.follow_document(cx);
        status
    }

    pub fn show_question(&mut self, is_asking: bool, cx: &mut Context<Self>) {
        self.is_asking = is_asking;
        cx.notify();
    }

    fn follow_document(&mut self, cx: &mut Context<Self>) {
        let document = self.state.active_document(cx);
        self.document_events = document.map(|document| cx.subscribe(&document, Self::on_document_event));
        self.follow_session(cx);
        self.count_changes_soon(cx);
        self.count_uses(cx);
    }

    fn on_document_event(&mut self, _: Entity<OpenDocument>, event: &DocumentEvent, cx: &mut Context<Self>) {
        match event {
            DocumentEvent::Changed(_) | DocumentEvent::Saved => {
                self.count_changes_soon(cx);
                self.count_uses(cx);
            }
            DocumentEvent::SchemaSelected => self.count_uses(cx),
            DocumentEvent::ActiveOperationChanged => self.follow_session(cx),
            _ => cx.notify(),
        }
    }

    fn follow_session(&mut self, cx: &mut Context<Self>) {
        let document = self.state.active_document(cx);
        let session = document.and_then(|document| document.read(cx).active_session().cloned());
        self.session_changes = session.map(|session| cx.observe(&session, |_, _, cx| cx.notify()));
        cx.notify();
    }

    fn count_changes_soon(&mut self, cx: &mut Context<Self>) {
        self.changed_endpoints = None;
        self.counting_changes = Some(cx.spawn(async move |status, cx| {
            cx.background_executor().timer(COUNT_DELAY).await;
            let _ = status.update(cx, |status, cx| {
                status.changed_endpoints = status.count_changed_endpoints(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn count_changed_endpoints(&self, cx: &Context<Self>) -> Option<usize> {
        let document = self.state.active_document(cx)?;
        let document = document.read(cx);
        let outline = document.outline();
        if outline.operations.len() + outline.schemas.len() > MOST_TO_COMPARE {
            return None;
        }
        let changes = document.unsaved_changes();
        let is_endpoint = |place: &ChangedPlace| matches!(place, ChangedPlace::Operation(_));
        Some(changes.iter().filter(|change| is_endpoint(&change.place)).count())
    }

    fn count_uses(&mut self, cx: &mut Context<Self>) {
        self.schema_uses = None;
        self.counting_uses = self.start_counting_uses(cx);
        cx.notify();
    }

    fn start_counting_uses(&self, cx: &Context<Self>) -> Option<Task<()>> {
        if self.state.workspace.read(cx).view() != View::Schemas {
            return None;
        }
        let document = self.state.active_document(cx)?;
        let document = document.read(cx);
        let schemas = Pointer::root().child("components").child("schemas");
        let at = schemas.child(document.selected_schema()?);
        let snapshot = document.snapshot().clone();
        let counting = cx.background_spawn(async move { snapshot.document.usages_of(&at).len() });
        Some(cx.spawn(async move |status, cx| {
            let uses = counting.await;
            let _ = status.update(cx, |status, cx| {
                status.schema_uses = Some(uses);
                cx.notify();
            });
        }))
    }

    pub fn message(&self, cx: &Context<Self>) -> Message {
        let workspace = self.state.workspace.read(cx);
        if cx.has_active_drag() {
            return Message::new(Mascot::Idle, "Drop to place the panel. Press Esc to cancel.");
        }
        if self.is_asking {
            return Message::new(Mascot::Client, "Unsaved changes");
        }
        if workspace.is_opening() {
            return Message::new(Mascot::Sending, "Opening the spec");
        }
        let Some(document) = workspace.active_document() else {
            return Message::new(Mascot::Idle, "No spec open");
        };
        let document = document.read(cx);
        let exchange = document.active_session().map(|session| session.read(cx).exchange());
        message(
            document,
            exchange,
            workspace.view(),
            self.changed_endpoints,
            self.schema_uses,
        )
    }

    fn facts(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let document = self.state.active_document(cx)?;
        let document = document.read(cx);
        let muted = cx.colors().muted;
        let version = match document.outline().version_text.as_str() {
            "" => "No OpenAPI version".to_owned(),
            version => format!("OpenAPI {version}"),
        };
        let format = match document.spec().format() {
            Format::Yaml => "YAML",
            Format::Json => "JSON",
        };
        Some(
            line()
                .flex_none()
                .gap(px(16.))
                .child(health(document, cx))
                .child(note(version).color(muted))
                .child(note(format).color(muted)),
        )
    }
}

fn health(document: &OpenDocument, cx: &Context<StatusBar>) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let errors = document.problem_count(Severity::Error);
    let warnings = document.problem_count(Severity::Warning);
    let (glyph, text, color) = match (errors, warnings) {
        (0, 0) if document.is_checking_problems() => (None, "Checking the spec".to_owned(), colors.muted),
        (0, 0) => (Some(Icon::Check), "Valid spec".to_owned(), colors.ok),
        (0, count) => (Some(Icon::Warn), counted(count, "warning"), colors.client),
        (count, _) => (Some(Icon::Error), counted(count, "error"), colors.server),
    };
    line()
        .flex_none()
        .children(glyph.map(|glyph| icon(glyph).color(color)))
        .child(note(text).color(color))
}

impl Render for StatusBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Message { mascot: state, text } = self.message(cx);
        frame::status_bar(cx)
            .child(div().flex_none().child(mascot(state).scale(1)))
            .child(div().flex_1().min_w_0().child(note(text).truncate()))
            .children(self.facts(cx))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/shell/status.rs"]
mod tests;
