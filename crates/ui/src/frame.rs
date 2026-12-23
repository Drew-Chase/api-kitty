use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, WindowControlArea, div, px,
};

use crate::{
    button::FlatButton,
    control::Handler,
    fonts,
    icon::{Icon, icon},
    layout::line,
    pixel::PixelStyled,
    text::label,
    theme::{ThemeContext, Tokens},
};

const RAIL_BUTTON_MARGIN: f32 = 4.;

pub fn root(cx: &App) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .bg(cx.colors().bg)
        .text_color(cx.colors().text)
        .font_family(fonts::MONO)
        .text_size(px(13.))
        .line_height(px(20.))
}

pub fn title_bar(cx: &App) -> Div {
    line()
        .flex_none()
        .gap(px(4.))
        .h(px(Tokens::embedded().size.title_bar))
        .pl(px(10.))
        .bg(cx.colors().raised)
        .line_below(cx)
}

pub fn body() -> Div {
    div().flex().flex_1().min_h_0().min_w_0()
}

pub fn rail(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .py(px(10.))
        .w(px(Tokens::embedded().size.rail))
        .bg(cx.colors().panel)
        .line_right(cx)
}

pub fn stage() -> Div {
    div().relative().flex_1().min_w_0().min_h_0().p(px(6.))
}

pub fn status_bar(cx: &App) -> Div {
    line()
        .flex_none()
        .gap(px(16.))
        .h(px(Tokens::embedded().size.status_bar))
        .px(px(12.))
        .overflow_hidden()
        .bg(cx.colors().raised)
        .line_above(cx)
}

#[derive(IntoElement)]
pub struct RailButton {
    id: ElementId,
    icon: Icon,
    label: SharedString,
    caption: Option<SharedString>,
    selected: bool,
    disabled: bool,
    on_click: Option<Handler<ClickEvent>>,
}

impl RailButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            caption: None,
            selected: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RailButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = Tokens::embedded().size.rail - RAIL_BUTTON_MARGIN * 2.;
        let marker = self.selected.then(|| {
            div()
                .absolute()
                .left(px(1. - RAIL_BUTTON_MARGIN))
                .top(px(4.))
                .bottom(px(4.))
                .w(px(4.))
                .bg(cx.colors().primary)
        });
        let glyph = icon(self.icon).into_any_element();
        let (content, height) = match self.caption {
            Some(caption) => {
                let stacked = div().flex().flex_col().items_center();
                (stacked.child(glyph).child(label(caption)).into_any_element(), 48.)
            }
            None => (glyph, 36.),
        };
        FlatButton {
            id: self.id,
            label: self.label,
            selected: self.selected,
            disabled: self.disabled,
            ink: None,
        }
        .element(content, self.on_click, window, cx)
        .w(px(width))
        .h(px(height))
        .children(marker)
    }
}

#[derive(IntoElement)]
pub struct WindowButtons {
    on_close: Handler<ClickEvent>,
}

impl WindowButtons {
    pub fn new(on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_close: Rc::new(on_close),
        }
    }
}

impl RenderOnce for WindowButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.colors().muted;
        let minimize = div()
            .size(px(10.))
            .flex()
            .items_end()
            .child(div().w_full().h(px(2.)).bg(ink))
            .into_any_element();
        let maximize = div().size(px(10.)).border_2().border_color(ink).into_any_element();
        let buttons = [
            window_button(
                "minimize",
                "Minimize",
                minimize,
                Rc::new(|_, window, _| window.minimize_window()),
                window,
                cx,
            )
            .window_control_area(WindowControlArea::Min),
            window_button(
                "maximize",
                "Maximize",
                maximize,
                Rc::new(|_, window, _| window.zoom_window()),
                window,
                cx,
            )
            .window_control_area(WindowControlArea::Max),
            window_button(
                "close-window",
                "Close",
                icon(Icon::Close).into_any_element(),
                self.on_close,
                window,
                cx,
            )
            .window_control_area(WindowControlArea::Close),
        ];
        div().flex().flex_none().children(buttons)
    }
}

fn window_button(
    id: &'static str,
    label: &'static str,
    glyph: AnyElement,
    on_click: Handler<ClickEvent>,
    window: &mut Window,
    cx: &mut App,
) -> impl InteractiveElement + IntoElement + use<> {
    FlatButton {
        id: id.into(),
        label: label.into(),
        selected: false,
        disabled: false,
        ink: None,
    }
    .element(glyph, Some(on_click), window, cx)
    .w(px(44.))
    .h(px(38.))
}
