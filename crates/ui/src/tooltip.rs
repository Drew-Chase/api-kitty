use gpui_kit::{
    AnyView, App, AppContext, Context, Div, InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, deferred, div, px, relative,
};

use crate::{
    pixel::{PixelBox, PixelStyled},
    text::note,
    theme::ThemeContext,
};

const GAP: f32 = 8.;

struct Tooltip {
    text: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = note(self.text.clone()).wrap();
        div().p(px(GAP)).child(bubble(cx).max_w(px(360.)).child(text))
    }
}

fn bubble(cx: &App) -> Div {
    let colors = cx.colors();
    div()
        .px(px(10.))
        .py(px(5.))
        .text_color(colors.text)
        .pixel_box(PixelBox::new(colors.raised, colors.control))
}

pub(crate) fn tooltip_to_the_right(text: SharedString, cx: &App) -> impl IntoElement + use<> {
    let bubble = bubble(cx)
        .id("tooltip")
        .role(Role::Tooltip)
        .flex_none()
        .whitespace_nowrap()
        .child(note(text))
        .test_support();
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(relative(1.))
        .pl(px(GAP))
        .flex()
        .items_center()
        .child(deferred(bubble))
}

pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tooltip { text: text.clone() }).into()
}
