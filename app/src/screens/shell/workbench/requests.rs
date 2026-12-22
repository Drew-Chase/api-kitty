use std::path::Path;

use gpui_kit::{
    Context, Entity, EntityId, Window,
    base::dock::{DockArea, DockPlacement, InsertTarget, NodeId, PaneNode, PaneRef, PanelId},
};

use super::arrangement::{Arrangement, Slot};
use super::layouts::{RestoredLayout, default_layout};
use super::panels::{PanelHandle, request_panel};
use super::{PanelKind, Workbench};
use crate::state::{OpenDocument, OperationKey, View};

pub struct RequestTab {
    document: EntityId,
    key: OperationKey,
    panel: PanelHandle,
}

struct Place {
    group: NodeId,
    index: Option<usize>,
}

impl Workbench {
    pub(super) fn panel_in(&mut self, slot: &Slot, window: &mut Window, cx: &mut Context<Self>) -> Option<PanelHandle> {
        match slot {
            Slot::Panel(kind) => Some(self.panel(*kind, window, cx)),
            Slot::Request(key) => self.request_tab(key, window, cx),
        }
    }

    pub(super) fn slot_of(&self, panel: PanelId) -> Option<Slot> {
        let mut panels = self.panels.iter();
        if let Some((kind, _)) = panels.find(|(_, held)| held.id == panel) {
            return Some(Slot::Panel(*kind));
        }
        let tab = self.requests.iter().find(|tab| tab.panel.id == panel)?;
        Some(Slot::Request(tab.key.clone()))
    }

    pub(super) fn handle_of(&self, panel: PanelId) -> Option<&PanelHandle> {
        let requests = self.requests.iter().map(|tab| &tab.panel);
        self.panels.values().chain(requests).find(|held| held.id == panel)
    }

    fn existing_tab(&self, key: &OperationKey) -> Option<PanelHandle> {
        let document = self.document.as_ref()?.entity_id();
        let mut tabs = self.requests.iter();
        let tab = tabs.find(|tab| tab.document == document && tab.key == *key)?;
        Some(tab.panel.clone())
    }

    pub(super) fn request_tab(
        &mut self,
        key: &OperationKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PanelHandle> {
        if let Some(panel) = self.existing_tab(key) {
            return Some(panel);
        }
        let document = self.document.clone()?;
        let panel = request_panel(&document, key, window, cx);
        self.requests.push(RequestTab {
            document: document.entity_id(),
            key: key.clone(),
            panel: panel.clone(),
        });
        Some(panel)
    }

    pub(super) fn sync_requests(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stage) = self.stages.get(&View::Send) else {
            return;
        };
        let area = stage.area.clone();
        let document = self.document.as_ref().map(|document| document.read(cx));
        let wanted = document.map_or(Vec::new(), |document| document.open_operations().to_vec());
        let active = document.and_then(|document| document.active_operation().cloned());
        for key in &wanted {
            let Some(panel) = self.request_tab(key, window, cx) else {
                continue;
            };
            if area.read(cx).panel(panel.id).is_none() {
                let place = self.request_place(&area, cx);
                put(&area, &panel, place, Some(key) == active.as_ref(), window, cx);
            }
        }
        let home = self.panel(PanelKind::Requests, window, cx);
        let is_home_shown = area.read(cx).panel(home.id).is_some();
        if wanted.is_empty() && !is_home_shown {
            let place = self.request_place(&area, cx);
            put(&area, &home, place, true, window, cx);
        }
        self.show_active_request(window, cx);
        if !wanted.is_empty() && is_home_shown {
            area.update(cx, |area, cx| home.remove_from(area, window, cx));
        }
        self.remove_other_requests(&wanted, &area, window, cx);
    }

    fn remove_other_requests(
        &mut self,
        wanted: &[OperationKey],
        area: &Entity<DockArea>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.document.as_ref().map(Entity::entity_id);
        let is_wanted = |tab: &RequestTab| Some(tab.document) == shown && wanted.contains(&tab.key);
        for tab in self.requests.iter().filter(|tab| !is_wanted(tab)) {
            area.update(cx, |area, cx| tab.panel.remove_from(area, window, cx));
        }
        let open: Vec<_> = self
            .state
            .workspace
            .read(cx)
            .documents()
            .map(Entity::entity_id)
            .collect();
        self.requests
            .retain(|tab| is_wanted(tab) || (Some(tab.document) != shown && open.contains(&tab.document)));
    }

