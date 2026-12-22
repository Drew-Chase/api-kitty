use std::collections::HashMap;

use gpui_kit::{App, AppContext, Context, Entity, EntityId, EventEmitter, Global, Subscription};
use kitten_spec::{Document, Pointer};

use crate::state::{AppState, DocumentEvent, OpenDocument, WorkspaceEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryEvent {
    CursorMoved(EntityId),
    JumpRequested(EntityId),
}

struct Place {
    cursor: usize,
    jump: Option<usize>,
    _reveals: Subscription,
}

pub struct SourceMemory {
    places: HashMap<EntityId, Place>,
    _workspace: Subscription,
}

struct Shared(Entity<SourceMemory>);

impl Global for Shared {}

impl EventEmitter<MemoryEvent> for SourceMemory {}

impl SourceMemory {
    pub fn shared(state: &AppState, cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<Shared>() {
            return shared.0.clone();
        }
        let state = state.clone();
        let memory = cx.new(|cx| Self::new(&state, cx));
        cx.set_global(Shared(memory.clone()));
        memory
    }

    fn new(state: &AppState, cx: &mut Context<Self>) -> Self {
        let workspace = cx.subscribe(&state.workspace, |memory, _, event, cx| match event {
            WorkspaceEvent::DocumentOpened(document) => memory.watch(document, cx),
            WorkspaceEvent::DocumentClosed(id) => _ = memory.places.remove(id),
            _ => {}
        });
        let mut memory = Self {
            places: HashMap::new(),
            _workspace: workspace,
        };
        let open: Vec<_> = state.workspace.read(cx).documents().cloned().collect();
        open.iter().for_each(|document| memory.watch(document, cx));
        memory
    }

    fn watch(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) {
        let id = document.entity_id();
        if self.places.contains_key(&id) {
            return;
        }
        let reveals = cx.subscribe(document, |memory, document, event, cx| {
            if let DocumentEvent::Reveal(pointer) = event {
                let line = line_of(document.read(cx).spec(), pointer);
                memory.jump(document.entity_id(), line, cx);
            }
        });
        let place = Place {
            cursor: 1,
            jump: None,
            _reveals: reveals,
        };
        self.places.insert(id, place);
    }

    pub fn cursor(&self, document: EntityId) -> usize {
        self.places.get(&document).map_or(1, |place| place.cursor)
    }

    pub fn set_cursor(&mut self, document: EntityId, line: usize, cx: &mut Context<Self>) {
        if let Some(place) = self.places.get_mut(&document)
            && place.cursor != line
        {
            place.cursor = line;
            cx.emit(MemoryEvent::CursorMoved(document));
        }
    }

    pub fn jump(&mut self, document: EntityId, line: usize, cx: &mut Context<Self>) {
        if let Some(place) = self.places.get_mut(&document) {
            place.jump = Some(line);
            cx.emit(MemoryEvent::JumpRequested(document));
            self.set_cursor(document, line, cx);
        }
    }

    pub fn take_jump(&mut self, document: EntityId) -> Option<usize> {
        self.places.get_mut(&document)?.jump.take()
    }
}

pub fn remember_places(state: &AppState, cx: &mut App) {
    SourceMemory::shared(state, cx);
}

pub fn show_line(state: &AppState, document: &Entity<OpenDocument>, line: usize, cx: &mut App) {
    let memory = SourceMemory::shared(state, cx);
    let id = document.entity_id();
    memory.update(cx, |memory, cx| {
        memory.watch(document, cx);
        memory.jump(id, line, cx);
    });
}

fn line_of(spec: &Document, pointer: &Pointer) -> usize {
    let mut ancestors = std::iter::successors(Some(pointer.clone()), Pointer::parent);
    ancestors.find_map(|at| spec.line_of(&at)).unwrap_or(1)
}

#[cfg(test)]
#[path = "../../../tests/screens/source_view/memory.rs"]
mod tests;
