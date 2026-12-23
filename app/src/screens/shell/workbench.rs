mod arrangement;
mod kind;
mod layouts;
mod no_request;
mod panels;
mod requests;
mod stage;
mod tab_menus;

use std::collections::HashMap;

use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window,
    base::dock::PanelId, div,
};
use kitten_ui::dock::{WindowEdge, dock_to_edge};

use crate::state::{AppState, ChangeOrigin, DocumentEvent, OpenDocument, View, Workspace, WorkspaceEvent};
use arrangement::Slot;
use layouts::{RestoredLayout, default_layout, kinds, read_layout, with_panel};
use panels::PanelHandle;
use requests::RequestTab;
use stage::Stage;

pub use kind::PanelKind;
pub use no_request::NoRequestPanel;

pub struct Workbench {
    state: AppState,
    view: View,
    document: Option<Entity<OpenDocument>>,
    document_events: Option<Subscription>,
    panels: HashMap<PanelKind, PanelHandle>,
    requests: Vec<RequestTab>,
    layouts: Option<HashMap<View, RestoredLayout>>,
    stages: HashMap<View, Stage>,
    focused: Option<PanelId>,
    last_request: Option<PanelId>,
    shortcuts: HashMap<PanelKind, SharedString>,
    has_explained_hiding: bool,
    _subscriptions: [Subscription; 2],
}

