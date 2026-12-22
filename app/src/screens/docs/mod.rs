use gpui_kit::{Context, IntoElement, ParentElement, Render, Window, div};

use crate::state::AppState;

pub struct DocsPanel;

impl DocsPanel {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for DocsPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Docs")
    }
}
