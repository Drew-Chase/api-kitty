use gpui_kit::{Context, IntoElement, ParentElement, Render, Window, div};

use crate::state::AppState;

pub struct ServersPanel;

impl ServersPanel {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for ServersPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Servers")
    }
}

pub struct AuthPanel;

impl AuthPanel {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for AuthPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Auth")
    }
}
