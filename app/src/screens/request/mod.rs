use gpui_kit::{Context, Entity, IntoElement, ParentElement, Render, Window, div};

use crate::state::{OpenDocument, OperationKey};

pub struct RequestPanel;

impl RequestPanel {
    pub fn new(_: Entity<OpenDocument>, _: OperationKey, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for RequestPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Request")
    }
}
