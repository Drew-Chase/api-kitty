use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Window,
    base::dock::{Panel, PanelEvent},
    div,
};
use kitten_ui::dock::{PanelFace, PanelMark};

use crate::state::{OpenDocument, OperationKey};

pub struct RequestPanel {
    key: OperationKey,
    focus: FocusHandle,
}

impl RequestPanel {
    pub fn new(_: Entity<OpenDocument>, key: OperationKey, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            key,
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for RequestPanel {}

impl Focusable for RequestPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for RequestPanel {
    fn panel_name(&self) -> &'static str {
        "request"
    }
}

impl PanelFace for RequestPanel {
    fn title(&self, _: &App) -> SharedString {
        self.key.path.clone().into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Method(self.key.method.to_string().into()))
    }

    fn has_close_button(&self, _: &App) -> bool {
        true
    }
}

impl Render for RequestPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).child(self.key.path.clone())
    }
}
