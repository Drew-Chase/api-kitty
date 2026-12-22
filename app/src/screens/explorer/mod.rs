use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Window,
    base::dock::{Panel, PanelEvent},
    div,
};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    icon::Icon,
};

use crate::state::AppState;

pub struct ExplorerPanel {
    focus: FocusHandle,
}

impl ExplorerPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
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
        Some(PanelMark::Icon(Icon::Link))
    }
}

impl Render for ExplorerPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Endpoints")
    }
}
