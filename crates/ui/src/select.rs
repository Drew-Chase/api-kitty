use std::rc::Rc;

use gpui_kit::{App, ElementId, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Window, prelude::FluentBuilder};

use crate::{
    control::Handler,
    icon::Icon,
    menu::{Menu, MenuButton, MenuItem},
    text::code,
    theme::ThemeContext,
};

#[derive(Clone)]
pub struct SelectOption {
    label: SharedString,
    color: Option<Hsla>,
    disabled: bool,
}

impl SelectOption {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            color: None,
            disabled: false,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<T: Into<SharedString>> From<T> for SelectOption {
    fn from(label: T) -> Self {
        Self::new(label)
    }
}

#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    label: SharedString,
    placeholder: SharedString,
    options: Vec<SelectOption>,
    selected: Option<usize>,
    icon: Option<Icon>,
    width: Option<Pixels>,
    disabled: bool,
    on_select: Option<Handler<usize>>,
}

impl Select {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: Option<usize>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: "Choose".into(),
            options: Vec::new(),
            selected,
            icon: None,
            width: None,
            disabled: false,
            on_select: None,
        }
    }

    pub fn option(mut self, option: impl Into<SelectOption>) -> Self {
        self.options.push(option.into());
        self
    }

    pub fn options<T: Into<SelectOption>>(mut self, options: impl IntoIterator<Item = T>) -> Self {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn menu(&self) -> Menu {
        Menu::new().items(self.options.iter().enumerate().map(|(index, option)| {
            let on_select = self.on_select.clone();
            MenuItem::new(option.label.clone())
                .checked(self.selected == Some(index))
                .disabled(option.disabled)
                .when_some(option.color, |item, color| item.color(color))
                .on_select(move |_, window, cx| {
                    if let Some(handler) = &on_select {
                        handler(&index, window, cx);
                    }
                })
        }))
    }
}

impl FluentBuilder for MenuItem {}

impl RenderOnce for Select {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let menu = self.menu();
        let current = match self.selected.and_then(|index| self.options.get(index)) {
            Some(option) => {
                let text = code(option.label.clone()).truncate();
                match option.color {
                    Some(color) => text.bold().color(color),
                    None => text,
                }
            }
            None => code(self.placeholder).truncate().color(cx.colors().muted),
        };
        MenuButton::field(self.id, self.label, current)
            .menu(menu)
            .disabled(self.disabled)
            .when_some(self.icon, |button, icon| button.field_icon(icon))
            .when_some(self.width, |button, width| button.field_width(width))
    }
}