impl Workbench {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe_in(&state.workspace, window, Self::on_workspace_event),
            cx.on_app_quit(Self::save_before_quitting),
        ];
        let mut workbench = Self {
            view: state.workspace.read(cx).view(),
            state,
            document: None,
            document_events: None,
            panels: HashMap::new(),
            requests: Vec::new(),
            layouts: None,
            stages: HashMap::new(),
            focused: None,
            last_request: None,
            shortcuts: tab_menus::shortcuts(),
            has_explained_hiding: false,
            _subscriptions: subscriptions,
        };
        workbench.panel(PanelKind::Source, window, cx);
        workbench.panel(PanelKind::Form, window, cx);
        workbench.load_layouts(window, cx);
        workbench.follow_document(window, cx);
        workbench
    }

    fn load_layouts(&self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.state.workspace.clone();
        let loading = workspace.update(cx, |workspace, cx| {
            View::ALL.map(|view| (view, workspace.load_layout(view, cx)))
        });
        cx.spawn_in(window, async move |workbench, cx| {
            let mut layouts = HashMap::new();
            for (view, layout) in loading {
                if let Some(layout) = layout.await.and_then(|saved| read_layout(view, saved)) {
                    layouts.insert(view, layout);
                }
            }
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                workbench.layouts = Some(layouts);
                workbench.show_stage(window, cx);
            });
        })
        .detach();
    }

    fn show_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.document.is_some() {
            self.build_stage(self.view, window, cx);
        }
        self.sync_requests(window, cx);
        cx.notify();
    }

    fn on_workspace_event(
        &mut self,
        _: &Entity<Workspace>,
        event: &WorkspaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WorkspaceEvent::ActiveDocumentChanged => self.follow_document(window, cx),
            WorkspaceEvent::ViewChanged => {
                self.view = self.state.workspace.read(cx).view();
                self.show_stage(window, cx);
            }
            WorkspaceEvent::DocumentClosed(document) => self.forget_document(*document),
            _ => {}
        }
    }

    fn follow_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        let document = self.document.as_ref();
        self.document_events = document.map(|document| cx.subscribe_in(document, window, Self::on_document_event));
        self.show_stage(window, cx);
        self.redraw_tabs(cx);
    }

    fn on_document_event(
        &mut self,
        _: &Entity<OpenDocument>,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Changed(ChangeOrigin::Moved { from, to }) => {
                self.replace_request(from, to, window, cx);
                self.redraw_tabs(cx);
            }
            DocumentEvent::OpenOperationsChanged => self.sync_requests(window, cx),
            DocumentEvent::ActiveOperationChanged => {
                self.show_active_request(window, cx);
                self.redraw_tabs(cx);
            }
            DocumentEvent::Reveal(_) => {
                let workspace = self.state.workspace.clone();
                workspace.update(cx, |workspace, cx| workspace.show_view(View::Source, cx));
            }
            DocumentEvent::Changed(_)
            | DocumentEvent::StatusChanged
            | DocumentEvent::Saved
            | DocumentEvent::SchemaSelected => self.redraw_tabs(cx),
            _ => {}
        }
    }

    pub fn is_open(&self, kind: PanelKind) -> bool {
        let stage = self.stages.get(&self.view);
        stage.is_some_and(|stage| stage.arrangement.contains(kind))
    }

    pub fn set_open(&mut self, kind: PanelKind, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        match (self.is_open(kind), open) {
            (true, false) => self.hide(kind, window, cx),
            (false, true) => self.toggle(kind, window, cx),
            _ => {}
        }
    }

    pub fn toggle(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view;
        let Some(current) = self.capture(view, cx) else { return };
        if current.shows(&Slot::Panel(kind)) {
            self.hide_in(current, kind, window, cx);
            return;
        }
        if !current.contains(kind) {
            let remembered = self.stages.get(&view).and_then(|stage| stage.before_hiding.get(&kind));
            let remembered = remembered.cloned().unwrap_or_else(|| default_layout(view));
            self.rebuild(view, with_panel(&current, kind, &remembered), window, cx);
        }
        self.show_panel(kind, window, cx);
    }

    pub fn hide(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(current) = self.capture(self.view, cx) {
            self.hide_in(current, kind, window, cx);
        }
    }

    fn hide_in(
        &mut self,
        current: arrangement::Arrangement,
        kind: PanelKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.view;
        let Some(rest) = current.clone().without(kind).filter(|_| current.contains(kind)) else {
            return;
        };
        if let Some(stage) = self.stages.get_mut(&view) {
            stage.before_hiding.insert(kind, current);
        }
        self.rebuild(view, rest, window, cx);
    }

    pub fn offered_panels(&self) -> Vec<PanelKind> {
        let of_this_view = kinds(&default_layout(self.view)).into_iter();
        let extra = of_this_view.filter(|kind| kind.can_hide() && !kind.is_tool());
        PanelKind::TOOLS.into_iter().chain(extra).collect()
    }

    fn show_panel(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.panel(kind, window, cx);
        let Some(stage) = self.stages.get(&self.view) else {
            return;
        };
        stage
            .area
            .update(cx, |area, cx| area.select_panel(panel.id, window, cx));
        panel.view.focus_handle(cx).focus(window, cx);
    }

    pub fn reset_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let layout = self.arrangement_with_requests(default_layout(self.view), cx);
        if let Some(stage) = self.stages.get_mut(&self.view) {
            stage.before_hiding.clear();
        }
        self.rebuild(self.view, layout, window, cx);
    }

    fn panel_to_dock(&self, cx: &App) -> Option<&PanelHandle> {
        let area = self.stages.get(&self.view)?.area.read(cx);
        let focused = self.focused.filter(|panel| area.panel(*panel).is_some())?;
        self.handle_of(focused)
    }

    pub fn dockable_title(&self, cx: &App) -> Option<SharedString> {
        self.panel_to_dock(cx).map(|panel| panel.title(cx))
    }

    pub fn dock_focused_panel(&self, edge: WindowEdge, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.panel_to_dock(cx).map(|panel| panel.id) else {
            return;
        };
        if let Some(stage) = self.stages.get(&self.view) {
            let area = stage.area.clone();
            area.update(cx, |area, cx| area.set_zoomed_out(window, cx));
            dock_to_edge(&area, panel, edge, window, cx);
        }
    }
}

impl Render for Workbench {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let stage = self.stages.get(&self.view);
        div().size_full().children(stage.map(|stage| stage.dock.clone()))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/shell/workbench.rs"]
mod tests;
