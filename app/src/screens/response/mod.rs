mod answer;
mod answered;
mod checks;
mod pending;
mod save_example;
mod wording;

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Task, Window,
    base::dock::{Panel, PanelEvent},
    div,
};
use kitten_ui::{
    code_editor::CodeLanguage,
    dock::{PanelFace, PanelMark},
    icon::Icon,
    text_view::{TextDocument, TextView},
};

use crate::state::{
    AppState, DocumentEvent, Exchange, OpenDocument, OperationKey, RequestSession, SessionEvent, WorkspaceEvent,
};
use answer::AnswerSummary;
use save_example::SaveExample;

const ELAPSED_TICK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Part {
    #[default]
    Body,
    Headers,
    Checks,
}

impl Part {
    const ALL: [Self; 3] = [Self::Body, Self::Headers, Self::Checks];
}

pub struct ResponsePanel {
    state: AppState,
    focus: FocusHandle,
    document: Option<Entity<OpenDocument>>,
    session: Option<Entity<RequestSession>>,
    answer: Option<AnswerSummary>,
    body: Entity<TextView>,
    headers: Entity<TextView>,
    part: Part,
    save_example: Option<SaveExample>,
    ticker: Option<Task<()>>,
    document_events: Option<Subscription>,
    session_events: Option<Subscription>,
    _workspace_events: Subscription,
}

impl ResponsePanel {
    pub fn new(state: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace_events = cx.subscribe(&state.workspace, |panel, _, event, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                panel.follow_document(cx);
            }
        });
        let mut panel = Self {
            state,
            focus: cx.focus_handle(),
            document: None,
            session: None,
            answer: None,
            body: empty_text_view(cx),
            headers: empty_text_view(cx),
            part: Part::default(),
            save_example: None,
            ticker: None,
            document_events: None,
            session_events: None,
            _workspace_events: workspace_events,
        };
        panel.follow_document(cx);
        panel
    }

    fn follow_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |panel, _, event, cx| match event {
                DocumentEvent::ActiveOperationChanged | DocumentEvent::Changed(_) => panel.follow_session(cx),
                _ => {}
            })
        });
        self.follow_session(cx);
    }

    fn follow_session(&mut self, cx: &mut Context<Self>) {
        let session = self
            .document
            .as_ref()
            .and_then(|document| document.read(cx).active_session().cloned());
        if self.session != session {
            self.session = session;
            self.save_example = None;
            self.part = Part::default();
            self.session_events = self.session.as_ref().map(|session| {
                cx.subscribe(session, |panel, _, event, cx| {
                    if *event == SessionEvent::ExchangeChanged {
                        panel.show_exchange(cx);
                    }
                })
            });
            self.show_exchange(cx);
        }
        cx.notify();
    }

    fn show_exchange(&mut self, cx: &mut Context<Self>) {
        self.show_answer(cx);
        self.ticker = self.is_sending(cx).then(|| Self::tick(cx));
        cx.notify();
    }

    fn tick(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |panel, cx| {
            loop {
                cx.background_executor().timer(ELAPSED_TICK).await;
                if panel.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
    }

    fn show_answer(&mut self, cx: &mut Context<Self>) {
        let answer = self
            .session
            .as_ref()
            .and_then(|session| session.read(cx).answer().cloned());
        let Some(answer) = answer else {
            self.answer = None;
            return;
        };
        if self
            .answer
            .as_ref()
            .is_some_and(|shown| Arc::ptr_eq(shown.answer(), &answer))
        {
            return;
        }
        let summary = AnswerSummary::new(answer, self.described_as(cx));
        self.save_example = None;
        if let Some(document) = summary.body_text() {
            self.body.update(cx, |view, cx| view.set_document(document, cx));
        }
        let headers = summary.headers_text();
        self.headers.update(cx, |view, cx| {
            view.set_document(TextDocument::new(headers, CodeLanguage::Plain), cx)
        });
        self.answer = Some(summary);
    }

    fn described_as(&self, cx: &App) -> Option<String> {
        let session = self.session.as_ref()?.read(cx);
        let status = session.answer()?.response.status;
        let document = self.document.as_ref()?.read(cx);
        let operation = document.outline().operation(session.key())?;
        answer::description_of(operation, status)
    }

    fn key(&self, cx: &App) -> Option<OperationKey> {
        self.session.as_ref().map(|session| session.read(cx).key().clone())
    }

    fn is_sending(&self, cx: &App) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.read(cx).is_sending())
    }

    fn is_gone(&self, cx: &App) -> bool {
        let key = self.key(cx);
        let document = self.document.as_ref().map(|document| document.read(cx));
        match (document, key) {
            (Some(document), Some(key)) => document.outline().operation(&key).is_none(),
            _ => false,
        }
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        if let (Some(document), Some(key)) = (self.document.clone(), self.key(cx)) {
            document.update(cx, |document, cx| document.send(&key, cx));
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        if let (Some(document), Some(key)) = (self.document.clone(), self.key(cx)) {
            document.update(cx, |document, cx| document.cancel(&key, cx));
        }
    }
}

fn empty_text_view(cx: &mut Context<ResponsePanel>) -> Entity<TextView> {
    cx.new(|cx| TextView::new(TextDocument::new("", CodeLanguage::Plain), cx))
}

impl EventEmitter<PanelEvent> for ResponsePanel {}

impl Focusable for ResponsePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ResponsePanel {
    fn panel_name(&self) -> &'static str {
        "response"
    }
}

impl PanelFace for ResponsePanel {
    fn title(&self, _: &App) -> SharedString {
        "Response".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Inbox))
    }
}

impl Render for ResponsePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let exchange = self.session.as_ref().map(|session| session.read(cx).exchange().clone());
        let content = match exchange {
            None => self.render_no_operation().into_any_element(),
            Some(Exchange::Idle) => self.render_ready(cx).into_any_element(),
            Some(Exchange::Sending { started_at }) => self.render_sending(started_at, cx).into_any_element(),
            Some(Exchange::Failed(failure)) => self.render_failure(&failure, cx).into_any_element(),
            Some(Exchange::Answered(_)) => self.render_answer(cx).into_any_element(),
        };
        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(content)
            .children(self.render_save_example(cx))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/response/mod.rs"]
mod tests;
