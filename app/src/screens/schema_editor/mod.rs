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

pub struct SchemaListPanel {
    focus: FocusHandle,
}

impl SchemaListPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for SchemaListPanel {}

impl Focusable for SchemaListPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SchemaListPanel {
    fn panel_name(&self) -> &'static str {
        "schemas"
    }
}

impl PanelFace for SchemaListPanel {
    fn title(&self, _: &App) -> SharedString {
        "Schemas".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Braces))
    }
}

impl Render for SchemaListPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Schemas")
    }
}

pub struct SchemaPanel {
    focus: FocusHandle,
}

impl SchemaPanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for SchemaPanel {}

impl Focusable for SchemaPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SchemaPanel {
    fn panel_name(&self) -> &'static str {
        "schema"
    }
}

impl PanelFace for SchemaPanel {
    fn title(&self, _: &App) -> SharedString {
        "Schema".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Braces))
    }
}

impl Render for SchemaPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Schema")
    }
}

pub struct ExamplePanel {
    focus: FocusHandle,
}

impl ExamplePanel {
    pub fn new(_: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for ExamplePanel {}

impl Focusable for ExamplePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ExamplePanel {
    fn panel_name(&self) -> &'static str {
        "example"
    }
}

impl PanelFace for ExamplePanel {
    fn title(&self, _: &App) -> SharedString {
        "Example".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::File))
    }
}

impl Render for ExamplePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child("Example")
    }
}
