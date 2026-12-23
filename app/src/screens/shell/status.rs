mod message;

use std::time::Duration;

use gpui_kit::{
    Context, Entity, Hsla, IntoElement, ParentElement, Render, Styled, Subscription, Task, Window, div, px,
};
use kitten_spec::{Format, Severity};
use kitten_ui::{frame, prelude::*};

use crate::commands::{InstallUpdate, ShowReleases};
use crate::screens::releases::installing;
use crate::screens::schema_editor::SchemaUsages;
use crate::state::{AppState, ChangedPlace, DocumentEvent, OpenDocument, UpdateStep, View, WorkspaceEvent};
use message::{Message, counted, message};

const COUNT_DELAY: Duration = Duration::from_millis(400);
const MOST_TO_COMPARE: usize = 400;

pub struct StatusBar {
    state: AppState,
    is_asking: bool,
    changed_endpoints: Option<usize>,
    usages: Option<(Entity<SchemaUsages>, Subscription)>,
    counting_changes: Option<Task<()>>,
    document_events: Option<Subscription>,
    session_changes: Option<Subscription>,
    _workspace: Subscription,
    _updates: Subscription,
}

impl StatusBar {
    pub fn new(state: AppState, cx: &mut Context<Self>) -> Self {
        let workspace = cx.subscribe(&state.workspace, |status, _, event, cx| match event {
            WorkspaceEvent::ActiveDocumentChanged => status.follow_document(cx),
            WorkspaceEvent::ViewChanged => status.follow_view(cx),
            WorkspaceEvent::OpeningChanged => cx.notify(),
            _ => {}
        });
        let updates = cx.observe(&state.updates, |_, _, cx| cx.notify());
        let mut status = Self {
            state,
            is_asking: false,
            changed_endpoints: None,
            usages: None,
            counting_changes: None,
            document_events: None,
            session_changes: None,
            _workspace: workspace,
            _updates: updates,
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
        self.follow_view(cx);
    }

    fn on_document_event(&mut self, _: Entity<OpenDocument>, event: &DocumentEvent, cx: &mut Context<Self>) {
        match event {
            DocumentEvent::Changed(_) | DocumentEvent::Saved => self.count_changes_soon(cx),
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

    fn follow_view(&mut self, cx: &mut Context<Self>) {
        let is_about_schemas = self.state.workspace.read(cx).view() == View::Schemas;
        if is_about_schemas && self.usages.is_none() {
            let usages = SchemaUsages::shared(&self.state, cx);
            let changes = cx.observe(&usages, |_, _, cx| cx.notify());
            self.usages = Some((usages, changes));
        }
        cx.notify();
    }

    fn schema_uses(&self, document: &OpenDocument, cx: &Context<Self>) -> Option<usize> {
        let (usages, _) = self.usages.as_ref()?;
        usages.read(cx).count(document.selected_schema()?)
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
            self.schema_uses(document, cx),
        )
    }

    fn update_button(&self, cx: &Context<Self>) -> Option<StatusButton> {
        let updates = self.state.updates.read(cx);
        let button = |label: String| {
            StatusButton::new("update", label)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(InstallUpdate), cx))
        };
        match updates.step() {
            UpdateStep::UpToDate => None,
            UpdateStep::Installing(share) => Some(StatusButton::new("update", installing(share))),
            UpdateStep::ReadyToRestart => Some(button("Restart to Update".to_owned()).primary()),
            UpdateStep::Available => {
                let version = &updates.available()?.version;
                let hint = if updates.can_install() {
                    format!("Install {version} and restart")
                } else {
                    format!("Open the download page for {version}")
                };
                Some(button("Update Available".to_owned()).primary().tooltip(hint))
            }
        }
    }

    fn version(&self, cx: &Context<Self>) -> StatusButton {
        let version = self.state.updates.read(cx).current();
        StatusButton::new("version", format!("v{version}"))
            .tooltip("Show all releases")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowReleases), cx))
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
    let found = line().flex_none().gap(px(16.));
    if errors + warnings > 0 {
        let errors = (errors > 0).then(|| fact(Icon::Error, counted(errors, "error"), colors.server));
        let warnings = (warnings > 0).then(|| fact(Icon::Warn, counted(warnings, "warning"), colors.client));
        return found.children(errors).children(warnings);
    }
    if document.is_checking_problems() {
        return found.child(note("Checking the spec").color(colors.muted));
    }
    found.child(fact(Icon::Check, "Valid spec".to_owned(), colors.ok))
}

fn fact(glyph: Icon, text: String, color: Hsla) -> impl IntoElement {
    line()
        .flex_none()
        .child(icon(glyph).color(color))
        .child(note(text).color(color))
}

impl Render for StatusBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Message { mascot: state, text } = self.message(cx);
        frame::status_bar(cx)
            .child(div().flex_none().child(mascot(state).scale(1)))
            .child(div().flex_1().min_w_0().child(note(text).truncate()))
            .children(self.facts(cx))
            .child(
                line()
                    .flex_none()
                    .h_full()
                    .gap(px(4.))
                    .children(self.update_button(cx))
                    .child(self.version(cx)),
            )
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/shell/status.rs"]
mod tests;
