use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Task, Window,
    base::dock::{Panel, PanelEvent},
    div, px,
};
use kitten_ui::dock::{PanelFace, PanelMark};
use kitten_ui::prelude::*;
use kitten_ui::text_view::TextView;

use super::examples::{ExampleSet, Prepared, Source, prepare};
use super::model::clip;
use crate::state::{AppState, DocumentEvent, OpenDocument, WorkspaceEvent};

const DELAY: Duration = Duration::from_millis(200);

pub struct ExamplePanel {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    schema: Option<String>,
    choice: Option<Source>,
    prepared: Option<Prepared>,
    text: Option<Entity<TextView>>,
    work: Option<Task<()>>,
    focus: FocusHandle,
    document_events: Option<Subscription>,
    _workspace_events: Subscription,
}

impl ExamplePanel {
    pub fn new(state: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace_events = cx.subscribe(&state.workspace, |panel, _, event, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                panel.follow_document(cx);
            }
        });
        let mut panel = Self {
            state,
            document: None,
            schema: None,
            choice: None,
            prepared: None,
            text: None,
            work: None,
            focus: cx.focus_handle(),
            document_events: None,
            _workspace_events: workspace_events,
        };
        panel.follow_document(cx);
        panel
    }

    fn follow_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |panel, _, event, cx| match event {
                DocumentEvent::Changed(_) => panel.prepare(DELAY, cx),
                DocumentEvent::SchemaSelected => panel.start_over(cx),
                _ => {}
            })
        });
        self.start_over(cx);
    }

    fn start_over(&mut self, cx: &mut Context<Self>) {
        self.choice = None;
        self.prepared = None;
        self.text = None;
        self.prepare(Duration::ZERO, cx);
        cx.notify();
    }

    fn prepare(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let document = self.document.as_ref().map(|document| document.read(cx));
        self.schema = document.and_then(|document| document.selected_schema().map(str::to_owned));
        let (Some(document), Some(schema)) = (document, self.schema.clone()) else {
            self.work = None;
            return;
        };
        let (snapshot, choice) = (Arc::clone(document.snapshot()), self.choice.clone());
        let timer = cx.background_executor().timer(delay);
        self.work = Some(cx.spawn(async move |panel, cx| {
            if !delay.is_zero() {
                timer.await;
            }
            let work = cx.background_spawn(async move { prepare(&snapshot, &schema, choice.as_ref()) });
            let prepared = work.await;
            let _ = panel.update(cx, |panel, cx| panel.show(prepared, cx));
        }));
    }

    fn show(&mut self, set: Option<ExampleSet>, cx: &mut Context<Self>) {
        let Some(ExampleSet { prepared, text }) = set else {
            self.prepared = None;
            self.text = None;
            cx.notify();
            return;
        };
        match &self.text {
            Some(view) if view.read(cx).document().text() == text.text() => {}
            Some(view) => view.update(cx, |view, cx| view.set_document(text, cx)),
            None => self.text = Some(cx.new(|cx| TextView::new(text, cx))),
        }
        self.prepared = Some(prepared);
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let choices = self.prepared.as_ref().map(|prepared| &prepared.choices);
        if let Some(choice) = choices.and_then(|choices| choices.get(index)) {
            self.choice = Some(choice.clone());
            self.prepare(Duration::ZERO, cx);
        }
    }

    fn picker(&self, prepared: &Prepared, cx: &Context<Self>) -> AnyElement {
        let selected = prepared.choices.iter().position(|choice| *choice == prepared.source);
        let labels = prepared.choices.iter().map(Source::label);
        let select = Select::new("example-choice", "Example", selected)
            .options(labels)
            .on_select(cx.listener(|panel, index: &usize, _, cx| panel.choose(*index, cx)));
        let origin = match prepared.source {
            Source::Generated => Chip::new("Generated"),
            _ => Chip::in_spec(),
        };
        line()
            .flex_none()
            .h(px(50.))
            .px(px(10.))
            .line_below(cx)
            .child(select)
            .child(spacer())
            .child(origin)
            .into_any_element()
    }

    fn verdict(prepared: &Prepared, cx: &Context<Self>) -> AnyElement {
        let colors = cx.colors();
        let (glyph, color, text) = match &prepared.problem {
            None => (Icon::Check, colors.ok, "Example matches the schema".to_owned()),
            Some(problem) => (Icon::Warn, colors.client, problem.clone()),
        };
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(8.))
            .px(px(10.))
            .py(px(8.))
            .line_above(cx)
            .child(div().pt(px(2.)).child(icon(glyph).color(color)))
            .child(div().flex_1().min_w_0().child(note(text).wrap()))
            .into_any_element()
    }

    fn content(&self, cx: &Context<Self>) -> AnyElement {
        if let (Some(prepared), Some(text)) = (&self.prepared, &self.text) {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .child(self.picker(prepared, cx))
                .child(div().flex_1().min_h_0().child(text.clone()))
                .child(Self::verdict(prepared, cx))
                .into_any_element();
        }
        let message = match &self.schema {
            Some(name) if self.work.is_some() && self.is_known(name, cx) => "Making an example".to_owned(),
            Some(name) => format!("{} is no longer in the spec.", clip(name)),
            None => "Choose a schema to see an example of it.".to_owned(),
        };
        EmptyState::plain().message(message).into_any_element()
    }

    fn is_known(&self, name: &str, cx: &App) -> bool {
        let document = self.document.as_ref();
        document.is_some_and(|document| document.read(cx).outline().schema(name).is_some())
    }
}

impl EventEmitter<PanelEvent> for ExamplePanel {}

impl Focusable for ExamplePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ExamplePanel {
    fn panel_name(&self) -> &'static str {
        "example"
    }
}

impl PanelFace for ExamplePanel {
    fn title(&self, _: &App) -> SharedString {
        "Example".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Code))
    }
}

impl Render for ExamplePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .min_h_0()
            .text_color(cx.colors().text)
            .track_focus(&self.focus)
            .child(self.content(cx))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/example.rs"]
mod tests;
