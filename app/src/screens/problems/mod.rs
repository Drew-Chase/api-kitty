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

pub struct ProblemsPanel {
    focus: FocusHandle,
}

impl ProblemsPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for ProblemsPanel {}

impl Focusable for ProblemsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ProblemsPanel {
    fn panel_name(&self) -> &'static str {
        "problems"
    }
}

impl PanelFace for ProblemsPanel {
    fn title(&self, _: &App) -> SharedString {
        "Problems".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Warn))
    }
}

impl Render for ProblemsPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Problems")
    }
}
