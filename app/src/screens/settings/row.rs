use gpui_kit::{App, Div, IntoElement, ParentElement, SharedString, Styled, div, px};
use kitten_ui::prelude::*;

const ROW_HEIGHT: f32 = 66.;

pub fn setting_row(
    title: &'static str,
    description: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .min_h(px(ROW_HEIGHT))
        .px(px(12.))
        .py(px(12.))
        .line_below(cx)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(code(title).bold())
                .child(note(description).wrap().color(cx.colors().muted)),
        )
        .child(control)
}
