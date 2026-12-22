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

pub struct SourcePanel {
    focus: FocusHandle,
}

impl SourcePanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for SourcePanel {}

impl Focusable for SourcePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SourcePanel {
    fn panel_name(&self) -> &'static str {
        "source"
    }
}

impl PanelFace for SourcePanel {
    fn title(&self, _: &App) -> SharedString {
        "Source".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Code))
    }
}

impl Render for SourcePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Source")
    }
}

pub struct FormPanel {
    focus: FocusHandle,
}

impl FormPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for FormPanel {}

impl Focusable for FormPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for FormPanel {
    fn panel_name(&self) -> &'static str {
        "form"
    }
}

impl PanelFace for FormPanel {
    fn title(&self, _: &App) -> SharedString {
        "Form".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Layout))
    }
}

impl Render for FormPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Form")
    }
}
