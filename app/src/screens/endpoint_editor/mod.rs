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

pub struct EndpointEditorPanel {
    focus: FocusHandle,
}

impl EndpointEditorPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for EndpointEditorPanel {}

impl Focusable for EndpointEditorPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for EndpointEditorPanel {
    fn panel_name(&self) -> &'static str {
        "endpoint-editor"
    }
}

impl PanelFace for EndpointEditorPanel {
    fn title(&self, _: &App) -> SharedString {
        "Endpoint editor".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Pencil))
    }
}

impl Render for EndpointEditorPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Endpoint editor")
    }
}

pub struct SpecPreviewPanel {
    focus: FocusHandle,
}

impl SpecPreviewPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for SpecPreviewPanel {}

impl Focusable for SpecPreviewPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SpecPreviewPanel {
    fn panel_name(&self) -> &'static str {
        "spec-preview"
    }
}

impl PanelFace for SpecPreviewPanel {
    fn title(&self, _: &App) -> SharedString {
        "Spec preview".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Code))
    }
}

impl Render for SpecPreviewPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Spec preview")
    }
}
