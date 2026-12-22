mod view;

use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, ScrollStrategy, SharedString,
    Subscription, UniformListScrollHandle, Window,
    base::dock::{Panel, PanelEvent},
    component::input::{InputEvent, InputState},
};
use kitten_ui::dock::{PanelFace, PanelMark};
use kitten_ui::prelude::*;
use kitten_ui::text_field::text_state;

use super::dialogs::{NameDialog, NameEvent, Purpose, matching_schemas};
use super::edit::{Deletion, delete_schema};
use super::run::{notify_error, run};
use super::usages::SchemaUsages;
use crate::state::{AppState, DocumentEvent, OpenDocument, Snapshot, WorkspaceEvent};

pub struct SchemaListPanel {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    snapshot: Option<Arc<Snapshot>>,
    usages: Entity<SchemaUsages>,
    filter: Entity<InputState>,
    shown: Vec<usize>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    dialog: Option<ListDialog>,
    document_events: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

enum ListDialog {
    Name {
        view: Entity<NameDialog>,
        _events: Subscription,
    },
    Delete {
        name: String,
        uses: usize,
    },
}

impl SchemaListPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let usages = SchemaUsages::shared(&state, cx);
        let filter = text_state("", "Filter schemas", window, cx);
        let subscriptions = vec![
            cx.subscribe(&state.workspace, |panel, _, event, cx| {
                if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                    panel.follow_document(cx);
                }
            }),
            cx.subscribe(&filter, |panel, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    panel.refresh(cx);
                    panel.scroll.scroll_to_item(0, ScrollStrategy::Top);
                }
            }),
            cx.observe(&usages, |_, _, cx| cx.notify()),
        ];
        let mut panel = Self {
            state,
            document: None,
            snapshot: None,
            usages,
            filter,
            shown: Vec::new(),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            dialog: None,
            document_events: None,
            _subscriptions: subscriptions,
        };
        panel.follow_document(cx);
        panel
    }

    fn follow_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.dialog = None;
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |panel, _, event, cx| match event {
                DocumentEvent::Changed(_) => panel.refresh(cx),
                DocumentEvent::SchemaSelected => {
                    panel.scroll_to_selected(cx);
                    cx.notify();
                }
                _ => {}
            })
        });
        self.refresh(cx);
        self.scroll_to_selected(cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.snapshot = self
            .document
            .as_ref()
            .map(|document| Arc::clone(document.read(cx).snapshot()));
        let filter = self.filter.read(cx).value();
        let shown = self
            .snapshot
            .as_ref()
            .map(|snapshot| matching_schemas(snapshot, &filter));
        self.shown = shown.unwrap_or_default();
        cx.notify();
    }

    fn selected<'a>(&self, cx: &'a App) -> Option<&'a str> {
        self.document.as_ref()?.read(cx).selected_schema()
    }

    fn name_at(&self, row: usize) -> Option<&str> {
        let schemas = &self.snapshot.as_ref()?.outline.schemas;
        Some(&schemas.get(*self.shown.get(row)?)?.name)
    }

    fn selected_row(&self, cx: &App) -> Option<usize> {
        let selected = self.selected(cx)?;
        (0..self.shown.len()).find(|row| self.name_at(*row) == Some(selected))
    }

    fn scroll_to_selected(&self, cx: &App) {
        if let Some(row) = self.selected_row(cx) {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    fn select(&self, name: Option<String>, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| document.select_schema(name, cx));
        }
    }

    fn select_row(&self, row: usize, cx: &mut Context<Self>) {
        if let Some(name) = self.name_at(row).map(str::to_owned) {
            self.select(Some(name), cx);
        }
    }

    fn can_edit(&self) -> bool {
        let snapshot = self.snapshot.as_ref();
        snapshot.is_some_and(|snapshot| snapshot.document.syntax_error().is_none())
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.shown.len().checked_sub(1) else {
            return;
        };
        let current = self.selected_row(cx);
        let target = match event.keystroke.key.as_str() {
            "up" => current.map_or(last, |row| row.saturating_sub(1)),
            "down" => current.map_or(0, |row| (row + 1).min(last)),
            "home" => 0,
            "end" => last,
            "f2" => return self.rename_selected(window, cx),
            "delete" | "backspace" => return self.delete_selected(cx),
            _ => return,
        };
        cx.stop_propagation();
        self.select_row(target, cx);
    }

    fn open_name_dialog(&mut self, purpose: Purpose, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone().filter(|_| self.can_edit()) else {
            return;
        };
        self.focus.focus(window, cx);
        let dialog = cx.new(|cx| NameDialog::new(document, purpose, window, cx));
        let events = cx.subscribe(&dialog, |panel, _, event, cx| {
            panel.dialog = None;
            match event {
                NameEvent::SchemaAdded(name) => {
                    let name = name.clone();
                    panel.select(Some(name), cx);
                }
                NameEvent::SchemaRenamed { from, to } if panel.selected(cx) == Some(from) => {
                    panel.select(Some(to.clone()), cx);
                }
                _ => {}
            }
            cx.notify();
        });
        self.dialog = Some(ListDialog::Name {
            view: dialog,
            _events: events,
        });
        cx.notify();
    }

    fn rename_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.selected(cx).map(str::to_owned) {
            self.open_name_dialog(Purpose::RenameSchema(name), window, cx);
        }
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.selected(cx).map(str::to_owned) {
            self.delete(name, false, cx);
        }
    }

    fn delete(&mut self, name: String, even_if_used: bool, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
        let Some(document) = self.document.clone().filter(|_| self.can_edit()) else {
            return;
        };
        let deleted = name.clone();
        let outcome = run(&document, move |spec| delete_schema(spec, &deleted, even_if_used), cx);
        cx.spawn(async move |panel, cx| {
            let outcome = outcome.await;
            let _ = panel.update(cx, |panel, cx| match outcome {
                Ok(Deletion::Deleted) => {
                    let is_selected = document.read(cx).selected_schema() == Some(name.as_str());
                    if is_selected {
                        document.update(cx, |document, cx| document.select_schema(None, cx));
                    }
                }
                Ok(Deletion::StillUsed(uses)) if panel.document.as_ref() == Some(&document) => {
                    panel.dialog = Some(ListDialog::Delete { name, uses });
                    cx.notify();
                }
                Ok(Deletion::StillUsed(_)) => {}
                Err(message) => notify_error(message, cx),
            });
        })
        .detach();
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }
}

impl EventEmitter<PanelEvent> for SchemaListPanel {}

impl Focusable for SchemaListPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SchemaListPanel {
    fn panel_name(&self) -> &'static str {
        "schemas"
    }
}

impl PanelFace for SchemaListPanel {
    fn title(&self, _: &App) -> SharedString {
        "Schemas".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Folder))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/list.rs"]
mod tests;
