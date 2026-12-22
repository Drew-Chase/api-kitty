use gpui_kit::{
    AnyElement, App, Div, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::{
    icon::{Icon, icon},
    pixel::{PixelBox, PixelStyled, STROKE},
    text::{code, subheading},
    theme::ThemeContext,
};

pub fn line() -> Div {
    div().flex().items_center().gap(px(8.)).min_w_0()
}

pub fn column() -> Div {
    div().flex().flex_col().gap(px(8.)).min_w_0()
}

pub fn spacer() -> Div {
    div().flex_1()
}

pub fn divider(cx: &App) -> Div {
    div().flex_none().h(STROKE).w_full().bg(cx.colors().border)
}

pub fn card(cx: &App) -> Div {
    div().p(STROKE).pixel_box(PixelBox::panel(cx))
}

pub fn toolbar() -> Div {
    line().flex_none().px(px(8.)).py(px(8.))
}

pub fn section(title: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .p(px(12.))
        .gap(px(8.))
        .line_below(cx)
        .child(subheading(title))
}

#[derive(IntoElement)]
pub struct Notice {
    text: SharedString,
    icon: Icon,
    local: bool,
    trailing: Option<AnyElement>,
}

impl Notice {
    pub fn new(icon: Icon, text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            icon,
            local: false,
            trailing: None,
        }
    }

    pub fn local_only(text: impl Into<SharedString>) -> Self {
        Self {
            local: true,
            ..Self::new(Icon::Device, text)
        }
    }

    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }
}

impl RenderOnce for Notice {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let pixel_box = if self.local {
            PixelBox::new(colors.accent_soft, colors.accent)
        } else {
            PixelBox::new(colors.raised, colors.border)
        };
        div()
            .flex()
            .flex_none()
            .when(self.trailing.is_some(), |notice| notice.items_center())
            .gap(px(10.))
            .p(px(12.))
            .text_color(colors.text)
            .pixel_box(pixel_box)
            .child(icon(self.icon))
            .child(div().flex_1().min_w_0().child(code(self.text).wrap()))
            .children(self.trailing)
    }
}
