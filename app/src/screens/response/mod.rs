use gpui_kit::{Context, IntoElement, ParentElement, Render, Window, div};

use crate::state::AppState;

pub struct ResponsePanel;

impl ResponsePanel {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for ResponsePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Response")
    }
}
