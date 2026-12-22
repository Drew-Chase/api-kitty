use gpui_kit::{
    App, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::{
    text::note,
    theme::{Colors, ThemeContext},
};

const COLUMN_WIDTH: f32 = 46.;

#[derive(Clone, IntoElement)]
pub struct MethodLabel {
    name: SharedString,
    in_column: bool,
}

impl MethodLabel {
    pub fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_ascii_uppercase().into(),
            in_column: false,
        }
    }

    pub fn in_column(mut self) -> Self {
        self.in_column = true;
        self
    }
}

impl RenderOnce for MethodLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = method_color(&self.name, cx.colors());
        div()
            .flex_none()
            .when(self.in_column, |label| label.w(px(COLUMN_WIDTH)))
            .child(note(self.name).bold().color(color))
    }
}

pub fn method_color(name: &str, colors: &Colors) -> Hsla {
    match name.to_ascii_uppercase().as_str() {
        "GET" => colors.get,
        "POST" => colors.post,
        "PUT" => colors.put,
        "PATCH" => colors.patch,
        "DELETE" => colors.delete,
        _ => colors.muted,
    }
}

#[cfg(test)]
#[path = "../tests/method.rs"]
mod tests;
