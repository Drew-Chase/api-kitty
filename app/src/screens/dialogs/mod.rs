use gpui_kit::{Context, Entity, IntoElement, ParentElement, Render, Window, div};

use crate::state::{AppState, OpenDocument};

pub struct UnsavedChangesDialog;

impl UnsavedChangesDialog {
    pub fn new(_: AppState, _: Vec<Entity<OpenDocument>>, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for UnsavedChangesDialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Unsaved changes")
    }
}

pub struct SaveConflictDialog;

impl SaveConflictDialog {
    pub fn new(_: AppState, _: Entity<OpenDocument>, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for SaveConflictDialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("Save conflict")
    }
}

pub struct NewSpecDialog;

impl NewSpecDialog {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for NewSpecDialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("New spec")
    }
}

pub struct NewEndpointDialog;

impl NewEndpointDialog {
    pub fn new(_: AppState, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for NewEndpointDialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child("New endpoint")
    }
}
