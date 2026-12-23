use gpui_kit::{
    App, ClickEvent, ElementId, IntoElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window,
    prelude::FluentBuilder, px,
};

use crate::{button::FlatButton, control::Handler, text::note, theme::ThemeContext, tooltip::tooltip};

#[derive(IntoElement)]
pub struct StatusButton {
    id: ElementId,
    label: SharedString,
    tooltip: Option<SharedString>,
    is_primary: bool,
    disabled: bool,
    on_click: Option<Handler<ClickEvent>>,
}

impl StatusButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tooltip: None,
            is_primary: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.is_primary = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for StatusButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let ink = self.is_primary.then_some(colors.on_primary);
        FlatButton {
            id: self.id,
            label: self.label.clone(),
            selected: false,
            disabled: self.disabled,
            ink,
            has_tooltip: false,
        }
        .element(note(self.label).into_any_element(), self.on_click, window, cx)
        .h_full()
        .px(px(8.))
        .when(self.is_primary, |button| button.bg(colors.primary))
        .when_some(self.tooltip, |button, text| button.tooltip(tooltip(text)))
    }
}