    pub(super) fn show_active_request(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stage) = self.stages.get(&View::Send) else {
            return;
        };
        let active = self
            .document
            .as_ref()
            .and_then(|document| document.read(cx).active_operation());
        if let Some(panel) = active.and_then(|key| self.existing_tab(key)) {
            stage
                .area
                .update(cx, |area, cx| area.select_panel(panel.id, window, cx));
        }
    }

    pub(super) fn replace_request(
        &mut self,
        from: &OperationKey,
        to: &OperationKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(old), Some(stage)) = (self.existing_tab(from), self.stages.get(&View::Send)) else {
            return;
        };
        let area = stage.area.clone();
        let place = place_of(area.read(cx), old.id);
        let had_focus = old.view.focus_handle(cx).contains_focused(window, cx);
        let was_shown = stage.arrangement.shows(&Slot::Request(from.clone()));
        let Some(new) = self.request_tab(to, window, cx) else {
            return;
        };
        put(&area, &new, place, was_shown, window, cx);
        if had_focus {
            new.view.focus_handle(cx).focus(window, cx);
        }
        self.sync_requests(window, cx);
    }

    fn request_place(&self, area: &Entity<DockArea>, cx: &Context<Self>) -> Option<Place> {
        let area = area.read(cx);
        let recent = self.last_request.into_iter();
        let open = self.requests.iter().map(|tab| tab.panel.id);
        let home = self.panels.get(&PanelKind::Requests).map(|panel| panel.id);
        let place = recent.chain(open).chain(home).find_map(|panel| place_of(area, panel))?;
        Some(Place { index: None, ..place })
    }

    pub(super) fn follow_request_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        let closed = self.closed_tabs(&document, cx);
        if !closed.is_empty() {
            self.close_requests(&document, &closed, window, cx);
        } else if let Some(shown) = self.newly_shown_request(&document, cx) {
            document.update(cx, |document, cx| document.open_operation(shown, cx));
        }
    }

    fn closed_tabs(&self, document: &Entity<OpenDocument>, cx: &Context<Self>) -> Vec<OperationKey> {
        let Some(stage) = self.stages.get(&View::Send) else {
            return Vec::new();
        };
        let area = stage.area.read(cx);
        let tabs = self.requests.iter();
        let closed = tabs.filter(|tab| tab.document == document.entity_id() && area.panel(tab.panel.id).is_none());
        closed.map(|tab| tab.key.clone()).collect()
    }

    fn close_requests(
        &mut self,
        document: &Entity<OpenDocument>,
        closed: &[OperationKey],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = document.entity_id();
        self.requests
            .retain(|tab| tab.document != id || !closed.contains(&tab.key));
        if !self.requests.iter().any(|tab| tab.document == id) {
            self.bring_back_request_home(window, cx);
        }
        for key in closed {
            document.update(cx, |document, cx| document.close_operation(key, cx));
        }
    }

    fn bring_back_request_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stage) = self.stages.get(&View::Send) else {
            return;
        };
        let before = stage.arrangement.clone();
        if let Some(arrangement) = before.with_requests_together() {
            self.rebuild(View::Send, arrangement, window, cx);
        }
    }

    fn newly_shown_request(&self, document: &Entity<OpenDocument>, cx: &Context<Self>) -> Option<OperationKey> {
        let before = &self.stages.get(&View::Send)?.arrangement;
        let now = self.capture(View::Send, cx)?;
        let active = document.read(cx).active_operation().cloned().map(Slot::Request);
        if active.is_some_and(|active| now.shows(&active)) {
            return None;
        }
        let is_new = |slot: &&Slot| !before.shows(slot);
        now.shown().filter(is_new).find_map(Slot::request).cloned()
    }

    pub(super) fn panel_focused(&mut self, panel: PanelId, cx: &mut Context<Self>) {
        self.focused = Some(panel);
        cx.notify();
        let Some(document) = self.document.clone() else { return };
        let mut tabs = self.requests.iter();
        let tab = tabs.find(|tab| tab.panel.id == panel && tab.document == document.entity_id());
        let Some(key) = tab.map(|tab| tab.key.clone()) else {
            return;
        };
        self.last_request = Some(panel);
        if document.read(cx).open_operations().contains(&key) {
            document.update(cx, |document, cx| document.open_operation(key, cx));
        }
    }

    pub(super) fn forget_document(&mut self, closed: EntityId) {
        let is_shown = self.document.as_ref().map(Entity::entity_id) == Some(closed);
        if !is_shown {
            self.requests.retain(|tab| tab.document != closed);
        }
    }

    pub(super) fn reopen_requests(&self, view: View, restored: RestoredLayout, cx: &mut Context<Self>) -> Arrangement {
        let RestoredLayout { spec, layout } = restored;
        let known = self.known_requests(spec.as_deref(), &layout, cx);
        let (Some(document), false) = (&self.document, known.is_empty()) else {
            let together = layout.with_requests_together();
            return together.unwrap_or_else(|| default_layout(view));
        };
        let shown = layout.shown().filter_map(Slot::request).find(|key| known.contains(key));
        for key in known.iter().chain(shown) {
            document.update(cx, |document, cx| document.open_operation(key.clone(), cx));
        }
        let is_known = |slot: &Slot| slot.request().is_none_or(|key| known.contains(key));
        layout.keep(&is_known).unwrap_or_else(|| default_layout(view))
    }

    fn known_requests(&self, spec: Option<&Path>, layout: &Arrangement, cx: &Context<Self>) -> Vec<OperationKey> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let document = document.read(cx);
        if spec.is_none() || document.path() != spec || !document.open_operations().is_empty() {
            return Vec::new();
        }
        let outline = document.outline();
        let saved = layout.slots().filter_map(Slot::request);
        saved.filter(|key| outline.operation(key).is_some()).cloned().collect()
    }

    pub(super) fn arrangement_with_requests(&self, layout: Arrangement, cx: &Context<Self>) -> Arrangement {
        let Some(document) = &self.document else { return layout };
        let document = document.read(cx);
        let open = document.open_operations();
        let shown = open.iter().position(|key| Some(key) == document.active_operation());
        let slots: Vec<_> = open.iter().cloned().map(Slot::Request).collect();
        layout.with_requests(&slots, shown.unwrap_or(0))
    }
}

