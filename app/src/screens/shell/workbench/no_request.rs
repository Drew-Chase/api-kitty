use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
    base::dock::{Panel, PanelEvent},
    div,
};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
};

use crate::commands::{NewEndpoint, OpenPalette};

pub struct NoRequestPanel {
    focus: FocusHandle,
}

impl NoRequestPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for NoRequestPanel {}

impl Focusable for NoRequestPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for NoRequestPanel {
    fn panel_name(&self) -> &'static str {
        "requests"
    }
}

impl PanelFace for NoRequestPanel {
    fn title(&self, _: &App) -> SharedString {
        "Request".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Send))
    }
}

impl Render for NoRequestPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let search = Button::new("search", "Search")
            .icon(Icon::Search)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenPalette), cx));
        let add = Button::new("new-endpoint", "New endpoint")
            .icon(Icon::Plus)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(NewEndpoint), cx));
        div().size_full().track_focus(&self.focus).child(
            EmptyState::new(Mascot::Idle, "No endpoint open")
                .message("Choose an endpoint from the list to send a request.")
                .action(search)
                .action(add),
        )
    }
}
