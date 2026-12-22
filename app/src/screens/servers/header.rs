use gpui_kit::{App, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

const HEADER_HEIGHT: f32 = 50.;

pub fn header(title: &'static str, chip: Chip, button: impl IntoElement, cx: &App) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(HEADER_HEIGHT))
        .px(px(12.))
        .line_below(cx)
        .child(subheading(title))
        .child(chip)
        .child(spacer())
        .child(button)
}
