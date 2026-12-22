mod actions;
mod entries;
mod format;
mod rows;
mod view;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy, SharedString, Subscription, Task,
    UniformListScrollHandle, Window,
    base::dock::{Panel, PanelEvent},
    component::input::{InputEvent, InputState},
};
use kitten_storage::Uuid;
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    icon::Icon,
    table::Column,
    text_field::text_state,
};

use crate::request::ActiveServer;
use crate::state::{AppState, DocumentEvent, OpenDocument, WorkspaceEvent};

const CLOCK_TICK: Duration = Duration::from_secs(20);

pub struct HistoryPanel {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    filter: Entity<InputState>,
    is_filtering: bool,
    shown: Vec<usize>,
    servers: Vec<ActiveServer>,
    cursor: Option<Uuid>,
    confirming_clear: bool,
    columns: Rc<[Column]>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    document_events: Option<Subscription>,
    _subscriptions: [Subscription; 2],
    _clock: Task<()>,
}

impl HistoryPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = text_state("", "Filter history", window, cx);
        let typed = cx.subscribe_in(&filter, window, |panel, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                panel.refresh(cx);
                panel.scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
        });
        let workspace = cx.subscribe(&state.workspace, |panel, _, event, cx| {
            if let WorkspaceEvent::ActiveDocumentChanged = event {
                panel.follow_active_document(cx);
            }
        });
        let columns = [
            Column::share("Status", 150.),
            Column::share("Request", 446.),
            Column::share("Server", 157.),
            Column::share("Time", 141.),
            Column::share("Sent", 196.),
        ];
        let mut panel = Self {
            state,
            document: None,
            filter,
            is_filtering: false,
            shown: Vec::new(),
            servers: Vec::new(),
            cursor: None,
            confirming_clear: false,
            columns: columns.into(),
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            document_events: None,
            _subscriptions: [typed, workspace],
            _clock: keep_time(cx),
        };
        panel.follow_active_document(cx);
        panel
    }

    fn follow_active_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.cursor = None;
        self.confirming_clear = false;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |panel, _, event, cx| {
                if matches!(
                    event,
                    DocumentEvent::HistoryChanged | DocumentEvent::ServerChanged | DocumentEvent::Changed(_)
                ) {
                    panel.refresh(cx);
                }
            })
        });
        self.refresh(cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.servers.clear();
        self.shown.clear();
        if let Some(document) = &self.document {
            let document = document.read(cx);
            self.servers = document.servers();
            self.servers
                .extend(document.active_server().filter(|server| server.is_custom));
            let filter = self.filter.read(cx).value();
            self.shown = entries::matching(document.history(), &self.servers, &filter);
        }
        cx.notify();
    }

    fn entry_count(&self, cx: &App) -> usize {
        self.document
            .as_ref()
            .map_or(0, |document| document.read(cx).history().len())
    }

    fn id_at(&self, position: usize, cx: &App) -> Option<Uuid> {
        let history = self.document.as_ref()?.read(cx).history();
        history.get(*self.shown.get(position)?).map(|entry| entry.id)
    }

    fn cursor_position(&self, cx: &App) -> Option<usize> {
        let cursor = self.cursor?;
        (0..self.shown.len()).find(|position| self.id_at(*position, cx) == Some(cursor))
    }

    fn move_cursor(&mut self, position: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.id_at(position, cx) {
            self.cursor = Some(id);
            self.scroll.scroll_to_item(position, ScrollStrategy::Nearest);
            cx.notify();
        }
    }
}

fn keep_time(cx: &mut Context<HistoryPanel>) -> Task<()> {
    cx.spawn(async move |panel, cx| {
        loop {
            cx.background_executor().timer(CLOCK_TICK).await;
            if panel.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        }
    })
}

impl EventEmitter<PanelEvent> for HistoryPanel {}

impl Focusable for HistoryPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for HistoryPanel {
    fn panel_name(&self) -> &'static str {
        "history"
    }
}

impl PanelFace for HistoryPanel {
    fn title(&self, _: &App) -> SharedString {
        "History".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::History))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/history/mod.rs"]
mod tests;
