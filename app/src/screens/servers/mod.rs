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

pub struct ServersPanel {
    focus: FocusHandle,
}

impl ServersPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for ServersPanel {}

impl Focusable for ServersPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ServersPanel {
    fn panel_name(&self) -> &'static str {
        "servers"
    }
}

impl PanelFace for ServersPanel {
    fn title(&self, _: &App) -> SharedString {
        "Servers".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Globe))
    }
}

impl Render for ServersPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Servers")
    }
}

pub struct AuthPanel {
    focus: FocusHandle,
}

impl AuthPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for AuthPanel {}

impl Focusable for AuthPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for AuthPanel {
    fn panel_name(&self) -> &'static str {
        "auth"
    }
}

impl PanelFace for AuthPanel {
    fn title(&self, _: &App) -> SharedString {
        "Auth".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Lock))
    }
}

impl Render for AuthPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Auth")
    }
}