fn place_of(area: &DockArea, panel: PanelId) -> Option<Place> {
    let tree = area.layout(DockPlacement::Center)?;
    let group = tree.find_panel_node(panel)?;
    let index = match tree.find_node(group)?.kind() {
        PaneRef::Tabs { panels, .. } => panels.iter().position(|held| *held == panel),
        PaneRef::Split { .. } => None,
    };
    Some(Place { group, index })
}

fn first_group(node: &PaneNode) -> Option<(NodeId, Option<PanelId>)> {
    match node.kind() {
        PaneRef::Tabs { panels, active_ix } => Some((node.id(), panels.get(active_ix).copied())),
        PaneRef::Split { children, .. } => children.iter().find_map(first_group),
    }
}

fn put(
    area: &Entity<DockArea>,
    panel: &PanelHandle,
    place: Option<Place>,
    show: bool,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) {
    area.update(cx, |area, cx| {
        let first = area
            .layout(DockPlacement::Center)
            .and_then(|tree| first_group(tree.root()));
        area.add_panel_view(panel.view.clone(), DockPlacement::Center, None, window, cx);
        let Some(Place { group, index }) = place else { return };
        let target = InsertTarget::Tabs {
            node: group,
            ix: index,
            activate: show,
        };
        area.move_panel(panel.id, target, window, cx);
        if let Some((node, Some(displayed))) = first
            && (node != group || !show)
        {
            area.select_panel(displayed, window, cx);
        }
    });
}
