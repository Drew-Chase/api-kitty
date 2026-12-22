use std::collections::HashMap;

use gpui_kit::{
    App, AppContext, Context, Entity, EntityId, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window,
    base::dock::{Panel, PanelEvent},
    div,
};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
};

use super::buffer::Buffer;
use super::memory::SourceMemory;
use crate::state::{AppState, WorkspaceEvent};

pub struct SourcePanel {
    state: AppState,
    memory: Entity<SourceMemory>,
    focus: FocusHandle,
    buffers: HashMap<EntityId, Entity<Buffer>>,
    active: Option<EntityId>,
    _workspace: Subscription,
}

impl SourcePanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let memory = SourceMemory::shared(&state, cx);
        let workspace = cx.subscribe_in(&state.workspace, window, |panel, _, event, window, cx| match event {
            WorkspaceEvent::ActiveDocumentChanged => panel.follow_active_document(window, cx),
            WorkspaceEvent::DocumentClosed(id) => _ = panel.buffers.remove(id),
            _ => {}
        });
        let mut panel = Self {
            state,
            memory,
            focus: cx.focus_handle(),
            buffers: HashMap::new(),
            active: None,
            _workspace: workspace,
        };
        panel.follow_active_document(window, cx);
        panel
    }

    fn follow_active_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let document = self.state.active_document(cx);
        self.active = document.as_ref().map(Entity::entity_id);
        if let Some(document) = document {
            let memory = self.memory.clone();
            self.buffers
                .entry(document.entity_id())
                .or_insert_with(|| cx.new(|cx| Buffer::new(document, memory, window, cx)));
        }
        cx.notify();
    }

    fn active_buffer(&self) -> Option<&Entity<Buffer>> {
        self.buffers.get(&self.active?)
    }
}

impl EventEmitter<PanelEvent> for SourcePanel {}

impl Focusable for SourcePanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.active_buffer() {
            Some(buffer) => buffer.read(cx).editor().focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

impl Panel for SourcePanel {
    fn panel_name(&self) -> &'static str {
        "source"
    }
}

impl PanelFace for SourcePanel {
    fn title(&self, cx: &App) -> SharedString {
        match self.state.active_document(cx) {
            Some(document) => document.read(cx).file_name().into(),
            None => "Source".into(),
        }
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Code))
    }

    fn is_dirty(&self, cx: &App) -> bool {
        let document = self.state.active_document(cx);
        document.is_some_and(|document| document.read(cx).is_dirty())
    }
}

impl Render for SourcePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let panel = div().size_full().min_h_0();
        match self.active_buffer() {
            Some(buffer) => panel.child(buffer.clone()),
            None => panel
                .track_focus(&self.focus)
                .child(EmptyState::new(Mascot::Idle, "No spec open").message("Open a spec to see its source.")),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/source_view/source_panel.rs"]
mod tests;
