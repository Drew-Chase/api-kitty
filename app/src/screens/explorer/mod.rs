mod actions;
mod edits;
mod keys;
mod menu;
mod rows;
mod tree;
mod view;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    App, Context, Entity, EntityId, EventEmitter, FocusHandle, Focusable, Pixels, ScrollStrategy, SharedString, Size,
    Subscription, Window,
    base::{
        VirtualListScrollHandle,
        dock::{Panel, PanelEvent},
    },
    component::input::{InputEvent, InputState},
    px, size,
};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    icon::Icon,
    text_field::text_state,
};

use crate::state::{AppState, ChangedPlace, DocumentEvent, OpenDocument, OperationKey, Snapshot, WorkspaceEvent};
use tree::{Folds, Item, Spot};

const HEADER_HEIGHT: f32 = 30.;
const HEADER_GAP: f32 = 4.;
const ROW_HEIGHT: f32 = 26.;
const MOST_OPERATIONS_COMPARED: usize = 2000;

pub struct ExplorerPanel {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    snapshot: Option<Arc<Snapshot>>,
    filter: Entity<InputState>,
    items: Vec<Item>,
    sizes: Rc<Vec<Size<Pixels>>>,
    folds: HashMap<EntityId, Folds>,
    cursor: Option<Spot>,
    unsaved: HashSet<OperationKey>,
    deleting: Option<OperationKey>,
    focus: FocusHandle,
    scroll: VirtualListScrollHandle,
    document_events: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl ExplorerPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = text_state("", "Filter endpoints", window, cx);
        let typed = cx.subscribe_in(&filter, window, Self::on_filter_event);
        let workspace = cx.subscribe(&state.workspace, |panel, _, event, cx| match event {
            WorkspaceEvent::ActiveDocumentChanged => panel.follow_active_document(cx),
            WorkspaceEvent::OpeningChanged => cx.notify(),
            WorkspaceEvent::DocumentClosed(document) => {
                panel.folds.remove(document);
            }
            _ => {}
        });
        let mut panel = Self {
            state,
            document: None,
            snapshot: None,
            filter,
            items: Vec::new(),
            sizes: Rc::default(),
            folds: HashMap::new(),
            cursor: None,
            unsaved: HashSet::new(),
            deleting: None,
            focus: cx.focus_handle(),
            scroll: VirtualListScrollHandle::new(),
            document_events: None,
            _subscriptions: [typed, workspace],
        };
        panel.follow_active_document(cx);
        panel
    }

    fn follow_active_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.cursor = None;
        self.deleting = None;
        self.scroll.set_offset(Default::default());
        self.document_events = self
            .document
            .as_ref()
            .map(|document| cx.subscribe(document, Self::on_document_event));
        self.find_unsaved(cx);
        self.rebuild(cx);
        self.follow_active_operation(cx);
    }

    fn on_document_event(&mut self, _: Entity<OpenDocument>, event: &DocumentEvent, cx: &mut Context<Self>) {
        match event {
            DocumentEvent::Changed(_) => self.rebuild(cx),
            DocumentEvent::StatusChanged | DocumentEvent::Saved => {
                self.find_unsaved(cx);
                cx.notify();
            }
            DocumentEvent::ActiveOperationChanged => self.follow_active_operation(cx),
            DocumentEvent::SchemaSelected => cx.notify(),
            _ => {}
        }
    }

    fn on_filter_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.rebuild(cx);
                self.scroll.set_offset(Default::default());
            }
            InputEvent::PressEnter { .. } => self.open_first_match(window, cx),
            _ => {}
        }
    }

    fn filter_text(&self, cx: &App) -> SharedString {
        self.filter.read(cx).value()
    }

    fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.update(cx, |filter, cx| filter.set_value("", window, cx));
        self.rebuild(cx);
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let previous = self.cursor_position();
        self.snapshot = self
            .document
            .as_ref()
            .map(|document| Arc::clone(document.read(cx).snapshot()));
        let filter = self.filter_text(cx);
        self.items = match (&self.document, &self.snapshot) {
            (Some(document), Some(snapshot)) => {
                let folds = self.folds.entry(document.entity_id()).or_default();
                tree::items(&snapshot.outline, folds, &filter)
            }
            _ => Vec::new(),
        };
        let height_of = |item: &Item| match item {
            Item::Header { follows_rows: true, .. } => HEADER_HEIGHT + HEADER_GAP,
            Item::Header { .. } => HEADER_HEIGHT,
            _ => ROW_HEIGHT,
        };
        let sizes = self.items.iter().map(|item| size(px(0.), px(height_of(item))));
        self.sizes = Rc::new(sizes.collect());
        self.keep_cursor_near(previous);
        cx.notify();
    }

    fn find_unsaved(&mut self, cx: &App) {
        self.unsaved.clear();
        let Some(document) = &self.document else { return };
        let document = document.read(cx);
        if document.outline().operations.len() > MOST_OPERATIONS_COMPARED {
            return;
        }
        let changes = document.unsaved_changes().into_iter();
        self.unsaved.extend(changes.filter_map(|change| match change.place {
            ChangedPlace::Operation(key) => Some(key),
            _ => None,
        }));
    }

    fn active_operation(&self, cx: &App) -> Option<OperationKey> {
        self.document.as_ref()?.read(cx).active_operation().cloned()
    }

    fn cursor_position(&self) -> Option<usize> {
        let snapshot = self.snapshot.as_ref()?;
        tree::position_of(&snapshot.outline, &self.items, self.cursor.as_ref()?)
    }

    fn keep_cursor_near(&mut self, previous: Option<usize>) {
        let Some(previous) = previous.filter(|_| self.cursor_position().is_none()) else {
            return;
        };
        let Some(snapshot) = &self.snapshot else { return };
        let nearest = previous.min(self.items.len().saturating_sub(1));
        self.cursor = tree::spot_at(&snapshot.outline, &self.items, nearest);
    }

    fn follow_active_operation(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(key) = self.active_operation(cx) else { return };
        if matches!(&self.cursor, Some(Spot::Operation(_, current)) if *current == key) {
            return;
        }
        let Some(snapshot) = &self.snapshot else { return };
        let Some(position) = tree::position_of_operation(&snapshot.outline, &self.items, &key) else {
            return;
        };
        self.cursor = tree::spot_at(&snapshot.outline, &self.items, position);
        self.scroll.scroll_to_item(position, ScrollStrategy::Nearest);
    }

    fn move_cursor(&mut self, position: usize, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else { return };
        if let Some(spot) = tree::spot_at(&snapshot.outline, &self.items, position) {
            self.cursor = Some(spot);
            self.scroll.scroll_to_item(position, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn toggle(&mut self, position: usize, cx: &mut Context<Self>) {
        let Some(Item::Header { section, .. }) = self.items.get(position) else {
            return;
        };
        let Some(document) = &self.document else { return };
        let section = section.clone();
        self.folds.entry(document.entity_id()).or_default().toggle(&section);
        self.cursor = Some(Spot::Header(section));
        self.rebuild(cx);
    }
}

impl EventEmitter<PanelEvent> for ExplorerPanel {}

impl Focusable for ExplorerPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ExplorerPanel {
    fn panel_name(&self) -> &'static str {
        "explorer"
    }
}

impl PanelFace for ExplorerPanel {
    fn title(&self, _: &App) -> SharedString {
        "Endpoints".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Folder))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/explorer/mod.rs"]
mod tests;
