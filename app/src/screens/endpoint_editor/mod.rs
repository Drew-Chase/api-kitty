use gpui_kit::{Context, IntoElement, ParentElement, Render, Window, div};

use crate::state::AppState;

pub struct EndpointEditorPanel;

impl EndpointEditorPanel {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for EndpointEditorPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Endpoint editor")
    }
}

pub struct SpecPreviewPanel;

impl SpecPreviewPanel {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for SpecPreviewPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Spec preview")
    }
}
