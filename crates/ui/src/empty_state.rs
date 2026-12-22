use gpui_kit::{AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};

use crate::{
    mascot::{Mascot, mascot},
    text::{code, heading},
    theme::ThemeContext,
};

const MASCOT_SCALE: u8 = 8;
const TEXT_WIDTH: f32 = 340.;

#[derive(IntoElement)]
pub struct EmptyState {
    mascot: Option<Mascot>,
    title: Option<SharedString>,
    message: Option<SharedString>,
    details: Vec<AnyElement>,
    actions: Vec<AnyElement>,
}

impl EmptyState {
    pub fn new(mascot: Mascot, title: impl Into<SharedString>) -> Self {
        Self {
            mascot: Some(mascot),
            title: Some(title.into()),
            ..Self::plain()
        }
    }

    pub fn plain() -> Self {
        Self {
            mascot: None,
            title: None,
            message: None,
            details: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn detail(mut self, element: impl IntoElement) -> Self {
        self.details.push(element.into_any_element());
        self
    }

    pub fn action(mut self, button: impl IntoElement) -> Self {
        self.actions.push(button.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.colors().muted;
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .p(px(16.))
            .children(
                self.mascot
                    .map(|state| div().mb(px(8.)).child(mascot(state).scale(MASCOT_SCALE))),
            )
            .children(self.title.map(heading))
            .children(self.message.map(|message| {
                div()
                    .w_full()
                    .max_w(px(TEXT_WIDTH))
                    .text_center()
                    .child(code(message).wrap().color(muted))
            }))
            .children(self.details)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(8.))
                    .children(self.actions),
            )
    }
}
