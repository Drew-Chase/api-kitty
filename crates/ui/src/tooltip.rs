use gpui_kit::{
    AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};

use crate::{
    pixel::{PixelBox, PixelStyled},
    text::note,
    theme::ThemeContext,
};

struct Tooltip {
    text: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.colors();
        div().p(px(8.)).child(
            div()
                .max_w(px(360.))
                .px(px(10.))
                .py(px(5.))
                .text_color(colors.text)
                .pixel_box(PixelBox::new(colors.raised, colors.control))
                .child(note(self.text.clone()).wrap()),
        )
    }
}

pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tooltip { text: text.clone() }).into()
}
