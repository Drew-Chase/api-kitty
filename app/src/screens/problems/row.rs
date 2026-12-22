use gpui_kit::{
    App, InteractiveElement, ParentElement, Role, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use kitten_spec::{Problem, Severity};
use kitten_ui::prelude::*;

use super::model::place;

pub const ROW_HEIGHT: f32 = 44.;

pub fn problem_row(
    index: usize,
    problem: &Problem,
    message: String,
    is_selected: bool,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let colors = cx.colors();
    let (mark, color, kind) = match problem.severity {
        Severity::Error => (Icon::Error, colors.server, "Error"),
        Severity::Warning => (Icon::Warn, colors.client, "Warning"),
    };
    let label = format!("{kind} on line {}: {}", problem.line, message);
    div()
        .id(("problem", index))
        .role(Role::ListItem)
        .aria_label(label)
        .aria_selected(is_selected)
        .flex()
        .items_center()
        .gap(px(20.))
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(12.))
        .text_color(colors.text)
        .line_below(cx)
        .cursor_pointer()
        .hover(|row| row.bg(colors.hover))
        .when(is_selected, |row| row.bg(colors.selected))
        .child(icon(mark).color(color))
        .child(div().flex_1().min_w_0().child(code(message).truncate()))
        .child(
            div()
                .flex_shrink(1.)
                .max_w(gpui_kit::relative(0.3))
                .min_w_0()
                .child(note(place(&problem.pointer)).truncate().color(colors.muted)),
        )
        .child(
            div()
                .flex_none()
                .w(px(80.))
                .child(code(format!("line {}", problem.line)).color(colors.muted)),
        )
}
