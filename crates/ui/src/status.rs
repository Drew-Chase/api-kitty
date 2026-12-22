use gpui_kit::{App, Hsla, IntoElement, RenderOnce, SharedString, Window, prelude::FluentBuilder};

use crate::{
    text::code,
    theme::{Colors, ThemeContext},
};

const LARGE_SIZE: f32 = 16.;

#[derive(Clone, IntoElement)]
pub struct StatusLabel {
    status: SharedString,
    reason: Option<SharedString>,
    large: bool,
}

impl StatusLabel {
    pub fn new(status: impl ToString) -> Self {
        Self {
            status: status.to_string().into(),
            reason: None,
            large: false,
        }
    }

    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = Some(reason.into()).filter(|reason| !reason.is_empty());
        self
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }
}

impl RenderOnce for StatusLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = status_color(&self.status, cx.colors());
        let text = match self.reason {
            Some(reason) => format!("{} {reason}", self.status).into(),
            None => self.status,
        };
        code(text)
            .bold()
            .color(color)
            .when(self.large, |label| label.size(LARGE_SIZE))
    }
}

pub fn status_color(status: &str, colors: &Colors) -> Hsla {
    match status.as_bytes().first() {
        Some(b'2') => colors.ok,
        Some(b'3') => colors.redirect,
        Some(b'4') => colors.client,
        Some(b'5') => colors.server,
        _ => colors.muted,
    }
}

#[cfg(test)]
#[path = "../tests/status.rs"]
mod tests;
