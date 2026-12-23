use std::rc::Rc;

use gpui_kit::{
    App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, WindowControlArea, div, px,
};

use crate::{
    button::FlatButton,
    control::{Handler, InteractionState},
    fonts,
    icon::{Icon, icon},
    layout::line,
    pixel::PixelStyled,
    theme::{ThemeContext, Tokens},
    tooltip::tooltip_to_the_right,
};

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
            selected: false,
            disabled: false,
            on_click: None,
        }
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
        let marker = self.selected.then(|| {
            div()
                .absolute()
                .left(px(-7.))
                .top(px(4.))
                .bottom(px(4.))
                .w(px(4.))
                .bg(cx.colors().primary)
        });
        let is_hovered = InteractionState::of(&self.id, window, cx).is_hovered(cx);
        let tooltip = is_hovered.then(|| tooltip_to_the_right(self.label.clone(), cx));
        let button = FlatButton {
            id: self.id,
            label: self.label,
            selected: self.selected,
            disabled: self.disabled,
            ink: None,
            has_tooltip: false,
        }
        .element(icon(self.icon).into_any_element(), self.on_click, window, cx)
        .size(px(36.))
        .children(marker);
        div().relative().flex_none().child(button).children(tooltip)
    }
}

#[derive(IntoElement)]
pub struct WindowButtons {
    can_minimize: bool,
    can_maximize: bool,
    on_close: Handler<ClickEvent>,
}

impl WindowButtons {
    pub fn new(on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Self {
            can_minimize: true,
            can_maximize: true,
            on_close: Rc::new(on_close),
        }
    }

    pub fn can_minimize(mut self, can_minimize: bool) -> Self {
        self.can_minimize = can_minimize;
        self
    }

    pub fn can_maximize(mut self, can_maximize: bool) -> Self {
        self.can_maximize = can_maximize;
        self
    }
}

impl RenderOnce for WindowButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let minimize = self.can_minimize.then(|| {
            let minimize: Handler<ClickEvent> = Rc::new(|_, window, _| window.minimize_window());
            window_button("minimize", "Minimize", Icon::Minimize, minimize, window, cx)
                .window_control_area(WindowControlArea::Min)
        });
        let maximize = self.can_maximize.then(|| {
            let (label, glyph) = match window.is_maximized() {
                true => ("Restore", Icon::Restore),
                false => ("Maximize", Icon::Maximize),
            };
            let zoom: Handler<ClickEvent> = Rc::new(|_, window, _| window.zoom_window());
            window_button("maximize", label, glyph, zoom, window, cx).window_control_area(WindowControlArea::Max)
        });
        let (warning, ink) = (cx.colors().delete, cx.colors().bg);
        let close = window_button("close-window", "Close", Icon::Close, self.on_close, window, cx)
            .hover(|button| button.bg(warning).text_color(ink))
            .window_control_area(WindowControlArea::Close);
        div()
            .flex()
            .flex_none()
            .children(minimize)
            .children(maximize)
            .child(close)
    }
}

fn window_button(
    id: &'static str,
    label: &'static str,
    glyph: Icon,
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
        has_tooltip: true,
    }
    .element(icon(glyph).into_any_element(), Some(on_click), window, cx)
    .w(px(44.))
    .h(px(38.))
}
