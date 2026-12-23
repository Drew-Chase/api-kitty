use gpui_kit::{App, Context, Window};

use super::arrangement::{Arrangement, Slot};
use super::{PanelKind, Workbench};
use crate::state::{OperationKey, View};

impl Workbench {
    pub fn has_loaded_layouts(&self) -> bool {
        self.layouts.is_some()
    }

    pub fn shown_view(&self) -> View {
        self.view
    }

    pub fn is_shown(&self, kind: PanelKind) -> bool {
        let stage = self.stages.get(&self.view);
        stage.is_some_and(|stage| stage.arrangement.shows(&Slot::Panel(kind)))
    }

    pub fn tab_names(&self, cx: &App) -> Vec<String> {
        let arrangement = &self.stages[&self.view].arrangement;
        arrangement.slots().map(|slot| self.name(slot, cx)).collect()
    }

    fn name(&self, slot: &Slot, cx: &App) -> String {
        match slot {
            Slot::Request(key) => key.to_string(),
            Slot::Panel(PanelKind::Requests) => "Requests".to_owned(),
            Slot::Panel(kind) => self.panels[kind].title(cx).to_string(),
        }
    }

    pub fn shows_request(&self, key: &OperationKey) -> bool {
        self.stages[&View::Send].arrangement.shows(&Slot::Request(key.clone()))
    }

    pub fn close_tab(&mut self, key: &OperationKey, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.request_tab(key, window, cx).unwrap();
        let area = self.stages[&View::Send].area.clone();
        area.update(cx, |area, cx| panel.remove_from(area, window, cx));
    }

    pub fn focus_panel(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        self.show_panel(kind, window, cx);
    }

    pub fn stack_on_requests(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        let stacked = Arrangement::Tabs {
            slots: vec![Slot::Panel(PanelKind::Requests), Slot::Panel(kind)],
            active: 1,
        };
        let stacked = self.arrangement_with_requests(stacked, cx);
        self.rebuild(View::Send, stacked, window, cx);
    }
}
